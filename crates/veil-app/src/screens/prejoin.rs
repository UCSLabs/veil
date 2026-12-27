//! Before joining, on the desktop: see yourself, choose your devices and your name, then join.
//! Everything is in the open and nothing stands on the picture. In a wide window the picture is
//! large at the start, with the effects that change it underneath, and a column beside it holds
//! your name, the devices (`prejoin/devices.rs`), the call's settings (`prejoin/options.rs`) and
//! the one main button. In a narrow or low window all of it is one column.
//!
//! A host is asked once about the router (`prejoin/router.rs`), and told when the firewall would
//! block guests (`firewall_note.rs`).
//!
//! Invariants:
//! - The main button is always in the window: what is above it scrolls.
//! - Nothing is drawn over the picture but what is wrong with it.
//! - No menu opens from inside another.

pub mod devices;
pub mod options;
pub mod preview;
mod router;

use eframe::egui::{
    self, CentralPanel, Frame, Id, Margin, Rect, Role, ScrollArea, Sense, Ui, UiBuilder, Vec2,
    pos2, vec2,
};

use crate::app::VeilApp;
use crate::firewall::{Profile, State};
use crate::i18n::trf;
use crate::parts::button::{Button, Size};
use crate::parts::field::Field;
use crate::parts::layout::{Lane, column, rtl};
use crate::parts::page;
use crate::parts::text;
use crate::screens::{bar_menus, effects, firewall_note};
use crate::theme::{self, MUTED, S1, S2, S3, S4, S5, S6, S8, TEXT, Type};
use preview::Devices;

/// The least room for the picture and the column to stand side by side.
const WIDE: Vec2 = vec2(780.0, 460.0);
/// The column beside the picture. At its widest, the host's rows for the router and the
/// firewall are on one line.
const SIDE: std::ops::RangeInclusive<f32> = 340.0..=400.0;
/// The widest picture, and the widest single column.
const MAX_PREVIEW_W: f32 = 1600.0;
const NARROW: f32 = 480.0;
/// The most of the height that the effects take from the picture. The rest of them scroll.
const EFFECTS_SHARE: f32 = 0.34;
/// The most of the height that the picture takes in one column.
const NARROW_SHARE: f32 = 0.4;
/// In a page lower than this the host's notes scroll with the settings, at the top, so that
/// they never crowd out what is between them and the main button.
const ROOMY: f32 = 640.0;

/// The picture's size in `space`, over effects that are `effects` high: as large as fits, 16:9.
fn beside(space: Vec2, effects: f32) -> Vec2 {
    let under = effects.min(space.y * EFFECTS_SHARE) + S5;
    let side = side_width(space);
    let width = (space.x - S8 - side)
        .min((space.y - under) * 16.0 / 9.0)
        .min(MAX_PREVIEW_W);
    vec2(width, width * 9.0 / 16.0)
}

fn side_width(space: Vec2) -> f32 {
    (space.x * 0.36).clamp(*SIDE.start(), *SIDE.end())
}

fn is_wide(space: Vec2) -> bool {
    space.x >= WIDE.x && space.y >= WIDE.y
}

/// What the screen shows of this computer, so a test can show any of it.
struct Shown<'a> {
    host: bool,
    devices: &'a Devices,
    firewall: Option<&'a (State, Option<Profile>)>,
}

pub fn show(app: &mut VeilApp, ui: &mut Ui, host: bool) {
    let devices = Devices::of(&app.media);
    // Behind a public rendezvous the warning waits for the call: it matters only if the
    // rendezvous does not answer (`host_status.rs`).
    let ask = host && !app.demo && !app.firewall.behind_rendezvous();
    let firewall = ask.then(|| (app.firewall.state(), app.firewall.profile()));
    draw(app, ui, host, &devices, firewall.as_ref());
}

/// Draws the screen with the devices and the firewall as given, so a test can show any of them.
pub(crate) fn draw(
    app: &mut VeilApp,
    ui: &mut Ui,
    host: bool,
    devices: &Devices,
    firewall: Option<&(State, Option<Profile>)>,
) {
    let shown = Shown {
        host,
        devices,
        firewall,
    };
    let leaving = escape(ui);
    let margin = Margin::symmetric(S6 as i8, S4 as i8);
    CentralPanel::default()
        .frame(Frame::new().fill(theme::PAGE).inner_margin(margin))
        .show(ui, |ui| {
            ui.with_layout(column(rtl()), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if page::back_link(ui, "Home").clicked() || leaving {
                    app.go_home();
                    return;
                }
                ui.add_space(S2);
                let space = ui.available_rect_before_wrap();
                let joining = if is_wide(space.size()) {
                    side_by_side(app, ui, space, &shown)
                } else {
                    one_column(app, ui, space, &shown)
                };
                if joining {
                    preview::join(app, host, devices);
                }
            });
        });
}

