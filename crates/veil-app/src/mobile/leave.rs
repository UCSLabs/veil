//! Leaving from the phone: the question Android's back gesture asks before it ends your call.
//!
//! Invariants:
//! - Closing the question, or pressing back again, stays in the call.
//! - The question goes with the call it was about ([`forget`]).

use eframe::egui;

use crate::model::Call;
use crate::parts::button::{Button, pair};
use crate::parts::overlay::{DIALOG, overlay};
use crate::parts::text;
use crate::theme::{MUTED, Type};

fn asking() -> egui::Id {
    egui::Id::unique("mobile-leave")
}

/// Android's back was pressed in a call: ask.
#[cfg(any(target_os = "android", test))]
pub fn ask(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(asking(), true));
}

/// The call is over, so there is nothing left to ask.
pub fn forget(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<bool>(asking()));
}

/// Whether the person chose to leave. A host is told what leaving does to everyone else.
pub fn confirmed_for(ui: &egui::Ui, call: &Call) -> bool {
    asked(ui, what_happens(call))
}

/// What happens to the others when you leave: nothing to say unless you host. The phone hands
/// a persistent call over to the best connection.
fn what_happens(call: &Call) -> &'static str {
    let handover = &call.handover;
    match (call.is_host && !call.demo, handover.persistent) {
        (false, _) => "",
        (true, false) => "Leaving ends the call for everyone.",
        (true, true) if handover.choices.is_empty() => {
            "No one can take over. Leaving ends the call for everyone."
        }
        (true, true) => "The call goes on with the new host.",
    }
}

fn asked(ui: &egui::Ui, happens: &str) -> bool {
    let ctx = ui.ctx();
    if !ctx.data(|data| data.get_temp(asking())).unwrap_or(false) {
        return false;
    }
    let (mut leave, mut stay) = (false, false);
    let open = overlay(
        ui,
        "mobile-leave",
        "Leave this call?",
        "Cancel",
        DIALOG,
        |ui| {
            if !happens.is_empty() {
                text::centred(ui, happens, Type::Secondary, MUTED);
            }
            let (no, yes) = pair(
                ui,
                Button::secondary("Stay in call"),
                Button::danger("Leave call"),
            );
            (stay, leave) = (no.clicked(), yes.clicked());
        },
    );
    if leave || stay || !open {
        forget(ctx);
    }
    leave
}

#[cfg(all(test, windows))]
mod tests;
