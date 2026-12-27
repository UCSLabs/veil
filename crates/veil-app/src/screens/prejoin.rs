//! Before joining, on the desktop: see yourself, choose whether to come in muted or with the
//! camera off, then join. The preview is the screen (`prejoin/preview.rs`): the microphone and
//! camera sit on it, with one quiet line of devices, your name, and the one main button under
//! it. Everything else is under Options (`prejoin/options.rs`). A host is asked once about the
//! router (`prejoin/router.rs`), and told above the button when the firewall would block guests
//! (`firewall_note.rs`).
//!
//! Invariants:
//! - The preview gives up height so that everything under it stays in the window; below the
//!   smallest preview the page scrolls.
//! - Options is the only pop-up, so nothing opens from inside another.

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
use crate::parts::button::{Button, Size, centred_link};
use crate::parts::field::Field;
use crate::parts::layout::{across, column, rtl};
use crate::parts::page;
use crate::parts::text;
use crate::screens::firewall_note;
use crate::theme::{self, MUTED, S1, S3, S4, S5, S6, S8, S12, TEXT, Type};
use preview::Devices;

const MIN_PREVIEW_W: f32 = 320.0;
const MAX_PREVIEW_W: f32 = 1200.0;
/// The most of the page's height, under the way back, that the preview takes.
const PREVIEW_SHARE: f32 = 0.49;
/// Everything but the preview, until it has been measured.
const REST: f32 = 300.0;
/// The host's rows, for the router and the firewall, are wider than the column, so the words
/// and buttons fit on one line.
const HOST_W: f32 = 480.0;
/// The side of the microphone and camera buttons (`icon_button::Place::Bar`).
const DEVICE: f32 = 46.0;

/// The preview's width in `space`, where everything else takes `rest` of the height: as large
/// as fits, kept 16:9, and never wider than the window.
fn preview_width(space: Vec2, rest: f32) -> f32 {
    let height = (space.y - rest).min(space.y * PREVIEW_SHARE);
    space
        .x
        .min(height * 16.0 / 9.0)
        .clamp(MIN_PREVIEW_W, MAX_PREVIEW_W)
        .min(space.x)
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
    let window = ui.max_rect().height();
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
                let space = ui.available_size();
                ScrollArea::vertical()
                    .id_salt("prejoin-page")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // What is under the preview changes with the notes and the text size,
                        // so it is measured and used in the next frame.
                        let key = Id::unique("prejoin-rest");
                        let last: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(REST);
                        let width = preview_width(space, last + S5);
                        let height = (width * 9.0 / 16.0).max(
                            preview::least_height(ui, devices, width) + DEVICE + preview::FOOT,
                        );
                        // A little above the middle of the window, beside the way back.
                        let above = page::top_space(window, last + height) * 0.8;
                        ui.add_space((above - (window - space.y - S4)).max(S1));
                        let top = ui.cursor().top();
                        middle(ui, width, |ui| {
                            contents(app, ui, host, vec2(width, height), devices, firewall);
                        });
                        let rest = ui.cursor().top() - top - height;
                        ui.add_space(S4);
                        if (rest - last).abs() > 0.5 {
                            ui.ctx().data_mut(|d| d.insert_temp(key, rest));
                            ui.ctx().request_repaint();
                        }
                    });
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

/// A column `width` wide in the middle of this one.
fn middle<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let all = ui.available_rect_before_wrap();
    let width = width.min(all.width());
    let at = pos2(all.center().x - width / 2.0, all.top());
    let rect = Rect::from_min_size(at, vec2(width, all.height()));
    let build = UiBuilder::new().max_rect(rect).layout(column(rtl()));
    ui.scope_builder(build, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui)
    })
    .inner
}