/// Whether Escape asks to go back. A menu, the connection report or the name being typed takes
/// it first. egui lets go of a field before the page sees the key, so that is remembered, and
/// this comes before the menu is drawn, so `Context::any_popup_open` would not know of it yet.
fn escape(ui: &Ui) -> bool {
    let key = Id::unique("prejoin-typing");
    let ctx = ui.ctx();
    let typing = ctx.text_edit_focused();
    let was_typing =
        ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<bool>(key), typing));
    let dialog = ctx.memory(|m| m.top_modal_layer()).is_some();
    ui.input(|i| i.key_pressed(egui::Key::Escape))
        && !(was_typing || dialog || egui::Popup::is_any_open(ctx))
}

/// The last height of a part of the page that is measured as it is drawn. A change is used in
/// the next frame.
struct Measured(Id, f32);

impl Measured {
    fn new(ui: &Ui, name: &str, guess: f32) -> Self {
        let id = Id::unique(("prejoin-height", name));
        Self(id, ui.data(|d| d.get_temp(id)).unwrap_or(guess))
    }

    fn set(&self, ui: &Ui, height: f32) {
        if (height - self.1).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(self.0, height));
            ui.ctx().request_repaint();
        }
    }
}

/// A column in `rect` that leaves the page's own place alone.
fn part(ui: &mut Ui, id: &str, rect: Rect) -> Ui {
    let build = UiBuilder::new().id_salt(id).max_rect(rect).layout(column(rtl()));
    let mut ui = ui.new_child(build);
    ui.spacing_mut().item_spacing.y = 0.0;
    ui
}

/// The picture with its effects at the start, and everything else beside it. True when you join.
fn side_by_side(app: &mut VeilApp, ui: &mut Ui, space: Rect, shown: &Shown) -> bool {
    let effects = Measured::new(ui, "effects", 150.0);
    let column = Measured::new(ui, "column", 700.0);
    let picture = beside(space.size(), effects.1);
    let side = side_width(space.size());
    let under = effects.1.min(space.height() - picture.y - S5);

    // The block stands in the middle of the window, a little high.
    let block = (picture.y + S5 + under).max(column.1.min(space.height()));
    let top = space.top() + (space.height() - block).max(0.0) * 0.4;
    let left = space.center().x - (picture.x + S8 + side) / 2.0;
    let whole = Rect::from_min_max(
        pos2(left, top),
        pos2(left + picture.x + S8 + side, space.bottom()),
    );
    let mut lane = Lane::new(whole, 0.0);
    let start = lane.start(picture.x);
    lane.start(S8);

    // First for the keyboard: it is the way in. The effects are extra.
    let mut beside = part(ui, "prejoin-side", lane.rest());
    let (joining, height) = settings_and_join(app, &mut beside, shown, None);
    column.set(ui, height);

    let area = Rect::from_min_size(start.min, picture);
    preview::card(app, ui, area, shown.devices);
    let rest = Rect::from_min_max(pos2(start.left(), area.bottom() + S5), start.max);
    let mut below = part(ui, "prejoin-effects", rest);
    ScrollArea::vertical()
        .id_salt("prejoin-effects")
        .auto_shrink([false, true])
        .show(&mut below, |ui| {
            effects::strip(app, ui);
            effects.set(ui, ui.min_rect().height());
            bar_menus::follow_keyboard(ui);
        });
    joining
}

/// Everything in one column, which scrolls. True when you join.
fn one_column(app: &mut VeilApp, ui: &mut Ui, space: Rect, shown: &Shown) -> bool {
    let width = space.width().min(NARROW);
    let at = pos2(space.center().x - width / 2.0, space.top());
    let rect = Rect::from_min_size(at, vec2(width, space.height()));
    let height = (width * 9.0 / 16.0).min(space.height() * NARROW_SHARE);
    let least = preview::least_height(ui, shown.devices, width);
    let picture = vec2(width, height.max(least));
    let mut ui = part(ui, "prejoin-column", rect);
    settings_and_join(app, &mut ui, shown, Some(picture)).0
}

/// The title, your name, the devices and the settings, then the main button, which stays in
/// view. With `picture`, that and the effects are in the column too. Returns whether you join,
/// and how high all of it is.
fn settings_and_join(
    app: &mut VeilApp,
    ui: &mut Ui,
    shown: &Shown,
    picture: Option<Vec2>,
) -> (bool, f32) {
    let foot = Measured::new(ui, "foot", 80.0);
    let room = ui.available_height();
    let roomy = room >= ROOMY;
    let body = ScrollArea::vertical()
        .id_salt("prejoin-settings")
        .max_height((room - foot.1).max(80.0))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.with_layout(column(rtl()), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                title(app, ui, shown.host);
                if !roomy && notes(app, ui, shown) {
                    ui.add_space(S3);
                }
                if let Some(size) = picture {
                    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                    preview::card(app, ui, area, shown.devices);
                    ui.add_space(S4);
                }
                body(app, ui, shown, picture.is_some());
                bar_menus::follow_keyboard(ui);
            });
        });
    let top = ui.cursor().top();
    if roomy {
        notes(app, ui, shown);
        let quiet = |(state, _): &&(State, _)| !firewall_note::says(state);
        if shown.firewall.filter(quiet).is_some() {
            // Where "Checking your firewall…" stands for a moment, so that it moves nothing.
            ui.add_space(S3 + firewall_note::line_height(ui));
        }
    }
    ui.add_space(S5);
    let joining = join_button(app, ui, shown.host);
    // The ring round the button when it has the keyboard.
    ui.add_space(S1);
    let height = ui.cursor().top() - top;
    foot.set(ui, height);
    (joining, body.content_size.y + height)
}

