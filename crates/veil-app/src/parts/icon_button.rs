//! Buttons that show only an icon: the action bar, corners and the ends of rows.
//!
//! Invariants:
//! - The name is always a tooltip and the spoken name, since nothing on screen says it.
//! - Two buttons joined in one shape share a flat edge with nothing sticking out: the same
//!   height, rounded on the outside only ([`side`], [`joined_corners`]).
//! - A dot never stands alone: it comes with words that are added to the name (VEIL-02).
//! - A microphone or camera that is off is a crossed icon on the danger tint, not a colour
//!   alone (VEIL-01).

use eframe::egui::{Context, CornerRadius, Response, Role, Sense, Ui, WidgetInfo, pos2, vec2};

use super::chip::{Meaning, paint_dot};
use super::hint;
use super::layout::{Lane, fill_for, focus_ring, form, rtl};
use crate::icons::Icon;
use crate::theme::{self, MUTED, R_SM, RAISED, TEXT};

/// How large an icon button is, by where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// In the call's action bar: 46, and 48 on the phone.
    Bar,
    /// In the corner of a screen or panel: 40, and 44 on the phone.
    Corner,
    /// At the end of a row: 32, and 44 on the phone.
    Inline,
}

/// How tall and wide a button is in `place`.
pub fn side(ctx: &Context, place: Place) -> f32 {
    let form = form(ctx);
    match place {
        Place::Bar => form.pick(46.0, 48.0),
        Place::Corner => form.pick(40.0, 44.0),
        Place::Inline => form.pick(32.0, 44.0),
    }
}

/// The corners of one half of two joined buttons: rounded on the outside, flat where they meet.
pub fn joined_corners(ui: &Ui, leading: bool) -> CornerRadius {
    let (west, east) = if leading == rtl(ui) {
        (0, R_SM)
    } else {
        (R_SM, 0)
    };
    CornerRadius {
        nw: west,
        sw: west,
        ne: east,
        se: east,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Plain,
    /// Its panel is open, or its mode is on.
    Selected(bool),
    /// A device that can be switched off.
    Device {
        on: bool,
    },
}

pub struct IconButton<'a> {
    icon: Icon,
    name: &'a str,
    hint: &'a str,
    place: Place,
    state: State,
    dot: Option<(Meaning, &'a str)>,
    joined: bool,
    quiet: bool,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: Icon, name: &'a str) -> Self {
        Self {
            icon,
            name,
            hint: name,
            place: Place::Inline,
            state: State::Plain,
            dot: None,
            joined: false,
            quiet: false,
        }
    }

    /// The microphone or camera button. `on` is spoken as its state.
    pub fn device(icon: Icon, name: &'a str, on: bool) -> Self {
        Self {
            state: State::Device { on },
            place: Place::Bar,
            ..Self::new(icon, name)
        }
    }

    pub fn place(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    /// Marks a button whose panel is open or whose mode is on.
    pub fn selected(mut self, selected: bool) -> Self {
        self.state = State::Selected(selected);
        self
    }

    /// A tooltip that says more than the name, such as why it is disabled.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }

    /// A dot in the corner, with the words a screen reader adds to the name.
    pub fn dot(mut self, dot: Option<(Meaning, &'a str)>) -> Self {
        self.dot = dot;
        self
    }

    /// The leading half of a pair, with the arrow that opens its menu right after it.
    pub fn joined(mut self, joined: bool) -> Self {
        self.joined = joined;
        self
    }

    /// A muted mark until the pointer or the keyboard is on it, for an action on every row.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    fn spoken(&self) -> String {
        match self.dot {
            Some((_, words)) => format!("{}, {words}", self.name),
            None => self.name.to_owned(),
        }
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let side = side(ui.ctx(), self.place);
        let enabled = ui.is_enabled();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(side, side), sense);
        let spoken = self.spoken();
        response.widget_info(|| match self.state {
            State::Plain => WidgetInfo::labeled(Role::Button, enabled, &spoken),
            State::Selected(on) | State::Device { on } => {
                WidgetInfo::selected(Role::Button, enabled, on, &spoken)
            }
        });
        if ui.is_rect_visible(rect) {
            let off = self.state == State::Device { on: false };
            let (rest, hovered, pressed) = match self.state {
                State::Device { on: false } => (
                    theme::DANGER_TINT,
                    theme::DANGER_TINT_HOVER,
                    theme::DANGER_TINT_PRESSED,
                ),
                State::Selected(true) => (
                    theme::RAISED_HOVER,
                    theme::RAISED_HOVER,
                    theme::RAISED_PRESSED,
                ),
                // Quiet at the end of a row until the pointer is on it.
                _ if self.place == Place::Inline => (
                    eframe::egui::Color32::TRANSPARENT,
                    theme::RAISED_HOVER,
                    theme::RAISED_PRESSED,
                ),
                _ => (RAISED, theme::RAISED_HOVER, theme::RAISED_PRESSED),
            };
            let fill = if enabled {
                fill_for(&response, rest, hovered, pressed)
            } else {
                rest
            };
            let ink = match self.state {
                _ if !enabled => MUTED,
                State::Device { on: false } => theme::DANGER_TEXT,
                State::Selected(true) => theme::LINK,
                _ if self.quiet && !response.hovered() && !response.has_focus() => MUTED,
                _ => TEXT,
            };
            let painter = ui.painter();
            let corners = if self.joined {
                joined_corners(ui, true)
            } else {
                CornerRadius::same(R_SM)
            };
            painter.rect_filled(rect, corners, fill);
            let glyph = match self.place {
                Place::Bar => 20.0,
                Place::Corner => 18.0,
                Place::Inline => 16.0,
            };
            if off {
                self.icon
                    .paint_off(painter, rect.center(), glyph, ink, fill);
            } else {
                self.icon.paint(painter, rect.center(), glyph, ink);
            }
            if let Some((meaning, _)) = self.dot {
                let corner = Lane::new(ui, rect, 0.0).end(18.0);
                paint_dot(ui, pos2(corner.center().x, rect.top() + 9.0), meaning);
            }
            focus_ring(ui, &response, rect, R_SM);
        }
        // What the dot means, for someone who points at the button to find out (BAR-03).
        let plain = self.hint == self.name;
        hint::on(response, if plain { &spoken } else { self.hint })
    }
}
