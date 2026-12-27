//! Asked once, before the first call you host: may Veil open a port on your router?
//!
//! Invariants:
//! - The port stays closed until the answer is yes. Either answer is saved, so it is not asked
//!   again, and can be changed in Settings > Connection.
//! - Never asked when calls stay on the local network: it would change nothing.

use eframe::egui::{Rect, Role, Sense, Ui, UiBuilder, WidgetInfo, vec2};

use crate::app::VeilApp;
use crate::parts::button::{Button, Size};
use crate::parts::layout::{Lane, across, form, rtl};
use crate::parts::text::{self, Place};
use crate::screens::connection::ROUTER_HELP;
use crate::theme::{MUTED, S2, S4, Type};

const QUESTION: &str = "Open a port on your router?";
const LATER_HINT: &str = "Change it any time in Settings > Connection.";

/// Whether there is still something to ask.
pub fn asks(app: &VeilApp) -> bool {
    !(app.connection.saved.asked_open_port || app.connection.saved.local_only)
}

/// The question and its two answers: one quiet row where it fits, otherwise two.
pub fn question(app: &mut VeilApp, ui: &mut Ui) {
    let words = text::wrapped(
        ui,
        crate::i18n::tr(QUESTION),
        Type::Secondary,
        f32::INFINITY,
    );
    let button = |label| {
        let label = text::wrapped(ui, crate::i18n::tr(label), Type::Button, f32::INFINITY);
        (label.size().x + 2.0 * S4).ceil()
    };
    let answers = button("Allow") + S2 + button("Not now");
    let height = form(ui.ctx()).pick(36.0, 44.0);
    let answer = if words.size().x + S4 + answers <= ui.available_width() {
        let size = vec2(ui.available_width(), height.max(words.size().y));
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut lane = Lane::new(row, 0.0);
        let end = lane.end(answers);
        let said = ui.interact(lane.rest(), ui.scope_id().with(QUESTION), Sense::hover());
        said.widget_info(|| WidgetInfo::labeled(Role::Label, true, crate::i18n::tr(QUESTION)));
        text::paint(ui, lane.rest(), words, Place::Start, MUTED);
        crate::i18n::hover_text(said, crate::i18n::tr(ROUTER_HELP));
        both(ui, end)
    } else {
        let said = text::centred(ui, QUESTION, Type::Secondary, MUTED);
        crate::i18n::hover_text(said, crate::i18n::tr(ROUTER_HELP));
        ui.add_space(S2);
        let width = answers.min(ui.available_width());
        let size = vec2(ui.available_width(), height);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        both(
            ui,
            Rect::from_center_size(row.center(), vec2(width, height)),
        )
    };
    if let Some(yes) = answer {
        save(app, yes);
    }
}

fn both(ui: &mut Ui, place: Rect) -> Option<bool> {
    let build = UiBuilder::new().max_rect(place).layout(across(rtl()));
    let mut ui = ui.new_child(build);
    ui.spacing_mut().item_spacing.x = S2;
    let mut answer = None;
    for (label, hint, yes) in [("Allow", ROUTER_HELP, true), ("Not now", LATER_HINT, false)] {
        let button = Button::secondary(label).hint(hint).size(Size::Compact);
        if button.show(&mut ui).clicked() {
            answer = Some(yes);
        }
    }
    answer
}

fn save(app: &mut VeilApp, yes: bool) {
    let mut settings = app.connection.saved.clone();
    settings.open_port = yes;
    settings.asked_open_port = true;
    if let Err(problems) = app.connection.save(settings.clone()) {
        // A hand-edited file with a bad field: keep the answer for this run anyway.
        crate::note!("router choice not saved: {problems:?}");
        app.connection.saved = settings;
    }
}
