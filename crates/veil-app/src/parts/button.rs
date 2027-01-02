//! Buttons with words: the main action, the quiet one, the red one, a pair, and links.
//!
//! Invariants:
//! - One primary button on a screen (PRI-02). The main button of a [`pair`] is at the end of
//!   the row, and both are the same width (BTN-01).
//! - A disabled button keeps its place and size, and its tooltip says why.
//! - The label is never cut: it wraps and the button grows.

use eframe::egui::{Color32, Id, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use super::hint;
use super::layout::{Lane, fill_for, focus_ring, form, halves};
use super::text::{self, Place};
use crate::icons::Icon;
use crate::theme::{self, MUTED, ON_FILL, R_SM, RAISED, S2, S4, TEXT, Type};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Primary,
    Secondary,
    Danger,
}

/// How tall a button is, by where it stands. The phone uses 52, and 44 for `Compact`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// The main action of a whole screen: 52.
    Screen,
    /// The action at the foot of a side panel: 48.
    Panel,
    /// In dialogs and everywhere else: 44.
    Dialog,
    /// Beside a row's text: 36.
    Compact,
}

/// The space between an icon and the label.
const ICON_SLOT: f32 = 26.0;
const ICON: f32 = 16.0;

/// A button, built up and then shown: `Button::primary("Join now").wide().show(ui)`.
#[derive(Clone, Copy)]
pub struct Button<'a> {
    label: &'a str,
    kind: Kind,
    icon: Option<Icon>,
    hint: &'a str,
    enabled: bool,
    width: f32,
    centred: bool,
    size: Size,
}

impl<'a> Button<'a> {
    fn new(label: &'a str, kind: Kind) -> Self {
        Self {
            label,
            kind,
            icon: None,
            hint: "",
            enabled: true,
            width: 0.0,
            centred: false,
            size: Size::Dialog,
        }
    }

    /// The one main action.
    pub fn primary(label: &'a str) -> Self {
        Self::new(label, Kind::Primary)
    }

    /// Any other action.
    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, Kind::Secondary)
    }

    /// Leave, or the confirming button of something destructive.
    pub fn danger(label: &'a str) -> Self {
        Self::new(label, Kind::Danger)
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The tooltip. Give one when the button can be disabled, saying why.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// At least `width` wide. Without it, the button fits its label.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// As wide as the column.
    pub fn wide(self) -> Self {
        self.width(f32::INFINITY)
    }

    /// In the middle of the column, for a start screen.
    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    pub fn size(mut self, size: Size) -> Self {
        self.size = size;
        self
    }

    fn icon_slot(&self) -> f32 {
        if self.icon.is_some() { ICON_SLOT } else { 0.0 }
    }

    /// The height this needs at `width`.
    /// How tall it is when `width` wide: a long label takes more lines.
    pub(crate) fn height(&self, ui: &Ui, width: f32) -> f32 {
        let form = form(ui.ctx());
        let least = match self.size {
            Size::Screen => form.pick(52.0, 52.0),
            Size::Panel => form.pick(48.0, 52.0),
            Size::Dialog => form.pick(44.0, 52.0),
            Size::Compact => form.pick(36.0, 44.0),
        };
        let room = width - 2.0 * S4 - self.icon_slot();
        let words = text::wrapped(ui, self.label, Type::Button, room);
        least.max(words.size().y + 2.0 * S2)
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let words = text::wrapped(ui, self.label, Type::Button, f32::INFINITY);
        let natural = words.size().x + self.icon_slot() + 2.0 * S4;
        let width = natural.max(self.width).min(ui.available_width());
        let size = vec2(width, self.height(ui, width));
        let row = if self.centred {
            vec2(ui.available_width(), size.y)
        } else {
            size
        };
        let (row, base) = ui.allocate_exact_size(row, Sense::hover());
        let rect = Rect::from_center_size(row.center(), size);
        self.show_in(ui, rect, base.id.with("button"))
    }

    /// Draws the button in `rect`, which is already set aside.
    pub(super) fn show_in(self, ui: &Ui, rect: Rect, id: Id) -> Response {
        let enabled = self.enabled && ui.is_enabled();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(rect, id, sense);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, self.label));
        if ui.is_rect_visible(rect) {
            let (rest, hovered, pressed, ink) = match self.kind {
                _ if !enabled => (RAISED, RAISED, RAISED, MUTED),
                Kind::Primary => (
                    theme::ACCENT,
                    theme::ACCENT_HOVER,
                    theme::ACCENT_PRESSED,
                    ON_FILL,
                ),
                Kind::Danger => (
                    theme::DANGER,
                    theme::DANGER_HOVER,
                    theme::DANGER_PRESSED,
                    ON_FILL,
                ),
                Kind::Secondary => (RAISED, theme::RAISED_HOVER, theme::RAISED_PRESSED, TEXT),
            };
            ui.painter()
                .rect_filled(rect, R_SM, fill_for(&response, rest, hovered, pressed));
            focus_ring(ui, &response, rect, R_SM);
            self.paint_words(ui, rect, ink);
        }
        if self.hint.is_empty() {
            response
        } else {
            hint::on(response, self.hint)
        }
    }

    fn paint_words(&self, ui: &Ui, rect: Rect, ink: Color32) {
        let slot = self.icon_slot();
        let words = text::wrapped(ui, self.label, Type::Button, rect.width() - 2.0 * S4 - slot);
        let content =
            Rect::from_center_size(rect.center(), vec2(words.size().x + slot, rect.height()));
        let mut lane = Lane::new(ui, content, 0.0);
        if let Some(icon) = self.icon {
            let at = lane.start(slot);
            let mut at = Lane::new(ui, at, 0.0);
            icon.paint(ui.painter(), at.start(ICON).center(), ICON, ink);
        }
        text::paint(ui, lane.rest(), words, Place::Start, ink);
    }
}

