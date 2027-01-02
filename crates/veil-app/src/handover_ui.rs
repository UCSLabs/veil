//! A persistent call's handover (ADR 0010 §5, §7, §8 and §9): the host's leave dialog, the
//! member's Available to host switch, the relay question and the one-line notices. The dialogs
//! are sheets on the phone, where plain Leave counts as Automatic and asks nothing.
//!
//! Invariants:
//! - Automatic (best connection) is the default pick, and the list shows names and a
//!   Good/OK/Poor word only.
//! - The dialog says whether the call goes on or ends for everyone before anything is pressed.
//! - Ending the call for everyone while others could take over is asked twice.
//! - Closing the relay question leaves the call: silence never shows someone your address. So a
//!   press beside it does nothing: it opens unasked, perhaps under a press meant for a button.
//! - Available to host is off by default and disabled while Hide my address is on.
//! - Admitting someone removed earlier in this call takes a second click.

use eframe::egui::{self, Rect, ScrollArea, Sense, Ui, vec2};

use crate::icons::Icon;
use crate::model::handover::{Handover, Stage};
use crate::parts::button::{Button, danger_link, pair};
use crate::parts::layout::{Form, form};
use crate::parts::overlay::{DIALOG, overlay, question};
use crate::parts::row::{Row, inset_group};
use crate::parts::text;
use crate::screens::call::CallView;
use crate::theme::{self, MUTED, S2, S8, TEXT, Type, WARN};

/// The leave dialog's state while it is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaveDialog {
    /// The person picked, or `None` for Automatic.
    pub pick: Option<u32>,
    /// End call for everyone was pressed, and is being asked about.
    pub ending: bool,
}

/// What was pressed in the leave dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Close,
    HandOver(Option<u32>),
    End,
}

pub const AVAILABLE_TIP: &str = "If the host leaves, you may take over. Your address goes into \
    new invite links, and Veil may open a port on your router if you allow that in Settings.";
pub const HIDDEN_TIP: &str = "Turn off Hide my address to host.";
pub const PERSISTENT_TIP: &str = "The call goes on when you leave. Someone who said they are \
    available takes over hosting. Earlier invite links stop working when the host changes.";
const AUTOMATIC_TIP: &str = "Veil picks the available person with the best connection.";
pub(crate) const NOBODY: &str = "No one can take over. Leaving ends the call for everyone.";
const FAILED: &str = "Could not hand over. End the call for everyone, or stay?";
pub(crate) const GOES_ON: &str = "The call goes on with the new host.";
const ENDS: &str = "Ends the call for everyone.";
const LEAVE: &str = "Leave the call";
const END: &str = "End call for everyone";
const LINKS: &str = "Earlier invite links no longer work.";

/// Leave was clicked. Returns whether to stay in the call: a persistent call's host gets
/// the dialog first.
pub fn leave_clicked(view: &mut CallView) -> bool {
    if view.call.asks_before_leaving() {
        view.leave_dialog = Some(LeaveDialog::default());
        return true;
    }
    false
}

/// The member's switch, for the People panel.
pub fn row(view: &mut CallView, ui: &mut egui::Ui) {
    let handover = &view.call.handover;
    if view.call.is_host || view.call.demo || !handover.persistent {
        return;
    }
    let hidden = handover.hide_address;
    let mut on = handover.available && !hidden;
    let before = on;
    Row::new("Available to host")
        .detail(if hidden { HIDDEN_TIP } else { "" })
        .hint(AVAILABLE_TIP)
        .enabled(!hidden)
        .switch(ui, &mut on);
    if on != before {
        view.call.set_available(on);
    }
}

/// Shows whatever handover dialog or notice is due this frame.
pub fn show(view: &mut CallView, ui: &Ui) {
    if let Some(notice) = view.call.handover.notice.take() {
        view.notify(&notice);
    }
    if view.leave_dialog.is_some() && !view.call.is_host {
        view.leave_dialog = None;
    }
    if let Some(name) = view.call.handover.relay_ask.clone()
        && let Some(stay) = relay_question(ui, &name)
    {
        view.call.answer_relay(stay);
    }
    if let Some(mut state) = view.leave_dialog {
        let pressed = leave_dialog(ui, &mut state, &view.call.handover);
        view.leave_dialog = act(view, state, pressed);
    }
}

