//! The call's side panels: People (with the lobby), Chat (drawn by `chat_panel.rs`), and
//! Security (drawn by `security_panel.rs`). One is open at a time, on the right.
//!
//! Invariants:
//! - Only the host sees the Lobby switch (`lobby_gate.rs`). The host and moderators see the
//!   lobby with Admit and Decline, and Remove; a right-click on a person opens their menu
//!   (`person_menu.rs`).
//! - A person in the lobby shows their safety number on hover, so the host can compare it
//!   before letting them in.
//! - "Verified" is only a label for a device you compared before. The host still admits.

use std::time::Instant;

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Sense, vec2};

use crate::icons::Icon;
use crate::model::{Participant, Reachable, RouterPort, clock};
use crate::screens::call::CallView;
use crate::screens::{call_menus, chat_panel, person_menu, security_panel};
use crate::theme::{self, MUTED, SURFACE};
use crate::volume::Playback;
use crate::widgets::{self, Tone, pill};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    People,
    Chat,
    Security,
}

pub fn show(
    view: &mut CallView,
    playback: &Playback,
    ui: &mut egui::Ui,
    panel: Panel,
    now: Instant,
) {
    egui::Panel::right("call_panel")
        .exact_size(340.0)
        .frame(
            egui::Frame::new()
                .fill(SURFACE)
                .inner_margin(egui::Margin::same(16)),
        )
        .show(ui, |ui| {
            let title = match panel {
                Panel::People => crate::i18n::tr("People"),
                Panel::Chat => crate::i18n::tr("Chat"),
                Panel::Security => crate::i18n::tr("Security"),
            };
            ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
                ui.label(
                    RichText::new(crate::i18n::display(title).as_ref()).font(theme::bold(17.0)),
                );
                ui.with_layout(crate::i18n::end_layout(Align::Center), |ui| {
                    if widgets::icon_button(ui, Icon::Close, crate::i18n::tr("Close panel"))
                        .clicked()
                    {
                        view.panel = None;
                    }
                });
            });
            ui.add_space(4.0);
            match panel {
                Panel::People => people(view, playback, ui, now),
                Panel::Chat => chat_panel::show(view, ui, now),
                Panel::Security => security_panel::show(view, ui),
            }
        });
}

/// On phones the selected panel replaces the stage instead of squeezing it sideways.
pub fn mobile_content(
    view: &mut CallView,
    playback: &Playback,
    ui: &mut egui::Ui,
    panel: Panel,
    now: Instant,
) {
    match panel {
        Panel::People => people(view, playback, ui, now),
        Panel::Chat => chat_panel::show(view, ui, now),
        Panel::Security => security_panel::show(view, ui),
    }
}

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
    let label = ui.label(
        RichText::new(crate::i18n::display(text).as_ref())
            .small()
            .color(colour),
    );
    if !tip.is_empty() {
        label.on_hover_text(crate::i18n::display(&tip).as_ref());
    }
}

/// For a host whose rendezvous server is not answering. Veil keeps trying in the background.
fn server(ui: &mut egui::Ui, down: bool) {
    if !down {
        return;
    }
    ui.add_space(4.0);
    ui.label(
        RichText::new(crate::i18n::display(crate::i18n::tr("Server not answering")).as_ref())
            .small()
            .color(theme::WARN),
    )
    .on_hover_text(
        crate::i18n::display(crate::i18n::tr(
            "The rendezvous server is not answering. Guests on your network can still join, but guests on the internet may not reach you. Veil keeps trying.",
        ))
        .as_ref(),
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
    let label = ui.label(
        RichText::new(crate::i18n::display(text).as_ref())
            .small()
            .color(colour),
    );
    if !tip.is_empty() {
        label.on_hover_text(crate::i18n::display(crate::i18n::tr(tip)).as_ref());
    }
}

/// The host's connection lines (server, router, reach), each with detail in its tooltip.
pub(crate) fn host_status(view: &CallView, ui: &mut egui::Ui) {
    server(ui, view.call.server_down);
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
        RichText::new(
            crate::i18n::display(crate::i18n::tr("Guests may not see each other")).as_ref(),
        )
        .small()
        .color(theme::WARN),
    )
    .on_hover_text(
        crate::i18n::display(crate::i18n::tr(
            "Someone reached you but not your rendezvous, the server guests use to reach each other, so the others cannot see or hear them. veil.log names who. To fix this, add a public veil-node under Settings > Connection > Rendezvous and relay.",
        ))
        .as_ref(),
    );
}

