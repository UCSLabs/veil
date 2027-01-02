//! The host's invite link on screen: the card on an empty stage, how long the link works, and
//! the choice to keep links working until the call ends.
//!
//! Invariants:
//! - The time left is counted from the link's own expiry, so it matches what a guest's Veil
//!   checks when they paste it.
//! - Choosing "until the call ends" (or back) asks the engine for a fresh link; a link already
//!   sent keeps the lifetime it was made with.
//! - "Full link" shows only when the link on screen is a short one, and "QR code" only in a
//!   real call.
//! - The card is measured each frame and centred on the stage, never above its top.
//! - Only the start of the link is ever on screen, tooltips included: a screen may be shared.
//! - Under the link, the host is warned when guests outside may not reach the call
//!   ([`way_in`]), never before the router has answered.

use eframe::egui::{self, Frame, Margin, Rect, Role, ScrollArea, Sense, Stroke, Ui, UiBuilder};
use eframe::egui::{WidgetInfo, pos2, vec2};

use crate::icons::Icon;
use crate::model::{Action, Call, WayIn};
use crate::parts::button::{Button, Size, centred_link, link, pair};
use crate::parts::layout::{Form, Lane, across, column, form, rtl};
use crate::parts::row::{Row, inset_group};
use crate::parts::text::{self, Place};
use crate::screens::call::CallView;
use crate::screens::joining::led_line;
use crate::theme::{
    LINE, MUTED, R_MD, R_SM, RAISED, S1, S2, S3, S4, S8, SURFACE, TEXT, Type, WARN,
};

/// Told to the host when someone used their link: the next copy is a fresh one.
pub const USED: &str = "Your link was used. The next copy is a new one.";

/// The rule, said where the link is: one line on the desktop, two on the phone.
pub(crate) fn one_each(ui: &mut Ui) {
    let rule = "Each link lets one person in.";
    let so = "A new one is made after each use.";
    match form(ui.ctx()) {
        Form::Desktop => {
            let both = format!("{rule} {so}");
            text::centred(ui, &both, Type::Secondary, MUTED);
        }
        Form::Phone => {
            ui.spacing_mut().item_spacing.y = S1;
            text::centred(ui, rule, Type::Secondary, MUTED);
            text::centred(ui, so, Type::Secondary, MUTED);
            ui.spacing_mut().item_spacing.y = S2;
        }
    }
}

/// Who the shown link is for and how long it works, for the card, People and the Invite
/// button's tooltip. Each link lets one person in (`engine/invites.rs`), so a forwarded link
/// is no use to a second guest.
pub fn lifetime_text(call: &Call, now_unix: u64) -> String {
    if call.invite_until_end {
        return "One person · until the call ends".to_owned();
    }
    if call.invite_expires == 0 {
        return "One person per link".to_owned();
    }
    match call.invite_expires.saturating_sub(now_unix) {
        0..60 => "One person · expires in under a minute".to_owned(),
        left => format!(
            "One person · expires in {n} min",
            n = left.div_ceil(60) as usize
        ),
    }
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Under a copy button in the People panel: how long the link works, the nearby code, the QR
/// and full link as a pair, and the "until the call ends" switch drawn by `switch`.
pub fn lifetime(
    view: &mut CallView,
    ui: &mut Ui,
    switch: impl FnOnce(&mut Ui, &mut bool, &str) -> egui::Response,
) {
    ui.with_layout(column(rtl(ui)), |ui| {
        ui.spacing_mut().item_spacing.y = S2;
        let life = lifetime_text(&view.call, now_unix());
        text::centred(ui, &life, Type::Small, MUTED);
        nearby_code(view, ui);
        let qr = Button::secondary("QR code").icon(Icon::Qr).hint(QR_HINT);
        let full = Button::secondary("Full link")
            .icon(Icon::Link)
            .hint(FULL_HINT);
        let (show_qr, copy_full) = match extras(&view.call) {
            Extras::Both => {
                let (qr, full) = pair(ui, qr, full);
                (qr.clicked(), full.clicked())
            }
            Extras::Qr => (qr.wide().show(ui).clicked(), false),
            Extras::FullLink => (false, full.wide().show(ui).clicked()),
            Extras::None => (false, false),
        };
        if show_qr {
            crate::invite_qr::open(ui.ctx());
        }
        if copy_full {
            view.copy_full_invite(ui.ctx());
        }
        let mut on = view.call.invite_until_end;
        let hint = until_end_hint(&view.call);
        let row = switch(ui, &mut on, UNTIL_END);
        if row.on_hover_text(hint).changed() {
            ask_until_end(view, on);
        }
    });
}

const UNTIL_END: &str = "Until the call ends";

fn until_end_hint(call: &Call) -> &'static str {
    if call.lobby_on {
        "Links work until the call ends instead of expiring. Each link still lets one \
         person in, and you still admit them. Changing this makes a new link."
    } else {
        "Links work until the call ends instead of expiring. Each link still lets one \
         person in. Changing this makes a new link."
    }
}

