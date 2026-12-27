//! Leaving from the phone: the question Android's back gesture asks before it ends your call.
//!
//! Invariant: closing the question, or pressing back again, stays in the call.

use eframe::egui;

use crate::model::Call;
use crate::parts::button::{Button, pair};
use crate::parts::overlay::{DIALOG, overlay};
use crate::parts::text;
use crate::theme::{MUTED, Type};

/// Asks before leaving, when back was pressed. True once the person chose to leave.
pub fn confirmed(ui: &egui::Ui) -> bool {
    asked(ui, "")
}

/// The same question, which also tells a host what leaving does to everyone else.
#[allow(dead_code)] // Until `mobile/call.rs` (#178) calls it in place of `confirmed`.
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
    let asking = egui::Id::unique("mobile-leave");
    let ctx = ui.ctx();
    if !ctx.data(|data| data.get_temp(asking)).unwrap_or(false) {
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
        ctx.data_mut(|data| data.remove::<bool>(asking));
    }
    leave
}

#[cfg(all(test, windows))]
mod tests;
