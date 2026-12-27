//! The People panel: who is waiting, the lobby's switch, everyone in the call, and the invite
//! at the foot. Desktop and phone share it.
//!
//! Invariants:
//! - Only the host sees the Lobby switch (`lobby_gate.rs`). The host and moderators see who is
//!   waiting, with Admit and Decline, and Remove. A right-click or a long press anywhere on a
//!   person's row opens their menu (`person_menu.rs`): the row paints its words, because a
//!   label would take the click for selecting text.
//! - Whoever has waited longest is first, and only their Admit is the accent button (PRI-02).
//! - Names wrap and are never cut. The key prefix after a lobby name is how the host tells two
//!   people with one name apart.
//! - A person in the lobby shows their safety number on hover, so the host can compare it
//!   before letting them in.
//! - "Verified" is only a label for a device you compared before. The host still admits.

use std::time::Instant;

use eframe::egui::{
    Align, CornerRadius, Frame, Id, Margin, Rect, Response, Role, Sense, Ui, UiBuilder, WidgetInfo,
    pos2, vec2,
};

use super::{phone_invite, with_foot};
use crate::handover_ui::{ADMIT_AGAIN, Removed};
use crate::i18n::{hover_text, tr, trf};
use crate::icons::Icon;
use crate::model::{Participant, Waiting, clock};
use crate::parts::button::{Button, Size, pair};
use crate::parts::icon_button::IconButton;
use crate::parts::layout::{Form, Lane, across, column, form, rtl};
use crate::parts::person::{avatar, paint_avatar};
use crate::parts::row::{Row, inset_group};
use crate::parts::text::{self, Place};
use crate::screens::call::CallView;
use crate::screens::{host_status, invite, person_menu};
use crate::theme::{self, MUTED, R_MD, R_SM, S1, S2, S3, S4, TEXT, TILE, Type};
use crate::volume::Playback;

/// What was pressed in the lists, acted on once they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Admit(u32),
    Decline(u32),
    Remove(u32),
    Menu(person_menu::Pick),
}

pub fn show(view: &mut CallView, playback: &Playback, ui: &mut Ui, now: Instant) {
    with_foot(
        ui,
        "people",
        false,
        view,
        |ui, view| {
            let hosting = view.call.is_host && !view.call.demo;
            let mut asked = lobby(view, ui, now);
            if hosting {
                settings(view, ui);
            }
            if form(ui.ctx()) == Form::Desktop {
                crate::handover_ui::row(view, ui);
            }
            if view.call.is_host {
                host_status::host_status(view, ui);
            }
            ui.add_space(S1);
            asked = everyone(view, playback, ui).or(asked);
            if hosting && form(ui.ctx()) == Form::Desktop {
                ui.add_space(S2);
                text::section(ui, "Invite");
                invite::lifetime(view, ui, |ui, on, label| Row::named(label).switch(ui, on));
            }
            if let Some(asked) = asked {
                act(view, ui, asked);
            }
        },
        |ui, view| match form(ui.ctx()) {
            Form::Phone if view.call.is_host && !view.call.demo => {
                phone_invite::invite(view, ui);
            }
            _ => copy_link(view, ui),
        },
    );
}

fn copy_link(view: &mut CallView, ui: &mut Ui) {
    let copy = Button::secondary("Copy invite link")
        .icon(Icon::Copy)
        .size(Size::Panel)
        .wide()
        .hint("A new link is made after each use.");
    if copy.show(ui).clicked() {
        view.copy_invite(ui.ctx());
    }
}

/// The host's switches.
fn settings(view: &mut CallView, ui: &mut Ui) {
    inset_group(ui, |ui| {
        crate::lobby_gate::rows(view, ui);
        if form(ui.ctx()) == Form::Phone {
            phone_invite::keep_links(view, ui);
        }
    });
}

fn act(view: &mut CallView, ui: &Ui, asked: Asked) {
    let phone = form(ui.ctx()) == Form::Phone;
    match asked {
        Asked::Admit(id) => {
            if crate::handover_ui::admit_clicked(view, id) {
                view.admit(id);
                if phone {
                    view.notify(tr("Admitted"));
                }
            }
        }
        Asked::Decline(id) => view.call.decline(id),
        Asked::Remove(id) => {
            view.call.remove(id);
            view.notify(tr(if phone {
                "Removed"
            } else {
                "Removed. A new key epoch started, so they cannot decrypt anything new."
            }));
        }
        Asked::Menu(pick) => person_menu::apply(view, pick),
    }
}

