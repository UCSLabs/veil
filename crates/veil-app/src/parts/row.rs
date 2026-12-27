//! Rows for groups and menus: a link to more, a tick, a switch, a plain fact or an action.
//!
//! Purpose: one painter for every list, so a settings group and a pop-up menu line up the same.
//! The container (`group`, `inset_group` or `menu::menu`) sets the height and the hairlines.
//!
//! Invariants:
//! - The whole row can be pressed, not only its switch or tick.
//! - A label that does not fit is cut on screen, and the tooltip then has all of it.
//! - A red row is only ever for something destructive, and says so in words.

use eframe::egui::{
    Color32, CornerRadius, Frame, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, vec2,
};

use super::layout::{
    Lane, column, fill_for, focus_ring_inside, form, paint_chevron, paint_tick, rtl,
};
use super::switch::{SWITCH, paint_switch};
use super::text::{self, Place};
use crate::icons::Icon;
use crate::theme::{self, MUTED, R_MD, R_XS, S1, S2, S3, S5, SURFACE, TEXT, TILE, Type};

/// The least height of a row in a group. Menu rows are lower, which is how a row knows.
const GROUP_ROW: f32 = 52.0;
const ICON: f32 = 18.0;

/// A block of rows on the page.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    block(ui, SURFACE, add)
}

/// A block of rows inside a panel, dialog or sheet.
pub fn inset_group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    block(ui, TILE, add)
}

fn block<R>(ui: &mut Ui, fill: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let layout = column(rtl());
    Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(R_MD))
        .show(ui, |ui| {
            ui.with_layout(layout, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.spacing_mut().interact_size.y = GROUP_ROW;
                add(ui)
            })
            .inner
        })
        .inner
}

/// What stands at the end of a row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Nothing,
    More,
    Tick(bool),
    Switch(bool),
}

/// A row, built up and then shown by saying what it does:
/// `Row::new("Speaker").value("Headset").nav(ui)`.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    label: &'a str,
    detail: &'a str,
    value: &'a str,
    icon: Option<Icon>,
    hint: &'a str,
    enabled: bool,
    danger: bool,
}

impl<'a> Row<'a> {
    pub fn new(label: &'a str) -> Self {
        Self::named(text::words(label))
    }

