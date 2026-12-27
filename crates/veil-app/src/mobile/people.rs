//! The phone's People page, as an Apple-style grouped list: an invite group (host), the
//! lobby with Admit and Decline (host), and everyone in the call. Short labels; detail such
//! as safety numbers and connection state lives in tooltips.
//!
//! Invariants (the same as the desktop panel in `screens/panels.rs`):
//! - Only the host sees the Lobby switch. The host and moderators see Admit, Decline and
//!   Remove. A long press on a person opens their menu (`screens/person_menu.rs`). Turning the lobby off
//!   asks first in a sheet (`lobby_gate.rs`); turning it on does not.
//! - A person in the lobby shows their safety number on hover, so the host can compare it.
//! - "Verified" is only a label for a device compared before. The host still admits.
use super::widgets as w;
use crate::icons::Icon;
use crate::model::{Action, Participant, clock};
use crate::screens::{call::CallView, invite, person_menu};
use crate::theme;
use crate::volume::Playback;
use crate::widgets::{Tone, avatar};
use eframe::egui::{self, Align, Layout, Sense, vec2};
use std::time::Instant;

/// Avatar size in a row, and the row height.
const AVATAR: f32 = 40.0;
const ROW: f32 = 60.0;

pub(super) fn show(view: &mut CallView, playback: &Playback, ui: &mut egui::Ui, now: Instant) {
    if view.call.is_host && !view.call.demo {
        header(ui, crate::i18n::tr("Invite"));
        group(ui, |ui| {
            let life = invite::lifetime_text(&view.call, invite::now_unix());
            if crate::i18n::hover_text(
                w::menu_item(ui, Some(Icon::People), crate::i18n::tr("Add people"), false),
                &life,
            )
            .clicked()
            {
                view.mobile_invite = true;
            }
            let mut until_end = view.call.invite_until_end;
            if super::setting(
                ui,
                &mut until_end,
                crate::i18n::tr("Keep links working"),
                crate::i18n::tr(if view.call.lobby_on {
                    "Until the call ends. Each link still lets one person in, and you still admit them."
                } else {
                    "Until the call ends. Each link still lets one person in."
                }),
            )
            .changed()
            {
                view.call.invite_until_end = until_end;
                view.call.outbox.push(Action::InviteUntilEnd(until_end));
            }
            let mut lobby = view.call.lobby_on;
            if crate::i18n::hover_text(
                super::setting(
                    ui,
                    &mut lobby,
                    crate::i18n::tr("Lobby"),
                    crate::i18n::tr("Guests wait until you admit them."),
                ),
                crate::i18n::tr(
                    "Off: anyone with a valid invite link joins straight away. Each link still \
                     works once, and you can still remove people.",
                ),
            )
            .changed()
            {
                crate::lobby_gate::moved(view, lobby);
            }
        });
        lobby_warning(view, ui.ctx());
        crate::screens::host_status::host_status(view, ui);
    } else if crate::i18n::hover_text(
        w::link(ui, Some(Icon::Copy), crate::i18n::tr("Copy invite link")),
        crate::i18n::tr("A new link is made after each use."),
    )
    .clicked()
    {
        view.copy_invite(ui.ctx());
    }
    let mut admit = None;
    let mut decline = None;
    let mut remove = None;
    let mut pick = None;
    if view.call.can_moderate() && !view.call.lobby.is_empty() {
        let waiting_hdr = crate::i18n::trf(
            "Waiting ({count})",
            &[("count", &view.call.lobby.len().to_string())],
        );
        header(ui, &waiting_hdr);
        group(ui, |ui| {
            for waiting in &view.call.lobby {
                let detail = if waiting.verified {
                    crate::i18n::tr("Verified")
                } else if waiting.safety.is_empty() {
                    ""
                } else {
                    crate::i18n::tr("New device")
                };
                let waited = clock(now.saturating_duration_since(waiting.since));
                let sub = if detail.is_empty() {
                    waited
                } else {
                    format!("{waited} · {detail}")
                };
                let tip = if waiting.safety.is_empty() {
                    String::new()
                } else {
                    crate::i18n::trf(
                        "Safety number: {safety}\nCompare it with them before letting them in.",
                        &[("safety", &waiting.safety)],
                    )
                };
                crate::i18n::hover_text(
                    row(ui, &waiting.name, &sub, |ui| {
                        if w::action(ui, None, crate::i18n::tr("Admit"), Tone::Primary, 80.0)
                            .clicked()
                        {
                            admit = Some(waiting.id);
                        }
                        if w::action(ui, None, crate::i18n::tr("Decline"), Tone::Quiet, 88.0)
                            .clicked()
                        {
                            decline = Some(waiting.id);
                        }
                    }),
                    &tip,
                );
            }
        });
    }
    let in_call_hdr = crate::i18n::trf(
        "In this call ({count})",
        &[("count", &view.call.participants.len().to_string())],
    );
    header(ui, &in_call_hdr);
    group(ui, |ui| {
        for person in &view.call.participants {
            let moderator = view.call.is_moderator(person.id);
            let sub = subtitle(person.is_you, person.is_host, moderator, person.verified);
            let remove_label = crate::i18n::trf("Remove {name}", &[("name", &person.name)]);
            let shown = row(ui, &person.name, &sub, |ui| {
                if view.call.can_moderate()
                    && !person.is_you
                    && !person.is_host
                    && w::icon(ui, Icon::Close, &remove_label, false).clicked()
                {
                    remove = Some(person.id);
                }
                mic(ui, person);
            });
            if let Some(chosen) = person_menu::attach(&shown, &view.call, playback, person) {
                pick = Some(chosen);
            }
        }
    });
    if let Some(id) = admit {
        view.call.admit(id);
        view.notify(crate::i18n::tr("Admitted"));
    }
    if let Some(id) = decline {
        view.call.decline(id);
    }
    if let Some(id) = remove {
        view.call.remove(id);
        view.notify(crate::i18n::tr("Removed"));
    }
    if let Some(chosen) = pick {
        person_menu::apply(view, chosen);
    }
}

