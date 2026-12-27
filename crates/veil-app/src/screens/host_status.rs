//! What a host should know about how guests reach the call: the rendezvous server, the router's
//! port, and whether the call answers from outside. Shown in the People panel and the phone's
//! invite, one short line each with the detail in its tooltip.

use eframe::egui::{self};

use crate::model::{Reachable, RouterPort};
use crate::screens::call::CallView;
use crate::theme::{self, MUTED};

/// For a host who asked for it: whether the router opened the call's port, with the address
/// or the guide in the tooltip.
fn router(ui: &mut egui::Ui, port: &RouterPort) {
    let (text, colour, tip) = match port {
        RouterPort::Off => return,
        RouterPort::Opening => (
            crate::i18n::tr("Opening router ports…"),
            MUTED,
            String::new(),
        ),
        RouterPort::Open(addr) => (
            crate::i18n::tr("Router port open"),
            MUTED,
            crate::i18n::trf(
                "Guests on the internet can reach you at {addr}. The invite link includes it. Closed when the call ends.",
                &[("addr", addr)],
            ),
        ),
        RouterPort::Failed(guide) => (
            crate::i18n::tr("Router did not open a port"),
            theme::WARN,
            crate::i18n::tr(guide).to_owned(),
        ),
        RouterPort::GuestsApart(addr) => (
            crate::i18n::tr("Guests may not see each other"),
            theme::WARN,
            crate::i18n::trf(
                "Guests on the internet can reach you at {addr}, but your router did not open the second port they use to reach each other. To fix this, add a public veil-node under Settings > Connection > Rendezvous and relay.",
                &[("addr", addr)],
            ),
        ),
    };
    ui.add_space(4.0);
    let label = crate::i18n::ui_label(ui, text, |rt| rt.small().color(colour));
    if !tip.is_empty() {
        crate::i18n::hover_text(label, &tip);
    }
}

/// For a host whose rendezvous server is not answering. Veil keeps trying in the background.
fn server(ui: &mut egui::Ui, down: bool) {
    if !down {
        return;
    }
    ui.add_space(4.0);
    let label = crate::i18n::ui_label(ui, crate::i18n::tr("Server not answering"), |rt| {
        rt.small().color(theme::WARN)
    });
    crate::i18n::hover_text(
        label,
        crate::i18n::tr(
            "The rendezvous server is not answering. Guests on your network can still join, but guests on the internet may not reach you. Veil keeps trying.",
        ),
    );
}

/// For a host with a public node: whether it could dial the call's public address, with the
/// detail in the tooltip.
fn reach(ui: &mut egui::Ui, reach: &Reachable) {
    let (text, colour, tip) = match reach {
        Reachable::Unknown => return,
        Reachable::Checking => (crate::i18n::tr("Checking from outside…"), MUTED, ""),
        Reachable::Yes(tip) => (
            crate::i18n::tr("Reachable from the internet"),
            MUTED,
            tip.as_str(),
        ),
        Reachable::No(tip) => (
            crate::i18n::tr("Not reachable from the internet"),
            theme::WARN,
            tip.as_str(),
        ),
    };
    let label = crate::i18n::ui_label(ui, text, |rt| rt.small().color(colour));
    if !tip.is_empty() {
        crate::i18n::hover_text(label, crate::i18n::tr(tip));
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
        crate::screens::firewall_note::show(firewall, ui);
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
    let label = crate::i18n::ui_label(ui, crate::i18n::tr("Guests may not see each other"), |rt| {
        rt.small().color(theme::WARN)
    });
    crate::i18n::hover_text(
        label,
        crate::i18n::tr(
            "Someone reached you but not your rendezvous, the server guests use to reach each other, so the others cannot see or hear them. veil.log names who. To fix this, add a public veil-node under Settings > Connection > Rendezvous and relay.",
        ),
    );
}