fn contents(
    app: &mut VeilApp,
    ui: &mut Ui,
    host: bool,
    size: Vec2,
    devices: &Devices,
    firewall: Option<&(State, Option<Profile>)>,
) {
    title(app, ui, host);
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let card = preview::card(app, ui, area, devices, DEVICE + preview::FOOT - S4);
    let both = vec2(2.0 * DEVICE + preview::APART, DEVICE);
    let at = pos2(
        card.center().x,
        card.bottom() - preview::FOOT - DEVICE / 2.0,
    );
    let build = UiBuilder::new()
        .max_rect(Rect::from_center_size(at, both))
        .layout(across(rtl()));
    let mut over = ui.new_child(build);
    over.spacing_mut().item_spacing.x = preview::APART;
    preview::mic_button(app, &mut over, devices);
    preview::camera_button(app, &mut over, devices);
    ui.add_space(S5);
    devices.line(app, ui);
    ui.add_space(S6);

    let nameless = app.name.trim().is_empty();
    middle(ui, page::COLUMN, |ui| {
        Field::new(&mut app.name, "Your name")
            .hint("How others see you")
            .limit(veil_call::app_msg::MAX_NAME_CHARS)
            .error(nameless.then_some("Enter your name first."))
            .show(ui);
    });
    if host && !app.demo && router::asks(app) {
        // Above the firewall, so the warning stays next to the button.
        ui.add_space(S3);
        middle(ui, HOST_W, |ui| router::question(app, ui));
    }
    firewall_slot(app, ui, firewall);
    let (joining, link) = middle(ui, page::COLUMN, |ui| {
        let (label, hint) = match (app.demo, host) {
            (true, true) => ("Start call", ""),
            (true, false) => ("Join now", ""),
            (false, true) => ("Start call", "You let people in from the lobby."),
            (false, false) => ("Join now", "The host lets you in."),
        };
        let button = Button::primary(label)
            .hint(hint)
            .size(Size::Screen)
            .enabled(!nameless)
            .wide();
        let joining = button.show(ui).clicked();
        ui.add_space(S3);
        (joining, centred_link(ui, "Options"))
    });
    options::menu(app, ui, &link, host);
    if joining {
        preview::join(app, host, devices);
    }
}

/// What this is: a new call, someone else's, the demo, or the meeting it was started from.
fn title(app: &VeilApp, ui: &mut Ui, host: bool) {
    let meeting = app
        .calendar_view
        .pending_call
        .and_then(|(id, _)| app.calendar.get(id));
    let mut note = None;
    if let Some(event) = meeting {
        preview::one_line(ui, &event.title, Type::Screen, TEXT, Role::Heading);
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
        text::centred_heading(ui, title, Type::Screen);
        if app.demo {
            note = Some(crate::i18n::tr("Other people are simulated.").to_owned());
        }
    }
    if let Some(note) = note {
        preview::one_line(ui, &note, Type::Small, MUTED, Role::Label);
        ui.add_space(S3);
    } else {
        ui.add_space(S5);
    }
}

/// The space between your name and the main button, with the firewall in it when it matters.
/// One line fits in the usual space, so the button does not move while Veil is checking.
fn firewall_slot(app: &VeilApp, ui: &mut Ui, firewall: Option<&(State, Option<Profile>)>) {
    let top = ui.cursor().top();
    let mut least = S3;
    if let Some((state, profile)) = firewall.filter(|(state, _)| firewall_note::says(state)) {
        ui.add_space(S3);
        middle(ui, HOST_W, |ui| {
            let pressed = firewall_note::note(ui, state, *profile, true);
            firewall_note::act(&app.firewall, pressed, ui.ctx());
        });
        if firewall_note::needs_you(state) {
            least = S8;
        }
    }
    let used = ui.cursor().top() - top;
    ui.add_space((S12 - used).max(least));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reference_window_gets_the_drawn_preview() {
        let width = preview_width(vec2(1232.0, 736.0), REST);
        assert!((width - 640.0).abs() < 2.0, "{width}");
    }

    #[test]
    fn a_large_window_gets_the_largest_preview() {
        assert_eq!(preview_width(vec2(2400.0, 1600.0), REST), MAX_PREVIEW_W);
    }

    #[test]
    fn a_short_window_shrinks_the_preview_to_keep_the_rest_in_view() {
        let space = vec2(1800.0, 560.0);
        let width = preview_width(space, REST);
        assert!(width < space.x);
        assert!(width * 9.0 / 16.0 + REST <= space.y + 0.5);
    }

    #[test]
    fn a_narrow_window_never_gets_a_wider_preview() {
        assert_eq!(preview_width(vec2(300.0, 900.0), REST), 300.0);
        assert_eq!(preview_width(vec2(500.0, 900.0), REST), 500.0);
    }

    #[test]
    fn a_tiny_window_keeps_the_smallest_preview_and_scrolls() {
        assert_eq!(preview_width(vec2(1000.0, 300.0), REST), MIN_PREVIEW_W);
    }
}
