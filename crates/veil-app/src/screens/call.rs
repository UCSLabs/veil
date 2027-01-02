//! The call: a quiet header (`call_top.rs`), the stage of video tiles, the floating bar
//! (`controls.rs`), and one side panel at a time (`panels.rs`). What is said over the stage is
//! in `call/notes.rs`.
//!
//! Invariants:
//! - Muting closes the microphone and stopping video closes the camera (see `media.rs`), so
//!   nothing is captured while you appear off.
//! - Shortcuts (`shortcuts.rs`; Cmd on macOS): Ctrl+Shift+M mutes or unmutes, Ctrl+Shift+O
//!   starts or stops video, Ctrl+Shift+D shows or hides the call stats (`stats.rs`, off by
//!   default).
//! - A demo call always shows the Demo chip in its header.
//! - The host's invite is up front: a card on the stage while nobody else has joined, and
//!   Copy invite link in People after that.
//! - A real call reads the engine once per frame, before drawing, and hands it the host's
//!   decisions from the model's outbox. It ends when the engine says so.

use crate::screens::speaker::{self, Seat};
use std::time::{Duration, Instant};

use eframe::egui::{self, Id, Margin, Rect};

use crate::app::VeilApp;
use crate::engine::Engine;
use crate::layout;
use crate::model::{Call, CallStatus};
use crate::parts::layout::{Form, column, form, rtl};
use crate::parts::overlay;
use crate::screens::panels::{self, Panel};
use crate::screens::security_panel::Verifying;
use crate::screens::share::SharePicker;
use crate::screens::share_bar;
use crate::screens::{call_top, controls, invite, stats};
use crate::theme::{PAGE, S3, S6};

pub mod notes;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Everyone at once, in justified rows.
    Group,
    /// The active speaker large, everyone else small beside them.
    Focus,
}

pub struct CallView {
    pub call: Call,
    pub panel: Option<Panel>,
    /// The bar's or header's button of the open panel, which gets the keyboard back.
    pub(super) panel_button: Option<(Panel, Id)>,
    /// The panel was just opened by keyboard, so it takes the keyboard when it is drawn.
    pub(super) enter_panel: bool,
    pub view: View,
    pub draft: String,
    /// The person being checked in the Security panel.
    pub verifying: Option<Verifying>,
    pub(crate) notice: Option<(String, Instant)>,
    pub(crate) mobile_invite: bool,
    /// Whether the blur-off notice has been shown as a toast, so it shows once.
    blur_notice_shown: bool,
    /// The call stats overlay is on.
    pub stats: bool,
    /// The Share picker, while it is open.
    pub picker: Option<SharePicker>,
    /// Who is sharing their screen, by participant id.
    pub(super) sharers: Vec<u32>,
    /// Who is sending computer sound with their share, by participant id.
    pub(super) sounding: Vec<u32>,
    pub(crate) tile_motion: layout::Motion,
    /// Who holds the stage in Focus view, kept between frames for the speaker hold.
    pub(crate) focus: Option<speaker::Focus>,
    /// The host's reminder about someone who has waited a while (`lobby_reminder.rs`).
    pub(crate) reminder: crate::lobby_reminder::Reminder,
    /// The host's Lobby alerts switch, copied to and from `VeilApp::lobby_alerts` each frame.
    pub(crate) lobby_alerts: bool,
    /// The warning before the host turns the lobby off is open (`lobby_gate.rs`).
    pub(crate) lobby_warning: bool,
    /// The host's leave dialog in a persistent call (`handover_ui.rs`), while open.
    pub(crate) leave_dialog: Option<crate::handover_ui::LeaveDialog>,
    /// Someone removed earlier, after the first Admit click (`handover_ui.rs`).
    pub(crate) confirm_admit: Option<u32>,
    /// The host's firewall check, for the warning when its rendezvous stops answering.
    pub(crate) firewall: Option<crate::firewall::Firewall>,
    /// The real call; `None` in a demo. Dropping it leaves the call.
    engine: Option<Engine>,
}