/// The phone's warning before the lobby goes off: Cancel, then Turn off on the right.
fn lobby_warning(view: &mut CallView, ctx: &egui::Context) {
    if !crate::lobby_gate::warning_open(view) {
        return;
    }
    let mut answer = None;
    let open = super::sheet::show(
        ctx,
        "lobby-off-sheet",
        crate::i18n::tr("Turn off the lobby?"),
        |ui| {
            crate::i18n::hover_text(
                w::label(
                    ui,
                    crate::i18n::tr(crate::lobby_gate::WARNING),
                    15.0,
                    false,
                    theme::TEXT,
                ),
                crate::i18n::tr(crate::lobby_gate::WARNING_DETAIL),
            );
            ui.add_space(16.0);
            let half = ((ui.available_width() - 8.0) / 2.0).max(1.0);
            crate::i18n::row(ui, Align::Center, |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if crate::i18n::hover_text(
                    w::action(ui, None, crate::i18n::tr("Cancel"), Tone::Quiet, half),
                    crate::i18n::tr("Keeps the lobby on."),
                )
                .clicked()
                {
                    answer = Some(false);
                }
                if crate::i18n::hover_text(
                    w::action(ui, None, crate::i18n::tr("Turn off"), Tone::Primary, half),
                    crate::i18n::tr("Lets guests with a valid link join straight away."),
                )
                .clicked()
                {
                    answer = Some(true);
                }
            });
        },
    );
    match answer {
        Some(turn_off) => crate::lobby_gate::answer(view, turn_off),
        None if !open => crate::lobby_gate::answer(view, false),
        None => {}
    }
}

/// "You", "Host" or "Moderator", and "Verified", joined by dots. Empty for a plain guest.
fn subtitle(is_you: bool, is_host: bool, moderator: bool, verified: bool) -> String {
    let mut parts = Vec::new();
    if is_you {
        parts.push(crate::i18n::tr("You"));
    }
    if is_host {
        parts.push(crate::i18n::tr("Host"));
    } else if moderator {
        parts.push(crate::i18n::tr("Moderator"));
    }
    if verified {
        parts.push(crate::i18n::tr("Verified"));
    }
    parts.join(" · ")
}

fn header(ui: &mut egui::Ui, text: &str) {
    ui.add_space(16.0);
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 22.0),
        crate::i18n::row_layout(Align::Center),
        |ui| {
            ui.add_space(16.0);
            w::label(ui, text, 13.0, false, theme::MUTED);
        },
    );
    ui.add_space(8.0);
}

/// A rounded group of rows on the raised surface.
fn group(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(theme::SURFACE)
        .corner_radius(16)
        .inner_margin(egui::Margin::symmetric(16, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui);
        });
}

/// One person: avatar, name, a muted subtitle, and trailing controls on the end edge.
fn row(
    ui: &mut egui::Ui,
    name: &str,
    sub: &str,
    trailing: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    let rtl = crate::i18n::is_rtl();
    // Clickable so a long press (egui's secondary click on touch) opens the person menu.
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let avatar_x = if rtl {
        rect.right() - AVATAR * 0.5
    } else {
        rect.left() + AVATAR * 0.5
    };
    avatar(
        ui.painter(),
        egui::pos2(avatar_x, rect.center().y),
        AVATAR * 0.5,
        name,
    );
    let text = if rtl {
        egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.right() - AVATAR - 12.0, rect.bottom()),
        )
    } else {
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + AVATAR + 12.0, rect.top()),
            rect.max,
        )
    };
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(text)
            .layout(crate::i18n::end_layout(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 8.0;
    trailing(&mut child);
    let inner = if rtl {
        egui::Rect::from_min_max(
            egui::pos2(child.min_rect().right() + 8.0, text.top()),
            text.max,
        )
    } else {
        egui::Rect::from_min_max(
            text.min,
            egui::pos2(child.min_rect().left() - 8.0, text.bottom()),
        )
    };
    let mut names = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::top_down(crate::i18n::text_align())),
    );
    names.spacing_mut().item_spacing.y = 0.0;
    names.add_space(((ROW - if sub.is_empty() { 20.0 } else { 38.0 }) * 0.5).max(0.0));
    w::label(&mut names, name, 16.0, false, theme::TEXT);
    if !sub.is_empty() {
        w::label(&mut names, sub, 13.0, false, theme::MUTED);
    }
    response
}

/// The microphone state: red slashed when muted, green while speaking, a raised hand beside.
fn mic(ui: &mut egui::Ui, person: &Participant) {
    let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
    if person.muted {
        Icon::MicOff.paint(ui.painter(), rect.center(), 18.0, theme::DANGER_TEXT);
    } else {
        let ink = if person.speaking {
            theme::SPEAKING
        } else {
            theme::MUTED
        };
        Icon::Mic.paint(ui.painter(), rect.center(), 18.0, ink);
    }
    if person.hand_raised {
        let (rect, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        Icon::Hand.paint(ui.painter(), rect.center(), 18.0, theme::WARN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitle_joins_roles() {
        let _guard = crate::i18n::lock_lang_for_test();
        crate::i18n::set_current(crate::i18n::Lang::En);
        assert_eq!(subtitle(false, false, false, false), "");
        assert_eq!(subtitle(true, true, false, false), "You · Host");
        assert_eq!(subtitle(false, false, false, true), "Verified");
        assert_eq!(subtitle(false, false, true, true), "Moderator · Verified");
    }
}
