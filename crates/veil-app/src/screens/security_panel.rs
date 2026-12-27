//! The Security panel: is this call encrypted, and who have you checked?
//!
//! Purpose: checking someone should not mean reading 60 digits. Each person copies a short
//! message with their code, sends it through another app and pastes the message they get back.
//! Veil finds the code in it, compares all 60 digits (`veil_security::safety`) and marks the
//! person verified when they match. With two or more others, `group_check.rs` checks everyone
//! through one group chat.
//!
//! Invariants:
//! - One person is open at a time (`CallView::verifying`).
//! - Nobody can be marked verified without a safety number to compare.
//! - Your own code pasted back never counts as a match.
//! - Comparing digits by hand stays available, for someone on an older version of Veil.
//! - "Verified" is only a label for a device you compared. The host still admits.
//! - In a demo call the panel says the codes are made up.
//! - How someone is connected is a tooltip: it says nothing about who they are.

use eframe::egui::{Align, Color32, CornerRadius, Frame, Margin, Sense, Ui, accesskit::Live, vec2};
use veil_security::safety::CodeCheck;

use crate::i18n::{hover_text, tr, trf};
use crate::icons::Icon;
use crate::model::LinkPath;
use crate::parts::layout::{column, rtl};
use crate::parts::{chip, text};
use crate::screens::call::CallView;
use crate::screens::group_check::{self, Group};
use crate::screens::panels::{scrolled, short_name};
use crate::theme::{self, MUTED, R_MD, S1, S2, S3, S4, TILE, Type};

mod digits;
mod person;

pub use digits::digits;

/// The person open in the panel, and what has been entered for them.
pub struct Verifying {
    id: u32,
    pasted: String,
    by_hand: bool,
}

impl Verifying {
    fn new(id: u32) -> Self {
        Self {
            id,
            pasted: String::new(),
            by_hand: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Verified,
    Unverified,
    /// No safety number yet, so there is nothing to compare.
    Connecting,
}

impl Status {
    fn of(verified: bool, safety: &str) -> Self {
        if verified {
            Self::Verified
        } else if safety.is_empty() {
            Self::Connecting
        } else {
            Self::Unverified
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Verified => crate::i18n::tr("Verified"),
            Self::Unverified => crate::i18n::tr("Not verified"),
            Self::Connecting => crate::i18n::tr("Connecting"),
        }
    }
}

/// What the person did in the open section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Ask them to verify in the call (`verify_ask.rs`).
    Ask,
    Copied,
    Confirmed,
    Forgot,
}

/// The line under "Encrypted".
fn summary(verified: usize, total: usize) -> String {
    match (verified, total) {
        (_, 0) => crate::i18n::tr("Nobody else is here yet").to_owned(),
        (v, t) if v == t => crate::i18n::tr("Everyone verified").to_owned(),
        (_, 1) => crate::i18n::tr("Not verified yet").to_owned(),
        (v, t) => crate::i18n::trf(
            "{v} of {t} people verified",
            &[("v", &v.to_string()), ("t", &t.to_string())],
        ),
    }
}

/// Who is open after `id`'s row is clicked. Opening someone starts with an empty form.
fn toggled(open: Option<Verifying>, id: u32) -> Option<Verifying> {
    match open {
        Some(current) if current.id == id => None,
        _ => Some(Verifying::new(id)),
    }
}

/// What to say about a pasted code, and in which colour. `None` when nothing needs saying.
fn paste_message(check: CodeCheck) -> Option<(&'static str, &'static str, Color32)> {
    match check {
        CodeCheck::Match => None,
        CodeCheck::OwnCode => Some((
            crate::i18n::tr("That is your own code."),
            crate::i18n::tr("Paste the code they sent you."),
            theme::WARN,
        )),
        CodeCheck::Different => Some((
            crate::i18n::tr("Codes do not match."),
            crate::i18n::tr(
                "Check it came from them. If it did, someone may be listening: leave the call.",
            ),
            theme::DANGER_TEXT,
        )),
        CodeCheck::NotACode => Some((
            crate::i18n::tr("That is not a Veil code."),
            crate::i18n::tr(
                "Paste the whole message they sent you. It has a line starting VEIL-A or VEIL-B.",
            ),
            MUTED,
        )),
    }
}

fn connection_hint(path: LinkPath) -> &'static str {
    match path {
        LinkPath::Direct => crate::i18n::tr("Connected directly."),
        LinkPath::Punched => crate::i18n::tr("Connected directly, through both routers."),
        LinkPath::Relayed => crate::i18n::tr("Connected through a relay. It cannot read the call."),
        LinkPath::Forwarder => {
            crate::i18n::tr("Connected through a forwarder. It cannot read the call.")
        }
        LinkPath::Pending => crate::i18n::tr("Still connecting."),
    }
}

pub fn show(view: &mut CallView, ui: &mut Ui) {
    scrolled(ui, "security", |ui| contents(view, ui));
}