/// Everyone waiting, longest wait first.
fn lobby(view: &CallView, ui: &mut Ui, now: Instant) -> Option<Asked> {
    if !view.call.can_moderate() {
        return None;
    }
    let mut waiting: Vec<&Waiting> = view.call.lobby.iter().collect();
    waiting.sort_by_key(|person| person.since);
    let mut asked = None;
    for (index, person) in waiting.into_iter().enumerate() {
        let removed = Removed::of(view, person.id);
        asked = card(ui, person, now, index == 0, removed).or(asked);
    }
    asked
}

/// One person waiting. `first` has the accent button; `removed` is whether they were removed or
/// declined earlier in this call.
fn card(
    ui: &mut Ui,
    waiting: &Waiting,
    now: Instant,
    first: bool,
    removed: Removed,
) -> Option<Asked> {
    Frame::new()
        .fill(TILE)
        .corner_radius(CornerRadius::same(R_MD))
        .inner_margin(Margin::same(S4 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(S3, S3);
            crate::i18n::row(ui, Align::Min, |ui| {
                avatar(ui, 40.0, &waiting.name, waiting.name.as_bytes());
                ui.with_layout(column(rtl()), |ui| {
                    ui.spacing_mut().item_spacing = vec2(S3, S1);
                    let name = text::name(ui, &waiting.name, Type::Button);
                    if !waiting.safety.is_empty() {
                        let tip = trf(
                            "Safety number: {safety}\nCompare it with them before letting them in.",
                            &[("safety", &waiting.safety)],
                        );
                        hover_text(name, &tip);
                    }
                    crate::i18n::wrapped_row(ui, Align::Center, |ui| {
                        let waited = clock(now.saturating_duration_since(waiting.since));
                        let words = trf("Waiting · {time}", &[("time", &waited)]);
                        text::coloured(ui, &words, Type::Small, theme::WARN);
                        device(ui, waiting, removed != Removed::No);
                    });
                });
            });
            // The phone hides the notice that says so while a panel is open.
            if removed == Removed::Asking && form(ui.ctx()) == Form::Phone {
                text::coloured(ui, ADMIT_AGAIN, Type::Small, theme::WARN);
            }
            let admit = if first {
                Button::primary("Admit")
            } else {
                Button::secondary("Admit")
            };
            let decline = Button::secondary("Decline").size(Size::Compact);
            let (decline, admit) = pair(ui, decline, admit.size(Size::Compact));
            if admit.clicked() {
                Some(Asked::Admit(waiting.id))
            } else if decline.clicked() {
                Some(Asked::Decline(waiting.id))
            } else {
                None
            }
        })
        .inner
}

/// What is known about the device of someone waiting.
fn device(ui: &mut Ui, waiting: &Waiting, removed: bool) {
    if removed {
        crate::handover_ui::removed_tag(ui);
    } else if waiting.verified {
        let words = text::line(ui, tr("Verified"), Type::Small, ui.available_width());
        let size = vec2(14.0 + S1 + words.size().x, words.size().y);
        let (rect, tag) = ui.allocate_exact_size(size, Sense::hover());
        tag.widget_info(|| WidgetInfo::labeled(Role::Label, true, tr("Verified")));
        shielded(ui, &mut Lane::new(rect, 0.0), words);
        hover_text(
            tag,
            tr(
                "You verified this device in an earlier call. You still decide whether to let them in.",
            ),
        );
    } else if !waiting.safety.is_empty() {
        hover_text(
            text::coloured(ui, "New device", Type::Small, theme::WARN),
            tr(
                "You have not verified this device. Compare the safety number before letting them in.",
            ),
        );
    }
}

/// A green shield and the word after it, from the start of `lane`.
fn shielded(ui: &Ui, lane: &mut Lane, words: text::Laid) {
    let shield = lane.start(14.0).center();
    Icon::Shield.paint(ui.painter(), shield, 13.0, theme::SPEAKING);
    lane.start(S1);
    let at = lane.start(words.size().x);
    text::paint(ui, at, words, Place::Start, theme::SPEAKING);
}

/// Everyone in the call.
fn everyone(view: &CallView, playback: &Playback, ui: &mut Ui) -> Option<Asked> {
    let total = view.call.participants.len().to_string();
    text::section(ui, &trf("In this call · {n}", &[("n", &total)]));
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut asked = None;
    for person in &view.call.participants {
        let removable = view.call.can_moderate() && !person.is_you && !person.is_host;
        let role = if person.is_host {
            "Host"
        } else if view.call.is_moderator(person.id) {
            "Moderator"
        } else {
            ""
        };
        let (row, remove) = person_row(ui, person, role, removable);
        if remove {
            asked = Some(Asked::Remove(person.id));
        }
        if let Some(pick) = person_menu::attach(&row, &view.call, playback, person) {
            asked = Some(Asked::Menu(pick));
        }
    }
    asked
}