fn ask_until_end(view: &mut CallView, on: bool) {
    view.call.invite_until_end = on;
    view.call.outbox.push(Action::InviteUntilEnd(on));
}

/// The switch that keeps links working until the call ends, as a row of a group. `detail` is
/// its second line and may be empty.
pub(crate) fn until_end(view: &mut CallView, ui: &mut Ui, detail: &str) {
    let mut on = view.call.invite_until_end;
    let row = Row::new(UNTIL_END)
        .detail(detail)
        .hint(until_end_hint(&view.call));
    if row.switch(ui, &mut on).changed() {
        ask_until_end(view, on);
    }
}

/// The code guests nearby type to get the invite, when the call has one.
fn nearby_code(view: &CallView, ui: &mut Ui) {
    if view.call.nearby_code.is_empty() {
        return;
    }
    let nearby = format!("Nearby code {code}", code = view.call.nearby_code);
    text::centred(ui, &nearby, Type::Button, TEXT).on_hover_text(
        "Guests who find this call nearby type this code to get the invite. Tell it only to \
             people you want to invite.",
    );
}

pub(crate) const COPY_HINT: &str =
    "Anyone with the invite can ask to join. You still decide who gets in.";
const QR_HINT: &str = "Show the whole invitation as a QR code. No server is needed to read it.";
pub(crate) const FULL_HINT: &str = "Copy a longer link for a guest who cannot connect with the short one.";

/// Which of the QR and full link actions show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Extras {
    Both,
    Qr,
    FullLink,
    None,
}

/// A demo call has no real invitation for a QR; the full link only differs when the shown
/// one is short.
fn extras(call: &Call) -> Extras {
    match (!call.demo, call.invite != call.invite_full) {
        (true, true) => Extras::Both,
        (true, false) => Extras::Qr,
        (false, true) => Extras::FullLink,
        (false, false) => Extras::None,
    }
}

/// Said instead of blaming the router when Veil's port opening is off.
const PORT_OPENING_OFF: &str =
    "Veil is not set to open a port: turn on Open a port on my router in Settings > Connection.";

/// For a host: a line under the link while the Way in is checked, or when guests outside may
/// not reach the call, with what to do in its tooltip (`engine/way_in.rs`).
pub fn way_in(ui: &mut Ui, way_in: &WayIn) {
    let (first, why, guide) = match way_in {
        WayIn::NotNeeded | WayIn::Confirmed => return,
        WayIn::Checking => {
            text::centred(ui, "Checking how guests can reach you…", Type::Small, MUTED);
            return;
        }
        WayIn::Ipv6Only { confirmed, guide } => (
            if *confirmed {
                "Only guests with IPv6 can join."
            } else {
                "Only guests with IPv6 may join."
            },
            "Your router did not open an IPv4 port.",
            guide,
        ),
        WayIn::NoneFound(guide) => (
            "Guests outside your network can't join yet.",
            "Your router did not open a port.",
            guide,
        ),
    };
    let (why, tip) = match guide {
        Some(guide) => (why, guide.as_str()),
        None => (PORT_OPENING_OFF, PORT_OPENING_OFF),
    };
    let words = format!("{} {why}", first);
    text::centred(ui, &words, Type::Small, WARN).on_hover_text(tip);
}

/// The card's height before it has been measured once.
const CARD_GUESS: f32 = 440.0;
/// The card's widest width.
const CARD_WIDTH: f32 = 480.0;
/// The height of the box that shows the link, the same as the button under it.
const LINK_BOX: f32 = 48.0;
/// How much of the link is on screen: enough to see that there is one. A short link with one IPv4
/// server has its secret from the 16th character on, so none of it shows in a shared screen.
const LINK_SHOWN: usize = 15;

/// The card's top edge: centred on the stage, but never above its top.
fn card_top(top: f32, bottom: f32, height: f32) -> f32 {
    ((top + bottom - height) / 2.0).max(top + S2)
}

/// What was pressed on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pressed {
    Copy,
    Qr,
    FullLink,
}

/// The stage while nobody has joined: the invite, who it lets in and for how long, the QR and
/// full link, and the Way in warning right under the link. It scrolls when the stage is short.
pub fn card(view: &mut CallView, ui: &mut Ui, area: Rect) {
    let width = CARD_WIDTH.min(area.width() - 2.0 * S2).max(1.0);
    let room = (area.height() - 2.0 * S2).max(1.0);
    let id = ui.scope_id().with("invite-card-height");
    let height: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(CARD_GUESS);
    let top = card_top(area.top(), area.bottom(), height);
    let rect = Rect::from_min_size(pos2(area.center().x - width / 2.0, top), vec2(width, room));
    let layout = column(rtl(ui));
    let margin = if width < CARD_WIDTH { S4 } else { S8 };
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
    let shown = Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(R_MD)
        .inner_margin(Margin::same(margin as i8))
        .show(&mut inner, |ui| {
            ScrollArea::vertical()
                .id_salt("invite-card")
                .max_height((room - 2.0 * margin).max(1.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.with_layout(layout, |ui| contents(view, ui)).inner
                })
                .inner
        });
    let measured = shown.response.rect.height();
    if (measured - height).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(id, measured));
        ui.ctx().request_repaint();
    }
    match shown.inner {
        Some(Pressed::Copy) => view.copy_invite(ui.ctx()),
        Some(Pressed::Qr) => crate::invite_qr::open(ui.ctx()),
        Some(Pressed::FullLink) => view.copy_full_invite(ui.ctx()),
        None => {}
    }
}