fn contents(view: &mut CallView, ui: &mut Ui) {
    let demo = view.call.demo;
    let others = || view.call.participants.iter().filter(|p| !p.is_you);
    let total = others().count();
    let verified = others().filter(|p| p.verified).count();
    state(ui, view.call.epoch, demo);
    let number = if demo {
        crate::demo::group_number(view.call.epoch)
    } else {
        view.call.group.clone()
    };
    let your_name = view.call.you().map(|p| p.name.clone()).unwrap_or_default();
    let group = Group {
        number: &number,
        epoch: view.call.epoch,
        demo,
        your_name: &your_name,
    };
    let checked = group_check::show(ui, &group, others());

    ui.add_space(S2);
    hover_text(
        text::section(ui, &summary(verified, total)),
        tr("Verifying is optional. It proves nobody is secretly between you and this person."),
    );
    let mut open = view.verifying.take();
    let mut done = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    for person in others() {
        let mine = open.as_mut().filter(|o| o.id == person.id);
        let (pressed, step) = person::show(ui, person, &your_name, demo, mine);
        if pressed {
            open = toggled(open.take(), person.id);
        } else if let Some(step) = step {
            done = Some((person.id, person.name.clone(), step));
        }
    }
    view.verifying = open;
    for id in &checked {
        view.call.set_verified(*id, true);
    }
    match checked.as_slice() {
        [] => {}
        many => view.notify(&crate::i18n::plural(
            "1 person verified|{n} people verified",
            many.len(),
        )),
    }
    match done {
        Some((_, _, Step::Copied)) => view.notify(tr("Your code is copied")),
        Some((id, name, Step::Ask)) => {
            let opened = view.call.ask_verify(id);
            view.verifying = None;
            if opened && !view.call.demo {
                let name = short_name(&name);
                view.notify(&trf("Asked {name} to verify", &[("name", &name)]));
            }
        }
        Some((id, name, Step::Confirmed)) => {
            view.call.set_verified(id, true);
            view.verifying = None;
            view.notify(&trf("{name} is verified", &[("name", &name)]));
        }
        Some((id, _, Step::Forgot)) => {
            view.call.set_verified(id, false);
            view.verifying = None;
        }
        None => {}
    }
}

/// A block in the panel, filled so it reads as one thing.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(TILE)
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::same(S4 as i8))
        .show(ui, |ui| {
            ui.with_layout(column(rtl()), |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = S2;
                add(ui)
            })
            .inner
        })
        .inner
}

/// A line that answers what was just pasted, read out when it appears.
pub fn said(ui: &mut Ui, words: &str, colour: Color32) -> eframe::egui::Response {
    let line = text::coloured(ui, words, Type::Small, colour);
    ui.ctx()
        .accesskit_node_builder(line.id, |node| node.set_live(Live::Polite));
    line
}

/// Whether the call is encrypted, which it always is.
fn state(ui: &mut Ui, epoch: u64, demo: bool) {
    card(ui, |ui| {
        crate::i18n::row(ui, Align::Min, |ui| {
            ui.spacing_mut().item_spacing.x = S3;
            let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            Icon::Shield.paint(ui.painter(), rect.center(), 24.0, theme::SPEAKING);
            ui.with_layout(column(rtl()), |ui| {
                ui.spacing_mut().item_spacing.y = S1;
                let title = text::coloured(ui, "Encrypted", Type::Bar, theme::SPEAKING);
                let tip = trf(
                    "Encrypted on each device. Relays and forwarders cannot open it.\nKey {epoch}: a new key starts whenever someone joins or leaves.",
                    &[("epoch", &epoch.to_string())],
                );
                hover_text(title, &tip);
                text::muted(
                    ui,
                    "Only people in this call can see or hear it.",
                    Type::Small,
                );
                if demo {
                    chip::warning(ui, "demo", "These codes are made up for the demo call.");
                }
            });
        });
    });
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::person::share_message;
    use super::*;
    use veil_security::safety::{Side, check_code, share_code};

    #[test]
    fn nobody_can_be_verified_without_a_number() {
        assert_eq!(Status::of(false, ""), Status::Connecting);
        assert_eq!(Status::of(false, "12345"), Status::Unverified);
    }

    #[test]
    fn a_verified_person_stays_verified_while_their_number_loads() {
        assert_eq!(Status::of(true, ""), Status::Verified);
        assert_eq!(Status::of(true, "12345"), Status::Verified);
    }

    #[test]
    fn the_summary_counts_people() {
        assert_eq!(summary(0, 0), "Nobody else is here yet");
        assert_eq!(summary(0, 1), "Not verified yet");
        assert_eq!(summary(1, 4), "1 of 4 people verified");
        assert_eq!(summary(4, 4), "Everyone verified");
    }

    #[test]
    fn one_person_is_open_at_a_time() {
        let open = toggled(None, 1);
        assert_eq!(open.as_ref().map(|o| o.id), Some(1));
        let open = toggled(open, 2);
        assert_eq!(open.as_ref().map(|o| o.id), Some(2));
        assert!(toggled(open, 2).is_none());
    }

    #[test]
    fn switching_person_clears_the_pasted_code() {
        let mut open = Verifying::new(1);
        open.pasted = String::from("VEIL-A 1");
        let next = toggled(Some(open), 2).expect("second person opens");
        assert!(next.pasted.is_empty());
    }

    #[test]
    fn every_failed_paste_says_why() {
        assert!(paste_message(CodeCheck::Match).is_none());
        for check in [
            CodeCheck::OwnCode,
            CodeCheck::Different,
            CodeCheck::NotACode,
        ] {
            assert!(paste_message(check).is_some());
        }
    }

    #[test]
    fn the_copied_message_names_both_people_and_still_checks() {
        let number = crate::demo::safety_number(1);
        let theirs = share_message("Sam", "Jo", &share_code(&number, Side::B));
        assert!(theirs.starts_with("Veil code from Sam for Jo."));
        assert_eq!(check_code(&number, Side::A, &theirs), CodeCheck::Match);
    }

    #[test]
    fn relayed_calls_say_the_relay_cannot_read_them() {
        for path in [LinkPath::Relayed, LinkPath::Forwarder] {
            assert!(connection_hint(path).contains("cannot read"));
        }
    }
}