fn body(app: &mut VeilApp, ui: &mut Ui, shown: &Shown, with_effects: bool) {
    let nameless = app.name.trim().is_empty();
    Field::new(&mut app.name, "Your name")
        .hint("How others see you")
        .limit(veil_call::app_msg::MAX_NAME_CHARS)
        .error(nameless.then_some("Enter your name first."))
        .show(ui);
    ui.add_space(S5);
    devices::rows(app, ui, shown.devices);
    ui.add_space(S5);
    if with_effects {
        ui.scope(|ui| effects::looks(app, ui));
        ui.add_space(S5);
    }
    options::settings(app, ui, shown.host);
}

/// What a host should know or answer first: the router, then the firewall. False when there is
/// nothing.
fn notes(app: &mut VeilApp, ui: &mut Ui, shown: &Shown) -> bool {
    let top = ui.cursor().top();
    if shown.host && !app.demo && router::asks(app) {
        ui.add_space(S3);
        router::question(app, ui);
        ui.add_space(S1);
    }
    if let Some((state, profile)) = shown
        .firewall
        .filter(|(state, _)| firewall_note::says(state))
    {
        ui.add_space(S3);
        let pressed = firewall_note::note(ui, state, *profile, true);
        firewall_note::act(&app.firewall, pressed, ui.ctx());
    }
    ui.cursor().top() > top
}

fn join_button(app: &VeilApp, ui: &mut Ui, host: bool) -> bool {
    let (label, hint) = match (app.demo, host) {
        (true, true) => ("Start call", ""),
        (true, false) => ("Join now", ""),
        (false, true) => ("Start call", "You let people in from the lobby."),
        (false, false) => ("Join now", "The host lets you in."),
    };
    let button = Button::primary(label)
        .hint(hint)
        .size(Size::Screen)
        .enabled(!app.name.trim().is_empty())
        .wide();
    button.show(ui).clicked()
}

/// What this is: a new call, someone else's, the demo, or the meeting it was started from.
fn title(app: &VeilApp, ui: &mut Ui, host: bool) {
    let meeting = app
        .calendar_view
        .pending_call
        .and_then(|(id, _)| app.calendar.get(id));
    let mut note = None;
    let start = text::Place::Start;
    if let Some(event) = meeting {
        preview::one_line_at(ui, &event.title, Type::Screen, TEXT, Role::Heading, start);
        if host {
            let people = crate::calendar::people(event).join(", ");
            note = Some(if people.is_empty() {
                crate::i18n::tr("You host").to_owned()
            } else {
                trf("You host · {people}", &[("people", &people)])
            });
        }
    } else {
        let title = match (app.demo, host) {
            (true, _) => "Demo call",
            (false, true) => "New call",
            (false, false) => "Join a call",
        };
        text::heading(ui, title, Type::Screen);
        if app.demo {
            note = Some(crate::i18n::tr("Other people are simulated.").to_owned());
        }
    }
    if let Some(note) = note {
        ui.add_space(S1);
        preview::one_line_at(ui, &note, Type::Small, MUTED, Role::Label, start);
    }
    ui.add_space(S4);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The effects with blur off, about as high as they are drawn.
    const EFFECTS: f32 = 150.0;

    #[test]
    fn the_picture_takes_what_the_column_leaves() {
        let space = vec2(1232.0, 740.0);
        let picture = beside(space, EFFECTS);
        assert_eq!(picture.x + S8 + side_width(space), space.x);
        assert!((picture.x / picture.y - 16.0 / 9.0).abs() < 0.01);
    }

    #[test]
    fn a_low_window_shrinks_the_picture_and_keeps_the_effects_under_it() {
        let space = vec2(1800.0, 560.0);
        let picture = beside(space, EFFECTS);
        assert!((picture.y + S5 + EFFECTS - space.y).abs() < 0.5);
        // Many imported looks do not take the picture's place.
        let many = beside(space, 900.0);
        assert!(many.y > space.y * 0.5, "{many:?}");
    }

    #[test]
    fn a_very_large_window_gets_the_largest_picture() {
        assert_eq!(beside(vec2(3800.0, 2000.0), EFFECTS).x, MAX_PREVIEW_W);
    }

    #[test]
    fn a_narrow_or_low_window_is_one_column() {
        assert!(is_wide(vec2(832.0, 528.0)), "the smallest window");
        assert!(!is_wide(vec2(600.0, 900.0)));
        assert!(!is_wide(vec2(1200.0, 400.0)));
    }
}
