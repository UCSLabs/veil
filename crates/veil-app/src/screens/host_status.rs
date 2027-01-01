//! What a host should know about how guests reach the call: the rendezvous server, the router's
//! port, and whether the call answers from outside. Shown in the People panel and the phone's
//! invite, one short line each with the detail in its tooltip.

use eframe::egui::{self, RichText};

use crate::model::{Reachable, RouterPort};
use crate::screens::call::CallView;
use crate::screens::firewall_note::{self, Place};
use crate::theme::{self, MUTED};

/// For a host who asked for it: whether the router opened the call's port, with the address
/// or the guide in the tooltip.
fn router(ui: &mut egui::Ui, port: &RouterPort) {
    let (text, colour, tip) = match port {
        RouterPort::Off => return,
        RouterPort::Opening => ("Opening router ports…", MUTED, String::new()),
        RouterPort::Open(addr) => (
            "Router port open",
            MUTED,
            format!(
                "Guests on the internet can reach you at {addr}. The invite link includes it. \
                 Closed when the call ends."
            ),
        ),
        RouterPort::Failed(guide) => ("Router did not open a port", theme::WARN, guide.clone()),
        RouterPort::GuestsApart(addr) => (
            "Guests may not see each other",
            theme::WARN,
            format!(
                "Guests on the internet can reach you at {addr}, but your router did not open \
                 the second port they use to reach each other. To fix this, add a public \
                 veil-node under Settings > Connection > Rendezvous and relay."
            ),
        ),
    };
    ui.add_space(4.0);
    let label = ui.label(RichText::new(text).small().color(colour));
    if !tip.is_empty() {
        label.on_hover_text(tip);
    }
}

/// For a host whose rendezvous server is not answering. Veil keeps trying in the background.
fn server(ui: &mut egui::Ui, down: bool) {
    if !down {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("Server not answering")
            .small()
            .color(theme::WARN),
    )
    .on_hover_text(
        "The rendezvous server is not answering. Guests on your network can still join, \
             but guests on the internet may not reach you. Veil keeps trying.",
    );
}

/// For a host with a public node: whether it could dial the call's public address, with the
/// detail in the tooltip.
fn reach(ui: &mut egui::Ui, reach: &Reachable) {
    let (text, colour, tip) = match reach {
        Reachable::Unknown => return,
        Reachable::Checking => ("Checking from outside…", MUTED, ""),
        Reachable::Yes(tip) => ("Reachable from the internet", MUTED, tip.as_str()),
        Reachable::No(tip) => ("Not reachable from the internet", theme::WARN, tip.as_str()),
    };
    let label = ui.label(RichText::new(text).small().color(colour));
    if !tip.is_empty() {
        label.on_hover_text(tip);
    }
}

/// The host's connection lines (server, router, reach), each with detail in its tooltip.
pub(crate) fn host_status(view: &CallView, ui: &mut egui::Ui) {
    server(ui, view.call.server_down);
    // Behind a public rendezvous the pre-join screen kept quiet about the firewall. With the
    // rendezvous down, guests dial this computer directly, so it matters now.
    if view.call.server_down
        && let Some(firewall) = &view.firewall
        && firewall.behind_rendezvous()
    {
        let (state, profile) = (firewall.state(), firewall.profile());
        firewall_note::show(firewall, ui, &state, profile, Place::Panel);
    }
    router(ui, &view.call.router);
    apart(ui, view.call.members_apart, &view.call.router);
    reach(ui, &view.call.reach);
}

/// For a host: someone in the call never reached the host's own rendezvous, so the others
/// cannot link to them. Not shown again when the router line already says so.
fn apart(ui: &mut egui::Ui, apart: bool, port: &RouterPort) {
    if !apart || matches!(port, RouterPort::GuestsApart(_)) {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new("Guests may not see each other")
            .small()
            .color(theme::WARN),
    )
    .on_hover_text(
        "Someone reached you but not your rendezvous, the server guests use to reach each \
         other, so the others cannot see or hear them. veil.log names who. To fix this, add \
         a public veil-node under Settings > Connection > Rendezvous and relay.",
    );
}