impl CallView {
    pub fn new(call: Call, engine: Option<Engine>) -> Self {
        Self {
            engine,
            call,
            panel: None,
            panel_button: None,
            enter_panel: false,
            view: View::Group,
            draft: String::new(),
            verifying: None,
            notice: None,
            mobile_invite: false,
            blur_notice_shown: false,
            stats: false,
            picker: None,
            sharers: Vec::new(),
            sounding: Vec::new(),
            tile_motion: layout::Motion::default(),
            focus: None,
            reminder: crate::lobby_reminder::Reminder::default(),
            lobby_alerts: true,
            lobby_warning: false,
            leave_dialog: None,
            confirm_admit: None,
            firewall: None,
        }
    }

    /// Work that runs every pass, also while the window is minimised (`App::logic`): the
    /// demo's timeline, which asks for its own next pass since the interface's does not run.
    pub(crate) fn logic(&mut self, ctx: &egui::Context, now: Instant) {
        if self.call.demo {
            crate::demo::tick(&mut self.call, now);
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    /// Whether the engine has ended the call. Current even while the interface is not drawn.
    pub(crate) fn over(&self) -> bool {
        let ended = self.engine.as_ref().is_some_and(Engine::over);
        ended || matches!(self.call.status, CallStatus::Ended(_))
    }

    /// Who is waiting in your lobby, by id and name, straight from the engine, so it is
    /// current even while the interface is not drawn. Empty unless you host.
    pub(crate) fn waiting(&self) -> Vec<(u32, String)> {
        // With the lobby off nobody new waits, so there is nothing to alert about.
        if !self.call.is_host || !self.call.lobby_on {
            return Vec::new();
        }
        match &self.engine {
            Some(engine) => engine.lobby(),
            None => self
                .call
                .lobby
                .iter()
                .map(|w| (w.id, w.name.clone()))
                .collect(),
        }
    }

    /// Lets someone in from the lobby.
    pub(crate) fn admit(&mut self, id: u32) {
        self.call.admit(id);
        self.notify("Admitted. A new key epoch started.");
    }

    pub fn notify(&mut self, text: &str) {
        self.notice = Some((text.to_string(), Instant::now()));
    }

    /// Moves the stage to whoever is speaking, with the speaker hold. Runs in both views,
    /// so switching to Focus opens on whoever is talking.
    pub(crate) fn update_focus(&mut self) {
        let seats: Vec<_> = self.call.participants.iter().map(Seat::from).collect();
        self.focus = speaker::pick(self.focus, &seats, Instant::now());
    }

    /// Whether anyone, you included, is sharing a screen.
    pub(crate) fn sharing(&self, app: &VeilApp) -> bool {
        !self.sharers.is_empty() || app.share_video().is_some()
    }

    pub(crate) fn watch_tiles(&self, tiles: Vec<(u32, f32)>) {
        if let Some(engine) = &self.engine {
            engine.watch(tiles);
        }
    }

    /// Puts the invite link on the clipboard and says so.
    pub fn copy_invite(&mut self, ctx: &egui::Context) {
        if self.call.invite.is_empty() {
            self.notify("The invite link is not ready yet.");
        } else {
            crate::mobile::copy(ctx, &self.call.invite);
            self.notify("Invite link copied. It lets one person in.");
        }
    }

    /// Puts the full invite link on the clipboard, for a guest the short one cannot reach.
    pub fn copy_full_invite(&mut self, ctx: &egui::Context) {
        crate::mobile::copy(ctx, &self.call.invite_full);
        self.notify("Full invite link copied. It lets one person in.");
    }

    /// The host is alone in a real call: show the invite where it cannot be missed.
    fn waiting_for_guests(&self) -> bool {
        self.call.is_host
            && !self.call.demo
            && self.call.status == CallStatus::Live
            && self.call.participants.len() < 2
    }

    /// Hands the engine what you decided, and takes from it what the call looks like now.
    pub(crate) fn follow(&mut self, app: &mut VeilApp, now: Instant) {
        if let Some(engine) = &self.engine {
            let was_live = matches!(
                self.call.status,
                CallStatus::Live | CallStatus::Reconnecting
            );
            for action in self.call.outbox.drain(..) {
                engine.act(action);
            }
            engine.sync(&mut self.call, now);
            let mut snapshot = engine.diagnostics();
            snapshot.camera = app.media.camera_evidence();
            snapshot.microphone = app.media.microphone_evidence();
            let (camera, mic) = {
                #[cfg(target_os = "android")]
                {
                    veil_media::ffi::android::permission_state()
                }
                #[cfg(not(target_os = "android"))]
                {
                    (true, true)
                }
            };
            snapshot.camera = snapshot.camera.with_permission(app.want_camera, camera);
            snapshot.microphone = snapshot.microphone.with_permission(app.want_mic, mic);
            app.diagnostics.call = Some(snapshot);
            app.upload_remote(engine.take_pictures());
            self.sharers = engine.sharers();
            self.sounding = engine.sounding();
            app.keep_screens(&self.sharers);
            // A guest's timer starts when the host lets them in, not in the lobby.
            if !was_live && self.call.status == CallStatus::Live && !self.call.is_host {
                self.call.started = now;
            }
        }
    }

    /// Draws the call. Returns false when you leave.
    pub fn show(&mut self, app: &mut VeilApp, ui: &mut egui::Ui) -> bool {
        let now = Instant::now();
        self.follow(app, now);
        if matches!(self.call.status, CallStatus::Ended(_)) {
            crate::invite_qr::clear(ui.ctx());
            return false;
        }
        if self.panel == Some(Panel::Chat) {
            self.call.unread = 0;
        }
        if app.share.take_stopped() {
            self.notify("Screen sharing stopped.");
        }
        if let Some(why) = app.share.sound.take_error() {
            self.notify(&why);
        }
        // Each link lets one person in, so the host learns when one was used.
        if self.call.invites_used > self.call.invites_told {
            self.call.invites_told = self.call.invites_used;
            self.notify(super::invite::USED);
        }
        // The host or a moderator asked you to mute. You can unmute again.
        if let Some(by) = self.call.mute_asked.take() {
            if app.media.mic_on() {
                super::controls::toggle_mic(app);
            }
            let msg = format!("{by} muted you. Unmute when you are ready.");
            self.notify(&msg);
        }
        self.sync_you(app);
        crate::handover_ui::forget_who_left(self);
        // Asking to verify, on both desktop and phone (`verify_ask.rs`).
        let verify_stay =
            super::verify_ask::show(self, ui.ctx()) || crate::handover_ui::leave_clicked(self);
        if cfg!(target_os = "android") {
            return crate::mobile::call(self, app, ui) && verify_stay;
        }
        self.shortcuts(app, ui);
        if overlay::escape(ui, "call") && self.panel.is_some() {
            panels::close(self, ui.ctx());
        }
        call_top::show(self, ui, now);
        let stay = controls::bar(self, app, ui) && verify_stay;
        self.lobby_alerts = app.lobby_alerts;
        let listed = matches!(self.panel, Some(Panel::Audio | Panel::Video));
        if let Some(devices) = app.device_watch.tick(listed) {
            app.devices = devices;
        }
        if let Some(panel) = self.panel {
            panels::show(self, app, ui, panel, now);
        }
        app.lobby_alerts = self.lobby_alerts;
        crate::lobby_reminder::show(self, ui, now);
        crate::lobby_gate::show(self, ui.ctx());
        crate::handover_ui::show(self, ui);
        // The stage's panel would forget the reading direction.
        let mirrored = rtl(ui);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAGE).inner_margin(Margin {
                top: 8,
                ..Margin::symmetric(S6 as i8, 0)
            }))
            .show(ui, |ui| {
                ui.with_layout(column(mirrored), |ui| self.stage(app, ui, now));
            });
        app.share.tick();
        if app.share.take_change_asked() && self.picker.is_none() {
            self.picker = Some(SharePicker::open(app));
        }
        if let Some(mut picker) = self.picker.take()
            && picker.show(app, ui)
        {
            self.picker = Some(picker);
        }
        share_bar::show(app, ui.ctx());
        if self.call.is_host && !self.call.demo {
            let copied = crate::invite_qr::show(ui, &self.call.invite_full);
            if copied {
                self.copy_full_invite(ui.ctx());
            }
        }
        overlay::page_drawn(ui, "call");
        // The timer and the demo speakers move on their own.
        ui.ctx().request_repaint_after(Duration::from_millis(250));
        if !stay {
            crate::invite_qr::clear(ui.ctx());
        }
        stay
    }