    /// A row for something with a name that someone chose, such as a person or a saved setup.
    /// The name is never translated.
    pub fn named(label: &'a str) -> Self {
        Self {
            label,
            detail: "",
            value: "",
            icon: None,
            hint: "",
            enabled: true,
            danger: false,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A short second line. Prefer a [`Row::hint`]: most rows need no second line.
    pub fn detail(mut self, detail: &'a str) -> Self {
        self.detail = text::words(detail);
        self
    }

    /// The current choice, muted, at the end of the row.
    pub fn value(mut self, value: &'a str) -> Self {
        self.value = text::words(value);
        self
    }

    /// The tooltip, for the explanation that is not on screen.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = text::words(hint);
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Opens another page or list. An arrow at the end.
    pub fn nav(self, ui: &mut Ui) -> Response {
        self.show(ui, End::More, true)
    }

    /// Acts at once.
    pub fn action(self, ui: &mut Ui) -> Response {
        self.show(ui, End::Nothing, true)
    }

    /// Acts at once and is destructive.
    pub fn danger(mut self, ui: &mut Ui) -> Response {
        self.danger = true;
        self.show(ui, End::Nothing, true)
    }

    /// One of a list where one is chosen.
    pub fn tick(self, ui: &mut Ui, chosen: bool) -> Response {
        self.show(ui, End::Tick(chosen), true)
    }

    /// A setting that is on or off. The whole row switches it.
    pub fn switch(self, ui: &mut Ui, on: &mut bool) -> Response {
        let mut response = self.show(ui, End::Switch(*on), true);
        if response.clicked() {
            *on = !*on;
            response.mark_changed();
        }
        response
    }

    /// A fact. It cannot be pressed.
    pub fn fact(self, ui: &mut Ui) -> Response {
        self.show(ui, End::Nothing, false)
    }

    fn info(&self, end: End, press: bool, menu: bool, enabled: bool) -> WidgetInfo {
        let mut name = self.label.to_owned();
        for more in [self.value, self.detail] {
            if !more.is_empty() {
                name.push_str(", ");
                name.push_str(more);
            }
        }
        match (end, menu) {
            _ if !press => WidgetInfo::labeled(Role::Label, enabled, name),
            (End::Tick(on), true) => WidgetInfo::selected(Role::MenuItemRadio, enabled, on, name),
            (End::Tick(on), false) => WidgetInfo::selected(Role::RadioButton, enabled, on, name),
            (End::Switch(on), true) => {
                WidgetInfo::selected(Role::MenuItemCheckBox, enabled, on, name)
            }
            (End::Switch(on), false) => WidgetInfo::selected(Role::Switch, enabled, on, name),
            (_, true) => WidgetInfo::labeled(Role::MenuItem, enabled, name),
            (_, false) => WidgetInfo::labeled(Role::Button, enabled, name),
        }
    }

    fn show(self, ui: &mut Ui, end: End, press: bool) -> Response {
        let least = ui.spacing().interact_size.y.max(form(ui.ctx()).target());
        let grouped = least >= GROUP_ROW;
        let pad = if grouped { S5 } else { S3 };
        let role = if grouped { Type::Body } else { Type::Secondary };
        let width = ui.available_width();

        let end_width = match end {
            End::Nothing => 0.0,
            End::More | End::Tick(_) => 14.0 + S2,
            End::Switch(_) => SWITCH.x + S3,
        };
        let icon_width = if self.icon.is_some() { ICON + S3 } else { 0.0 };
        let room = (width - 2.0 * pad - end_width - icon_width).max(1.0);
        // The value gets what the label leaves, and at least half.
        let natural = text::line(ui, self.label, role, f32::INFINITY).size().x;
        let value = text::line(ui, self.value, role, (room - natural - S2).max(room * 0.5));
        let value_width = if self.value.is_empty() {
            0.0
        } else {
            value.size().x + S2
        };
        let label = text::line(ui, self.label, role, room - value_width);
        let detail = (!self.detail.is_empty())
            .then(|| text::wrapped(ui, self.detail, Type::Small, room - value_width));
        let words = label.size().y + detail.as_ref().map_or(0.0, |d| d.size().y + S1);
        let height = least.max(words + 2.0 * S2);

        let first = ui.min_rect().height() < 1.0;
        let enabled = self.enabled && ui.is_enabled();
        let sense = if press && enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        response.widget_info(|| self.info(end, press, !grouped, enabled));
        let cut = label.elided || value.elided;
        if ui.is_rect_visible(rect) {
            if press && enabled {
                let hot = theme::RAISED_HOVER;
                let fill = fill_for(&response, Color32::TRANSPARENT, hot, theme::RAISED_PRESSED);
                let radius = if grouped { R_MD } else { R_XS };
                ui.painter().rect_filled(rect, radius, fill);
            }
            if grouped && !first {
                let mut line = Lane::new(rect, 0.0);
                line.start(pad);
                let line = line.rest();
                ui.painter()
                    .hline(line.x_range(), rect.top(), Stroke::new(1.0, theme::LINE));
            }
            let (ink, quiet) = match (enabled, self.danger) {
                (false, _) => (MUTED, MUTED),
                (true, true) => (theme::DANGER_TEXT, theme::DANGER_TEXT),
                (true, false) => (TEXT, MUTED),
            };
            let mut lane = Lane::new(rect, pad);
            if let Some(icon) = self.icon {
                let at = lane.start(ICON).center();
                icon.paint(ui.painter(), at, ICON, quiet);
                lane.start(S3);
            }
            let lit = press && enabled && response.hovered();
            paint_end(ui, &mut lane, end, enabled, lit);
            if value_width > 0.0 {
                text::paint(ui, lane.end(value_width), value, Place::End, MUTED);
            }
            let words =
                Rect::from_center_size(lane.rest().center(), vec2(lane.rest().width(), words));
            let mut top = words;
            top.max.y = top.min.y + label.size().y;
            text::paint(ui, top, label, Place::Start, ink);
            if let Some(detail) = detail {
                let mut bottom = words;
                bottom.min.y = bottom.max.y - detail.size().y;
                text::paint(ui, bottom, detail, Place::Start, MUTED);
            }
            focus_ring_inside(ui, &response, rect, if grouped { R_MD } else { R_XS });
        }
        let tip = match (self.hint.is_empty(), cut) {
            (true, false) => return response,
            (true, true) => format!("{} {}", self.label, self.value),
            (false, false) => self.hint.to_owned(),
            (false, true) => format!("{} {}\n{}", self.label, self.value, self.hint),
        };
        crate::i18n::hover_text(response, &tip)
    }
}

fn paint_end(ui: &Ui, lane: &mut Lane, end: End, enabled: bool, lit: bool) {
    match end {
        End::Nothing => {}
        End::More => {
            paint_chevron(ui, lane.end(14.0).center(), false, MUTED);
            lane.end(S2);
        }
        End::Tick(chosen) => {
            let at = lane.end(14.0).center();
            if chosen {
                paint_tick(ui.painter(), at, if enabled { theme::LINK } else { MUTED });
            }
            lane.end(S2);
        }
        End::Switch(on) => {
            let track = Rect::from_center_size(lane.end(SWITCH.x).center(), SWITCH);
            paint_switch(ui, track, on, enabled, lit);
            lane.end(S3);
        }
    }
}