fn contents(view: &mut CallView, ui: &mut Ui) -> Option<Pressed> {
    ui.spacing_mut().item_spacing.y = S3;
    text::centred_heading(ui, "Waiting for others to join", Type::Panel);
    one_each(ui);
    ui.add_space(S2);
    link_box(ui, &view.call.invite);
    let copy = copy_button(&view.call, "Copy invite link")
        .size(Size::Panel)
        .wide()
        .show(ui);
    let mut pressed = copy.clicked().then_some(Pressed::Copy);
    let life = lifetime_text(&view.call, now_unix());
    led_line(ui, &life, Type::Secondary, |ui, at| {
        Icon::People.paint(ui.painter(), at.center(), 14.0, MUTED);
    });
    way_in(ui, &view.call.way_in);
    nearby_code(view, ui);
    pressed = links(ui, extras(&view.call)).or(pressed);
    inset_group(ui, |ui| until_end(view, ui, "Still one person per link"));
    pressed
}

/// The button that copies the link, on a stage with nobody else. It is the main action until
/// someone knocks; then letting them in is (PRI-02).
pub(crate) fn copy_button<'a>(call: &Call, label: &'a str) -> Button<'a> {
    let button = if call.lobby.is_empty() {
        Button::primary(label)
    } else {
        Button::secondary(label)
    };
    button.icon(Icon::Copy).hint(COPY_HINT)
}

/// The start of the link, so the host can see there is one. It is copied, never typed.
fn link_box(ui: &mut Ui, invite: &str) {
    let (words, ink) = if invite.is_empty() {
        ("Preparing invite…".to_owned(), MUTED)
    } else if invite.chars().count() > LINK_SHOWN {
        let start: String = invite.chars().take(LINK_SHOWN).collect();
        (format!("{start}…"), TEXT)
    } else {
        (invite.to_owned(), TEXT)
    };
    let width = ui.available_width();
    let laid = text::line(ui, &words, Type::Body, width - 2.0 * S4);
    let size = vec2(width, LINK_BOX.max(laid.size().y + 2.0 * S2));
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &words));
    ui.painter().rect_filled(rect, R_SM, RAISED);
    text::paint(ui, Lane::new(ui, rect, S4).rest(), laid, Place::Start, ink);
}

/// The quieter ways to invite, side by side in the middle, or under each other when the text
/// is too large for that.
fn links(ui: &mut Ui, shown: Extras) -> Option<Pressed> {
    const QR: (&str, &str, Pressed) = ("QR code", QR_HINT, Pressed::Qr);
    const FULL: (&str, &str, Pressed) = ("Full link", FULL_HINT, Pressed::FullLink);
    let shown: &[_] = match shown {
        Extras::Both => &[QR, FULL],
        Extras::Qr => &[QR],
        Extras::FullLink => &[FULL],
        Extras::None => return None,
    };
    let mut pressed = None;
    let mut add = |ui: &mut Ui, centred: bool, (label, hint, action): (&str, &str, Pressed)| {
        let response = if centred {
            centred_link(ui, label)
        } else {
            link(ui, label)
        };
        if response.on_hover_text(hint).clicked() {
            pressed = Some(action);
        }
    };
    let words =
        |(label, ..): &(&str, _, _)| text::line(ui, label, Type::Secondary, f32::INFINITY).size();
    // Each link has S2 either side of its words, and a dot between two takes S3.
    let gaps = S3 * (shown.len() - 1) as f32;
    let width: f32 = shown.iter().map(|one| words(one).x + 2.0 * S2).sum::<f32>() + gaps;
    let tall = shown.iter().map(|one| words(one).y).fold(0.0, f32::max);
    if width > ui.available_width() {
        for one in shown {
            add(ui, true, *one);
        }
        return pressed;
    }
    let size = vec2(ui.available_width(), form(ui.ctx()).target().max(tall + S2));
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let row = Rect::from_center_size(row.center(), vec2(width, size.y));
    let mut row = ui.new_child(UiBuilder::new().max_rect(row).layout(across(rtl(ui))));
    row.spacing_mut().item_spacing.x = 0.0;
    for (index, one) in shown.iter().enumerate() {
        if index > 0 {
            let (gap, _) = row.allocate_exact_size(vec2(S3, size.y), Sense::hover());
            let dot = text::line(&row, "·", Type::Secondary, S3);
            text::paint(&row, gap, dot, Place::Middle, MUTED);
        }
        add(&mut row, false, *one);
    }
    pressed
}

#[cfg(test)]
mod tests;