/// Two buttons of one width filling the column: `other` first, `main` at the end.
/// Returns their responses in that order.
pub fn pair(ui: &mut Ui, other: Button<'_>, main: Button<'_>) -> (Response, Response) {
    let width = ui.available_width();
    let each = ((width - theme::S3) / 2.0).max(0.0);
    let height = other.height(ui, each).max(main.height(ui, each));
    let (row, base) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let (start, end) = halves(ui, row);
    let other = other.show_in(ui, start, base.id.with("other"));
    let main = main.show_in(ui, end, base.id.with("main"));
    (other, main)
}

/// An action written as a link, beside other words.
pub fn link(ui: &mut Ui, label: &str) -> Response {
    text_action(ui, label, theme::LINK, false)
}

/// A link in the middle of the column, for a second choice under the buttons.
pub fn centred_link(ui: &mut Ui, label: &str) -> Response {
    text_action(ui, label, theme::LINK, true)
}

/// A destructive choice in the middle of the column under a pair, such as ending the call for everyone. It should ask
/// again before it acts.
pub fn danger_link(ui: &mut Ui, label: &str) -> Response {
    text_action(ui, label, theme::DANGER_TEXT, true)
}

fn text_action(ui: &mut Ui, label: &str, colour: Color32, centred: bool) -> Response {
    let words = text::wrapped(ui, label, Type::Secondary, ui.available_width() - 2.0 * S2);
    let target = form(ui.ctx()).target();
    let height = target.max(words.size().y + S2);
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    // A short word such as "Go" still gets a whole fingertip (SIZ-01).
    let natural = target.max(words.size().x + 2.0 * S2);
    let row = if centred {
        ui.available_width()
    } else {
        natural
    };
    let (row, base) = ui.allocate_exact_size(vec2(row, height), Sense::hover());
    let rect = Rect::from_center_size(row.center(), vec2(natural, height));
    let response = ui.interact(rect, base.id.with("link"), sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let ink = if ui.is_enabled() { colour } else { MUTED };
    let size = words.size();
    text::paint(ui, rect, words, Place::Middle, ink);
    if response.hovered() {
        let y = rect.center().y + size.y / 2.0 - 1.0;
        let half = size.x / 2.0;
        ui.painter().line_segment(
            [
                pos2(rect.center().x - half, y),
                pos2(rect.center().x + half, y),
            ],
            Stroke::new(1.0, ink),
        );
    }
    focus_ring(ui, &response, rect.shrink2(vec2(0.0, 2.0)), theme::R_XS);
    response
}