fn people(view: &mut CallView, playback: &Playback, ui: &mut egui::Ui, now: Instant) {
    section(ui, Icon::Link, crate::i18n::tr("Invite"));
    let copy = pill(
        ui,
        Some(Icon::Copy),
        crate::i18n::tr("Copy invite link"),
        Tone::Quiet,
        ui.available_width(),
    )
    .on_hover_text(
        crate::i18n::display(crate::i18n::tr("A new link is made after each use.")).as_ref(),
    );
    if copy.clicked() {
        view.copy_invite(ui.ctx());
    }
    if view.call.is_host && !view.call.demo {
        crate::screens::invite::lifetime(view, ui, call_menus::switch_row);
    }
    if view.call.is_host {
        host_status(view, ui);
    }
    if view.call.is_host && !view.call.demo {
        call_menus::divider(ui);
        section(ui, Icon::Lock, crate::i18n::tr("Admission"));
        crate::lobby_gate::row(view, ui);
        ui.add_enabled_ui(view.call.lobby_on, |ui| {
            call_menus::switch_row(ui, &mut view.lobby_alerts, crate::i18n::tr("Alerts"))
                .on_hover_text(
                    crate::i18n::display(crate::i18n::tr(
                        "When someone starts waiting, your system shows a notification with their name and plays its sound, and Veil's taskbar button flashes.",
                    ))
                    .as_ref(),
                )
                .on_disabled_hover_text(
                    crate::i18n::display(crate::i18n::tr("Alerts are for the lobby, which is off."))
                        .as_ref(),
                );
        });
    }
    crate::handover_ui::row(view, ui);
    call_menus::divider(ui);
    let mut admit = None;
    let mut decline = None;
    let mut remove = None;
    let mut pick = None;
    if view.call.can_moderate() && !view.call.lobby.is_empty() {
        let count = view.call.lobby.len().to_string();
        let hdr = crate::i18n::trf("Waiting in the lobby ({n})", &[("n", &count)]);
        section(ui, Icon::Hand, &hdr);
        for waiting in &view.call.lobby {
            ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
                person_avatar(ui, &waiting.name);
                ui.with_layout(Layout::top_down(crate::i18n::text_align()), |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let name = ui.label(crate::i18n::display(&waiting.name).as_ref());
                    if !waiting.safety.is_empty() {
                        let tip = crate::i18n::trf(
                            "Safety number: {safety}\nCompare it with them before letting them in.",
                            &[("safety", &waiting.safety)],
                        );
                        name.on_hover_text(crate::i18n::display(&tip).as_ref());
                    }
                    let waited = clock(now.saturating_duration_since(waiting.since));
                    ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
                        let wait_lbl = crate::i18n::trf("Waiting {time}", &[("time", &waited)]);
                        ui.label(
                            RichText::new(crate::i18n::display(&wait_lbl).as_ref())
                                .small()
                                .color(MUTED),
                        );
                        if view.call.handover.removed_earlier.contains(&waiting.id) {
                            crate::handover_ui::removed_tag(ui);
                        } else if waiting.verified {
                            verified_tag(ui).on_hover_text(
                                crate::i18n::display(crate::i18n::tr(
                                    "You verified this device in an earlier call. You still decide whether to let them in.",
                                ))
                                .as_ref(),
                            );
                        } else if !waiting.safety.is_empty() {
                            ui.label(
                                RichText::new(
                                    crate::i18n::display(crate::i18n::tr("New device")).as_ref(),
                                )
                                .small()
                                .color(theme::WARN),
                            )
                            .on_hover_text(
                                crate::i18n::display(crate::i18n::tr(
                                    "You have not verified this device. Compare the safety number before letting them in.",
                                ))
                                .as_ref(),
                            );
                        }
                    });
                });
            });
            ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
                ui.add_space(40.0);
                if pill(ui, None, crate::i18n::tr("Admit"), Tone::Primary, 96.0).clicked() {
                    admit = Some(waiting.id);
                }
                if pill(ui, None, crate::i18n::tr("Decline"), Tone::Quiet, 96.0).clicked() {
                    decline = Some(waiting.id);
                }
            });
        }
        ui.add_space(8.0);
    }
    let total = view.call.participants.len().to_string();
    let hdr = crate::i18n::trf("In this call ({n})", &[("n", &total)]);
    section(ui, Icon::People, &hdr);
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for person in &view.call.participants {
                let row = ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
                    person_avatar(ui, &person.name);
                    ui.with_layout(Layout::top_down(crate::i18n::text_align()), |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let line = if person.is_you {
                            crate::i18n::trf("{name} (You)", &[("name", &person.name)])
                        } else {
                            person.name.clone()
                        };
                        ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
                            ui.label(crate::i18n::display(&line).as_ref());
                            if person.verified {
                                verified_tag(ui).on_hover_text(
                                    crate::i18n::display(crate::i18n::tr(
                                        "You verified this device.",
                                    ))
                                    .as_ref(),
                                );
                            }
                        });
                        if person.is_host {
                            ui.label(
                                RichText::new(crate::i18n::display(crate::i18n::tr("Host")).as_ref())
                                    .small()
                                    .color(MUTED),
                            );
                        } else if view.call.is_moderator(person.id) {
                            ui.label(
                                RichText::new(
                                    crate::i18n::display(crate::i18n::tr("Moderator")).as_ref(),
                                )
                                .small()
                                .color(MUTED),
                            );
                        }
                    });
                    ui.with_layout(crate::i18n::end_layout(Align::Center), |ui| {
                        if view.call.can_moderate()
                            && !person.is_you
                            && !person.is_host
                            && widgets::icon_button(
                                ui,
                                Icon::Close,
                                &crate::i18n::trf("Remove {name}", &[("name", &person.name)]),
                            )
                            .clicked()
                        {
                            remove = Some(person.id);
                        }
                        status_icons(ui, person);
                    });
                });
                let row = row.response.interact(Sense::click());
                if let Some(chosen) = person_menu::attach(&row, &view.call, playback, person) {
                    pick = Some(chosen);
                }
            }
        });
    if let Some(chosen) = pick {
        person_menu::apply(view, chosen);
    }
    if let Some(id) = admit
        && crate::handover_ui::admit_clicked(view, id)
    {
        view.admit(id);
    }
    if let Some(id) = decline {
        view.call.decline(id);
    }
    if let Some(id) = remove {
        view.call.remove(id);
        view.notify(crate::i18n::tr(
            "Removed. A new key epoch started, so they cannot decrypt anything new.",
        ));
    }
}