const MARK: f32 = 16.0;

/// One person: their picture and name, their role and "Verified" under it, and the hand and
/// microphone at the end. Returns the row, and whether Remove was pressed.
fn person_row(ui: &mut Ui, person: &Participant, role: &str, removable: bool) -> (Response, bool) {
    let form = form(ui.ctx());
    let picture = form.pick(36.0, 40.0);
    let name = if person.is_you {
        trf("{name} (You)", &[("name", &person.name)])
    } else {
        person.name.clone()
    };
    let role = tr(role);
    let hand = if person.hand_raised { MARK + S2 } else { 0.0 };
    let remove = if removable { form.target() + S1 } else { 0.0 };
    let width = ui.available_width();
    let room = width - 2.0 * S2 - picture - S3 - S2 - MARK - hand - remove;
    let words = text::wrapped(ui, &name, Type::Body, room);
    let verified = text::line(ui, tr("Verified"), Type::Small, room);
    let under = if role.is_empty() && !person.verified {
        0.0
    } else {
        verified.size().y
    };
    let content = words.size().y + under;
    let height = 52.0_f32.max(content + 2.0 * S2);
    // Not a stop for the Tab key: its own actions are the menu and the Remove button.
    let (rect, row) = ui.allocate_exact_size(vec2(width, height), Sense::CLICK);
    row.widget_info(|| WidgetInfo::labeled(Role::ListItem, true, &name));
    let states: Vec<&str> = [
        (!role.is_empty(), role),
        (person.verified, tr("Verified")),
        (person.hand_raised, tr("hand raised")),
        (person.muted, tr("muted")),
    ]
    .into_iter()
    .filter_map(|(on, words)| on.then_some(words))
    .collect();
    if !states.is_empty() {
        ui.ctx()
            .accesskit_node_builder(row.id, |node| node.set_description(states.join(", ")));
    }

    let over = ui.rect_contains_pointer(rect);
    if over {
        ui.painter().rect_filled(rect, R_SM, TILE);
    }
    let mut lane = Lane::new(rect, S2);
    let at = lane.start(picture).center();
    paint_avatar(ui, at, picture, &person.name, &person.id.to_le_bytes());
    lane.start(S3);
    let mic = lane.end(MARK).center();
    let (icon, ink) = if person.muted {
        (Icon::MicOff, theme::DANGER_TEXT)
    } else if person.speaking {
        (Icon::Mic, theme::SPEAKING)
    } else {
        (Icon::Mic, MUTED)
    };
    icon.paint(ui.painter(), mic, MARK, ink);
    if person.hand_raised {
        lane.end(S2);
        Icon::Hand.paint(ui.painter(), lane.end(MARK).center(), MARK, theme::WARN);
    }
    let mut removed = false;
    if removable {
        lane.end(S1);
        let at = lane.end(form.target());
        removed = remove_button(ui, at, row.id, &person.name, over || form == Form::Phone);
    }
    lane.end(S2);

    let mut top = Rect::from_center_size(lane.rest().center(), vec2(lane.rest().width(), content));
    let mut bottom = top;
    top.max.y = top.min.y + words.size().y;
    bottom.min.y = top.max.y;
    text::paint(ui, top, words, Place::Start, TEXT);
    let mut under = Lane::new(bottom, 0.0);
    if person.verified {
        shielded(ui, &mut under, verified);
        under.start(S2);
    }
    if !role.is_empty() {
        let role = text::line(ui, role, Type::Small, under.rest().width());
        text::paint(ui, under.rest(), role, Place::Start, MUTED);
    }
    if person.verified {
        let row = hover_text(row, tr("You verified this device."));
        return (row, removed);
    }
    (row, removed)
}

/// The cross that removes someone. It shows while the pointer is on their row or it has the
/// keyboard, and always on the phone.
fn remove_button(ui: &mut Ui, at: Rect, row: Id, name: &str, shown: bool) -> bool {
    let key = row.with("remove-focus");
    let focused = ui.data(|d| d.get_temp(key)).unwrap_or(false);
    let side = at.width();
    let place = Rect::from_center_size(pos2(at.center().x, at.center().y), vec2(side, side));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(place).layout(across(rtl())));
    if !shown && !focused {
        inside.set_opacity(0.0);
    }
    let label = trf("Remove {name}", &[("name", name)]);
    let button = IconButton::new(Icon::Close, &label).show(&mut inside);
    if button.has_focus() != focused {
        ui.data_mut(|d| d.insert_temp(key, button.has_focus()));
        ui.ctx().request_repaint();
    }
    button.clicked()
}