    /// Your own tile follows the devices and the microphone level.
    fn sync_you(&mut self, app: &VeilApp) {
        let speaking =
            app.media.mic_on() && crate::engine::still_speaking(app.loud_at, Instant::now());
        if let Some(you) = self.call.you_mut() {
            you.muted = !app.media.mic_on();
            you.camera = app.media.camera_on();
            you.speaking = speaking;
        }
    }

    fn shortcuts(&mut self, app: &mut VeilApp, ui: &egui::Ui) {
        use crate::shortcuts::{MUTE, STATS, VIDEO};
        let (mute, video, stats) = ui.input_mut(|i| {
            (
                i.consume_shortcut(&MUTE),
                i.consume_shortcut(&VIDEO),
                i.consume_shortcut(&STATS),
            )
        });
        if mute {
            controls::toggle_mic(app);
        }
        if video {
            controls::toggle_camera(app);
        }
        if stats {
            self.stats = !self.stats;
        }
    }

    fn stage(&mut self, app: &VeilApp, ui: &mut egui::Ui, now: Instant) {
        match app.media.blur_notice() {
            Some(text) if !self.blur_notice_shown => {
                self.notify(&text);
                self.blur_notice_shown = true;
            }
            None => self.blur_notice_shown = false,
            Some(_) => {}
        }
        let area = ui.available_rect_before_wrap();
        let waiting = self.waiting_for_guests();
        // On the way in there is nobody to lay out: the stage says where joining stands.
        let joining = !self.call.demo && super::joining::line(&self.call).is_some();
        let waiting_area = if joining {
            super::joining::stage(self, app, ui, area);
            None
        } else {
            super::bento::show(self, app, ui, area, waiting)
        };
        if self.stats {
            self.show_stats(app, ui, area);
        }
        if let Some(invite_area) = waiting_area {
            invite::card(self, ui, invite_area);
        }
        notes::show(self, ui, area, S3, !joining);
        notes::news(self, ui, area.bottom(), now);
    }

    /// The call stats: a table over the stage, or the phone's sheet.
    pub(crate) fn show_stats(&mut self, app: &VeilApp, ui: &egui::Ui, area: Rect) {
        let (measured, levels) = self.engine.as_ref().map(Engine::stats).unwrap_or_default();
        let shown = stats::Shown {
            call: &self.call,
            stats: &measured,
            levels: &levels,
            mic: app.media.mic_on().then_some(app.level),
            sharing: app.share.is_sharing(),
        };
        match form(ui.ctx()) {
            Form::Desktop => stats::overlay(ui, area, &shown),
            Form::Phone => self.stats = stats::sheet(ui, &shown),
        }
    }
}

pub fn toggle(open: Option<Panel>, panel: Panel) -> Option<Panel> {
    if open == Some(panel) {
        None
    } else {
        Some(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_a_panel_opens_switches_and_closes() {
        assert_eq!(toggle(None, Panel::Chat), Some(Panel::Chat));
        assert_eq!(
            toggle(Some(Panel::Chat), Panel::People),
            Some(Panel::People)
        );
        assert_eq!(toggle(Some(Panel::People), Panel::People), None);
    }
}