fn status_icons(ui: &mut egui::Ui, person: &Participant) {
    let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
    if person.muted {
        Icon::MicOff.paint(ui.painter(), rect.center(), 14.0, theme::DANGER_HOVER);
    } else {
        let colour = if person.speaking {
            theme::SPEAKING
        } else {
            MUTED
        };
        Icon::Mic.paint(ui.painter(), rect.center(), 14.0, colour);
    }
    if person.hand_raised {
        let (rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
        Icon::Hand.paint(ui.painter(), rect.center(), 14.0, theme::WARN);
    }
}

/// A small green "Verified" label with a shield.
fn verified_tag(ui: &mut egui::Ui) -> egui::Response {
    ui.with_layout(crate::i18n::row_layout(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let (rect, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
        Icon::Shield.paint(ui.painter(), rect.center(), 11.0, theme::SPEAKING);
        ui.label(
            RichText::new(crate::i18n::display(crate::i18n::tr("Verified")).as_ref())
                .small()
                .color(theme::SPEAKING),
        );
    })
    .response
}

/// A small muted heading with an icon, flush with the panel's leading edge like everything
/// under it.
fn section(ui: &mut egui::Ui, icon: Icon, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let painter = ui.painter();
    let shown = crate::i18n::display(text);
    if crate::i18n::is_rtl() {
        icon.paint(
            painter,
            egui::pos2(rect.right() - 7.0, rect.center().y),
            14.0,
            MUTED,
        );
        painter.text(
            egui::pos2(rect.right() - 21.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            shown.as_ref(),
            theme::bold(12.0),
            MUTED,
        );
    } else {
        icon.paint(
            painter,
            egui::pos2(rect.left() + 7.0, rect.center().y),
            14.0,
            MUTED,
        );
        painter.text(
            egui::pos2(rect.left() + 21.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            shown.as_ref(),
            theme::bold(12.0),
            MUTED,
        );
    }
}

fn person_avatar(ui: &mut egui::Ui, name: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
    widgets::avatar(ui.painter(), rect.center(), 16.0, name);
}
