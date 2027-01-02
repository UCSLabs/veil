//! The explicit home-screen nearby scan. Nothing runs until the person starts a search;
//! listening stops on leaving Home or after 20 seconds. Fetches use throwaway device keys
//! and need the code shown on the host's screen.
//!
//! This file keeps the state and the network; `nearby/view.rs` draws it and `nearby/digits.rs`
//! is the code's six boxes.
//!
//! Invariant: a nearby call is unverified. The list says so, and nothing joins a host before the
//! person has been told whether they verified it.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use veil_net::NetError;
use veil_net::nearby::{self, Found};
use veil_security::short_invite::InviteLink;

use view::{Answer, Pressed};

mod digits;
mod view;

type Rows = Arc<Mutex<Vec<(Found, Instant)>>>;
/// The call that was asked, and what came back.
type Reply = Arc<Mutex<Option<(Found, Result<veil_security::invite::Invite, Problem>)>>>;

#[derive(Default)]
pub struct Nearby {
    stop: Option<Arc<AtomicBool>>,
    rows: Rows,
    answer: Reply,
    error: Arc<Mutex<Option<Problem>>>,
    fetching: bool,
    /// This search has heard a call, even if it has since gone quiet.
    heard: bool,
    generation: Arc<AtomicU64>,
    /// A fetched invitation waiting for the person to confirm its host, and the call it is for.
    confirm: Option<(Found, veil_security::invite::Invite)>,
    /// The call picked from the list, waiting for the host's code.
    chosen: Option<Found>,
    code: String,
    /// The code has just been asked for, so its boxes should take the keyboard.
    focus_code: bool,
}

impl Drop for Nearby {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Nearby {
    /// Gives up on the invitation being fetched. The search and the calls it found stay.
    fn cancel_fetch(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.fetching = false;
        if let Ok(mut answer) = self.answer.lock() {
            *answer = None;
        }
    }

    /// Cancel listening and discard stale discovery state when leaving Home.
    pub fn stop(&mut self) {
        self.cancel_fetch();
        self.confirm = None;
        self.chosen = None;
        self.code.clear();
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
        if let Ok(mut rows) = self.rows.lock() {
            rows.clear();
        }
        if let Ok(mut error) = self.error.lock() {
            *error = None;
        }
        self.heard = false;
    }

    /// Listening, as far as the screen is concerned, with no network behind it.
    #[cfg(test)]
    pub(crate) fn pretend_searching(&mut self) {
        self.stop = Some(Arc::new(AtomicBool::new(false)));
    }

    /// Whether a search is running now, not one that has ended by itself.
    pub(crate) fn listening(&self) -> bool {
        self.stop
            .as_ref()
            .is_some_and(|stop| !stop.load(Ordering::Relaxed))
    }

    fn search(&mut self, ctx: egui::Context) {
        self.stop();
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        let generation = self.generation.clone();
        let this_search = generation.load(Ordering::Relaxed);
        let (rows, error) = (self.rows.clone(), self.error.clone());
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let result = match runtime {
                Ok(runtime) => runtime.block_on(async {
                    let mut scanner = nearby::Scanner::start().map_err(|e| e.to_string())?;
                    let until = tokio::time::sleep(Duration::from_secs(20));
                    tokio::pin!(until);
                    let mut tick = tokio::time::interval(Duration::from_millis(200));
                    loop {
                        tokio::select! {
                            found = scanner.next() => {
                                let Some(found) = found else { break };
                                if let Ok(mut rows) = rows.lock() {
                                    if stop.load(Ordering::Relaxed) { break; }
                                    let now = Instant::now();
                                    rows.retain(|(_, at)| now.duration_since(*at) < nearby::EXPIRY);
                                    if let Some((_, at)) = rows.iter_mut().find(|(f, _)| *f == found) {
                                        *at = now;
                                    } else if rows.len() < 32 { rows.push((found, now)); }
                                }
                                ctx.request_repaint();
                            }
                            _ = tick.tick() => if stop.load(Ordering::Relaxed) { break },
                            _ = &mut until => break,
                        }
                    }
                    Ok::<_, String>(())
                }),
                Err(e) => Err(format!("Cannot start nearby search: {e}")),
            };
            if let Err(problem) = result
                && let Ok(mut error) = error.lock()
                && generation.load(Ordering::Relaxed) == this_search
            {
                *error = Some(Problem::search(problem));
            }
            stop.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }

    fn fetch(&mut self, found: Found, code: nearby::Code, ctx: egui::Context) {
        self.fetching = true;
        if let Ok(mut error) = self.error.lock() {
            *error = None;
        }
        let answer = self.answer.clone();
        let generation = self.generation.clone();
        let this_fetch = generation.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| Problem::fetch(&NetError::Io(e)))
                .and_then(|runtime| {
                    runtime
                        .block_on(nearby::fetch(
                            &found,
                            code,
                            crate::screens::invite::now_unix(),
                        ))
                        .map_err(|e| Problem::fetch(&e))
                });
            if let Ok(mut answer) = answer.lock()
                && generation.load(Ordering::Relaxed) == this_fetch
            {
                *answer = Some((found, result));
            }
            ctx.request_repaint();
        });
    }

    /// The calls heard lately, oldest first.
    fn calls(&self) -> Vec<Found> {
        self.rows
            .lock()
            .map(|mut rows| {
                rows.retain(|(_, seen)| seen.elapsed() < nearby::EXPIRY);
                rows.iter().map(|(found, _)| found.clone()).collect()
            })
            .unwrap_or_default()
    }

    /// Takes what the host answered, if it has. An invitation still waits for the person.
    fn take_answer(&mut self) {
        let answer = self.answer.lock().ok().and_then(|mut answer| answer.take());
        let Some((found, answer)) = answer else {
            return;
        };
        self.fetching = false;
        match answer {
            Ok(invite) => {
                // Nothing is sent to this host before the person goes on. Until then the search
                // and its calls stay, for somebody who picked the wrong one.
                self.confirm = Some((found, invite));
            }
            Err(problem) => {
                if let Ok(mut error) = self.error.lock() {
                    *error = Some(problem);
                }
            }
        }
    }

    /// Draws nearby calls in Home's column, on desktop and phone. Returns the invitation once
    /// the person has gone on with it.
    ///
    /// `verified` says whether a host key is one the person verified before. A nearby result is
    /// never trusted by itself: anyone on the network can announce a call, so the person sees
    /// whether this host is someone they verified and chooses to go on.
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        verified: impl Fn(&veil_security::PublicId) -> bool,
    ) -> Option<InviteLink> {
        self.take_answer();
        let searching = self.listening();
        let calls = self.calls();
        self.heard |= !calls.is_empty();
        let problem = self.error.lock().ok().and_then(|error| error.clone());
        // It ran to its end: pressing Cancel or leaving Home takes `stop` away.
        let ended = self.stop.is_some() && !searching;
        let shown = view::Shown {
            nothing: ended && !self.heard && !self.fetching && problem.is_none(),
            searching,
            fetching: self.fetching,
            calls: &calls,
            problem: problem.as_ref(),
        };
        match view::slot(ui, &shown) {
            Some(Pressed::Find) => self.search(ui.ctx().clone()),
            Some(Pressed::Stop) if self.fetching => self.cancel_fetch(),
            Some(Pressed::Stop) => self.stop(),
            Some(Pressed::Pick(found)) => self.pick(found),
            None => {}
        }
        if searching || self.fetching || !calls.is_empty() {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        self.ask_code(ui);
        self.ask_confirm(ui, verified)
    }

    fn pick(&mut self, found: Found) {
        self.chosen = Some(found);
        self.code.clear();
        self.focus_code = true;
    }

    /// Asks for the code on the host's screen. Without it the host's service sends nothing.
    fn ask_code(&mut self, ui: &egui::Ui) {
        let Some(found) = self.chosen.clone() else {
            return;
        };
        let answer = view::code(ui, &found, &mut self.code, &mut self.focus_code);
        let Some(answer) = answer else { return };
        self.chosen = None;
        self.code.clear();
        if let Answer::Yes(code) = answer
            && !self.fetching
        {
            self.fetch(found, code, ui.ctx().clone());
        }
    }

    /// Says whether the host is verified, and asks before the invitation is used.
    fn ask_confirm(
        &mut self,
        ui: &egui::Ui,
        verified: impl Fn(&veil_security::PublicId) -> bool,
    ) -> Option<InviteLink> {
        let (found, invite) = self.confirm.as_ref()?;
        let answer = view::confirm(ui, found, verified(&invite.host))?;
        let (_, invite) = self.confirm.take()?;
        matches!(answer, Answer::Yes(())).then(|| {
            self.stop();
            InviteLink::Full(invite)
        })
    }
}

/// What to say when a search or a request fails: plain words, and the exact reason behind them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Problem {
    say: &'static str,
    why: String,
}

impl Problem {
    fn search(why: String) -> Self {
        let say = "Couldn't search this network. Check your Wi-Fi.";
        Self { say, why }
    }

    fn fetch(error: &NetError) -> Self {
        let say = match error {
            NetError::Protocol(nearby::WRONG_CODE) => {
                "Wrong code, or the call has closed. Ask the host."
            }
            NetError::Protocol(nearby::BAD_INVITE) => {
                "The invite is not valid or has expired. Ask the host."
            }
            NetError::Protocol(nearby::BUSY) => {
                "The host can't take the code right now. Wait 10 seconds, or ask for the link."
            }
            _ => "Couldn't get the invite. Try again.",
        };
        let why = error.to_string();
        Self { say, why }
    }
}

/// Starts the host's explicitly enabled nearby service. The callback always reads the
/// newest full link, so an already consumed single-use invitation is not kept in the service.
pub fn advertise(shared: Arc<crate::engine::Shared>) -> Result<nearby::Advertiser, String> {
    nearby::Advertiser::start(Arc::new(move || {
        let view = shared.view.lock().ok()?;
        (!view.invite_full.is_empty()).then(|| view.invite_full.clone())
    }))
    .map_err(|e| e.to_string())
}

#[cfg(test)]
impl Nearby {
    /// As if a search were running and had heard these calls. Nothing is sent or listened for.
    pub fn pretend_found(&mut self, calls: &[Found]) {
        self.stop = Some(Arc::new(AtomicBool::new(false)));
        // Ahead of now, so a slow test does not see them expire.
        let seen = Instant::now() + Duration::from_secs(600);
        if let Ok(mut rows) = self.rows.lock() {
            *rows = calls.iter().map(|found| (found.clone(), seen)).collect();
        }
    }

    /// As if the host of `found` had sent this invitation.
    pub fn pretend_answer(&mut self, found: Found, invite: veil_security::invite::Invite) {
        if let Ok(mut answer) = self.answer.lock() {
            *answer = Some((found, Ok(invite)));
        }
    }
}

#[cfg(all(test, windows))]
mod tests;
