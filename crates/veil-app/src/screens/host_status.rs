//! What a host should know about how guests reach the call: the rendezvous server, the router's
//! port, and whether the call answers from outside. Shown in the People panel and the phone's
//! People page, one short line each with the detail in its tooltip.

use eframe::egui::Ui;

use crate::i18n::{hover_text, tr, trf};
use crate::model::{Reachable, RouterPort};
use crate::parts::text;
use crate::screens::call::CallView;
use crate::theme::{MUTED, S1, Type, WARN};

/// One quiet line, amber when it needs a look, with `tip` (already translated, may be empty).
fn line(ui: &mut Ui, words: &str, warn: bool, tip: &str) {
    ui.add_space(S1);
    let colour = if warn { WARN } else { MUTED };
    let label = text::coloured(ui, words, Type::Small, colour);
    if !tip.is_empty() {
        hover_text(label, tip);
    }
}

/// For a host who asked for it: whether the router opened the call's port, with the address
/// or the guide in the tooltip.
fn router(ui: &mut Ui, port: &RouterPort) {
    match port {
        RouterPort::Off => {}
        RouterPort::Opening => line(ui, tr("Opening router ports…"), false, ""),
        RouterPort::Open(addr) => {
            let tip = trf(
                "Guests on the internet can reach you at {addr}. The invite link includes it. Closed when the call ends.",
                &[("addr", addr)],
            );
            line(ui, tr("Router port open"), false, &tip);
        }
        RouterPort::Failed(guide) => {
            line(ui, tr("Router did not open a port"), true, tr(guide));
        }
        RouterPort::GuestsApart(addr) => {
            let tip = trf(
                "Guests on the internet can reach you at {addr}, but your router did not open the second port they use to reach each other. To fix this, add a public veil-node under Settings > Connection > Rendezvous and relay.",
                &[("addr", addr)],
            );
            line(ui, tr("Guests may not see each other"), true, &tip);
        }
    }
}

/// For a host whose rendezvous server is not answering. Veil keeps trying in the background.
fn server(ui: &mut Ui, down: bool) {
    if down {
        let tip = tr(
            "The rendezvous server is not answering. Guests on your network can still join, but guests on the internet may not reach you. Veil keeps trying.",
        );
        line(ui, tr("Server not answering"), true, tip);
    }
}

/// For a host with a public node: whether it could dial the call's public address, with the
/// detail in the tooltip.
fn reach(ui: &mut Ui, reach: &Reachable) {
    match reach {
        Reachable::Unknown => {}
        Reachable::Checking => line(ui, tr("Checking from outside…"), false, ""),
        Reachable::Yes(tip) => line(ui, tr("Reachable from the internet"), false, tr(tip)),
        Reachable::No(tip) => line(ui, tr("Not reachable from the internet"), true, tr(tip)),
    }
}

/// The host's connection lines (server, router, reach), each with detail in its tooltip.
pub(crate) fn host_status(view: &CallView, ui: &mut Ui) {
    server(ui, view.call.server_down);
    // Behind a public rendezvous the pre-join screen kept quiet about the firewall. With the
    // rendezvous down, guests dial this computer directly, so it matters now.
    if view.call.server_down
        && let Some(firewall) = &view.firewall
        && firewall.behind_rendezvous()
    {
        crate::screens::firewall_note::show(firewall, ui);
    }
    router(ui, &view.call.router);
    apart(ui, view.call.members_apart, &view.call.router);
    reach(ui, &view.call.reach);
}

/// For a host: someone in the call never reached the host's own rendezvous, so the others
/// cannot link to them. Not shown again when the router line already says so.
fn apart(ui: &mut Ui, apart: bool, port: &RouterPort) {
    if !apart || matches!(port, RouterPort::GuestsApart(_)) {
        return;
    }
    let tip = tr(
        "Someone reached you but not your rendezvous, the server guests use to reach each other, so the others cannot see or hear them. veil.log names who. To fix this, add a public veil-node under Settings > Connection > Rendezvous and relay.",
    );
    line(ui, tr("Guests may not see each other"), true, tip);
}