/// Carries out what was pressed. Returns the dialog's state, or `None` once it closes.
fn act(view: &mut CallView, state: LeaveDialog, pressed: Option<Pressed>) -> Option<LeaveDialog> {
    match pressed {
        None => Some(state),
        Some(Pressed::End) => {
            view.call.end_for_everyone();
            None
        }
        // Kept open: it shows "Handing over to Ana…" until the call ends here.
        Some(Pressed::HandOver(pick)) => {
            view.call.hand_over(pick);
            Some(state)
        }
        // While handing over, closing the dialog does not stop it.
        Some(Pressed::Close) => {
            // Staying after one failed, so it can be tried again.
            if view.call.handover.stage == Stage::Failed {
                view.call.stay_host();
            }
            matches!(view.call.handover.stage, Stage::Handing(_)).then_some(state)
        }
    }
}

/// The host of a persistent call is leaving: who hosts next, or does it end for everyone?
fn leave_dialog(ui: &Ui, state: &mut LeaveDialog, handover: &Handover) -> Option<Pressed> {
    let mut pressed = None;
    let form = form(ui.ctx());
    // A handover under way cannot be cancelled, so the sheet must not offer to.
    let handing_over = matches!(handover.stage, Stage::Handing(_));
    let close = if form == Form::Desktop || handing_over {
        "Close"
    } else {
        "Cancel"
    };
    let room = ui.ctx().content_rect().height();
    let open = overlay(ui, "hand-over", LEAVE, close, DIALOG, |ui| {
        pressed = match &handover.stage {
            Stage::Handing(name) => {
                handing(ui, name);
                None
            }
            Stage::Failed => {
                line(ui, FAILED);
                let stay = Button::secondary("Stay").hint("You stay the host.");
                end_or(ui, stay)
            }
            Stage::Idle if handover.choices.is_empty() => {
                line(ui, NOBODY);
                // The sheet has Cancel in its head, and two would sound the same.
                end_or(ui, Button::secondary(if form == Form::Phone { "Stay" } else { "Cancel" }))
            }
            Stage::Idle if state.ending => {
                line(ui, "End the call for everyone?");
                let answer = end_or(ui, Button::secondary("Back"));
                if answer == Some(Pressed::Close) {
                    state.ending = false;
                    None
                } else {
                    answer
                }
            }
            Stage::Idle => pick(ui, form, room, state, handover),
        };
    });
    if open { pressed } else { Some(Pressed::Close) }
}

/// Who hosts next, the button that hands over, and the way to end it for everyone instead.
fn pick(
    ui: &mut Ui,
    form: Form,
    room: f32,
    state: &mut LeaveDialog,
    handover: &Handover,
) -> Option<Pressed> {
    line(ui, "Pick who hosts next, so the call goes on.");
    line(ui, LINKS);
    // The list scrolls by itself, so the buttons stay in view however many can take over.
    ScrollArea::vertical()
        .id_salt("hand-over-list")
        .max_height((room - 360.0).max(120.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            inset_group(ui, |ui| {
                let automatic = Row::new("Automatic (best connection)").hint(AUTOMATIC_TIP);
                if automatic.tick(ui, state.pick.is_none()).clicked() {
                    state.pick = None;
                }
                for person in &handover.choices {
                    let row = Row::new(&person.name)
                        .value(person.bar.label())
                        .hint("Connection, from their own report.");
                    if row.tick(ui, state.pick == Some(person.id)).clicked() {
                        state.pick = Some(person.id);
                    }
                }
            });
        });
    ui.add_space(S2);
    let hand_over = Button::primary("Hand over and leave")
        .hint(GOES_ON);
    let mut pressed = None;
    let go = match form {
        Form::Desktop => {
            let (cancel, go) = pair(ui, Button::secondary("Cancel"), hand_over);
            if cancel.clicked() {
                pressed = Some(Pressed::Close);
            }
            go
        }
        // The sheet has Cancel in its head.
        Form::Phone => hand_over.wide().show(ui),
    };
    if go.clicked() {
        pressed = Some(Pressed::HandOver(state.pick));
    }
    if danger_link(ui, END).clicked() {
        state.ending = true;
    }
    pressed
}

/// `other`, which changes nothing, beside ending the call for everyone.
fn end_or(ui: &mut Ui, other: Button<'_>) -> Option<Pressed> {
    ui.add_space(S2);
    let (other, end) = pair(ui, other, Button::danger("End call").hint(ENDS));
    if end.clicked() {
        Some(Pressed::End)
    } else {
        other.clicked().then_some(Pressed::Close)
    }
}

/// Waiting for the new host to be ready.
fn handing(ui: &mut Ui, name: &str) {
    let words = if name.is_empty() {
        "Handing over…".to_owned()
    } else {
        format!("Handing over to {name}…")
    };
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), S8), Sense::hover());
    egui::Spinner::new()
        .color(theme::LINK)
        .paint_at(ui, Rect::from_center_size(row.center(), vec2(S8, S8)));
    text::centred(ui, &words, Type::Body, TEXT);
    line(ui, LINKS);
    ui.add_space(S2);
}

/// One quiet line under the title, saying what will happen.
fn line(ui: &mut Ui, words: &str) {
    text::centred(ui, words, Type::Secondary, MUTED);
}

/// Relay-only member: the new host's relay is another machine. `Some(true)` to stay, and
/// `Some(false)` to leave, which is also what closing means.
fn relay_question(ui: &Ui, name: &str) -> Option<bool> {
    let mut answer = None;
    let open = question(
        ui,
        "relay-change",
        "Your relay changes",
        // Closing leaves too, and says so in other words than the button below.
        "Leave call",
        DIALOG,
        |ui| {
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), S8), Sense::hover());
            Icon::Shield.paint(ui.painter(), row.center(), 28.0, WARN);
            let prompt = format!(
                "Your relay changes to {name}'s computer. {name} will be able to see your IP address. Stay in the call?"
            );
            text::centred(ui, &prompt, Type::Secondary, TEXT);
            ui.add_space(S2);
            let (leave, stay) = pair(ui, Button::secondary("Leave"), Button::primary("Stay"));
            if leave.clicked() {
                answer = Some(false);
            }
            if stay.clicked() {
                answer = Some(true);
            }
        },
    );
    if open {
        answer
    } else {
        Some(answer.unwrap_or(false))
    }
}

/// The lobby tag for someone removed or declined earlier in this call.
pub fn removed_tag(ui: &mut egui::Ui) {
    text::coloured(ui, "Removed earlier", Type::Small, WARN)
        .on_hover_text("Removed or declined earlier in this call. Admit asks you to confirm.");
}

/// What Admit asks for before it lets back in someone removed earlier.
pub const ADMIT_AGAIN: &str = "Removed earlier in this call. Click Admit again to let them in.";

/// Whether someone waiting was removed or declined earlier in this call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removed {
    No,
    Yes,
    /// Yes, and Admit was clicked once.
    Asking,
}

impl Removed {
    pub fn of(view: &CallView, id: u32) -> Self {
        match view.call.handover.removed_earlier.contains(&id) {
            false => Self::No,
            true if view.confirm_admit == Some(id) => Self::Asking,
            true => Self::Yes,
        }
    }
}

/// Admit was clicked for `id`. Someone removed earlier needs a second click.
pub fn admit_clicked(view: &mut CallView, id: u32) -> bool {
    if !view.call.handover.removed_earlier.contains(&id) || view.confirm_admit == Some(id) {
        view.confirm_admit = None;
        return true;
    }
    view.confirm_admit = Some(id);
    view.notify(ADMIT_AGAIN);
    false
}

/// Someone who left the lobby between two clicks is asked about afresh if they come back.
pub fn forget_who_left(view: &mut CallView) {
    let lobby = &view.call.lobby;
    view.confirm_admit = view
        .confirm_admit
        .filter(|id| lobby.iter().any(|waiting| waiting.id == *id));
}

#[cfg(all(test, windows))]
mod tests;
