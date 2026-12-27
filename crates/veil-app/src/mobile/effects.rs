//! The phone layout's effects: Filter or imported LUT, Import, Background blur and the
//! strength of each, on the pre-join page.
//!
//! Purpose: the same choices as the desktop Effects menu (`screens/effects.rs`), one list each,
//! with the phone's large touch targets. Choices made here stay on for the call.
//!
//! Invariants:
//! - Each list is a single pop-up on the page, never one inside another.
//! - Removing a LUT is offered only for the one in use, so a tap in a long list cannot
//!   remove the wrong one.

use eframe::egui::{Response, Sense, Ui, UiBuilder, vec2};
use veil_media::{Blur, Filter};

use crate::app::VeilApp;
use crate::i18n::{tr, trf};
use crate::parts::button::{Button, Size};
use crate::parts::layout::{Lane, across, form, rtl};
use crate::parts::menu;
use crate::parts::row::Row;
use crate::parts::text::{self, Place};
use crate::screens::effects as fx;
use crate::theme::{S3, TEXT, Type};

/// A titled row with a button, showing `value`, that opens a menu of `draw`.
fn menu_row(ui: &mut Ui, title: &str, value: &str, draw: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let each = (width - S3) / 2.0;
    let words = text::wrapped(ui, tr(title), Type::Body, each);
    let height = form(ui.ctx()).target().max(words.size().y);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let mut lane = Lane::new(rect, 0.0);
    text::paint(ui, lane.start(each), words, Place::Start, TEXT);
    let layout = across(rtl());
    let mut end = ui.new_child(UiBuilder::new().max_rect(lane.end(each)).layout(layout));
    let button = Button::secondary(value)
        .size(Size::Compact)
        .width(each)
        .show(&mut end);
    menu::menu(ui, &button, title, menu::WIDTH, draw);
}

/// Closes the menu once something in it is chosen.
fn chosen(ui: &Ui, row: &Response) -> bool {
    if row.clicked() {
        ui.close();
    }
    row.clicked()
}

/// Filter or LUT, its strength, Background blur and its strength.
pub fn section(app: &VeilApp, ui: &mut Ui) {
    let lut = app.media.lut().map(|look| look.name);
    let filter = app.media.filter();
    menu_row(ui, "Filter", &fx::look_label(&app.media), |ui| {
        for f in Filter::ALL {
            let on = lut.is_none() && f == filter;
            let row = Row::new(fx::filter_label(f)).tick(ui, on);
            if chosen(ui, &row) && !on {
                app.media.set_filter(f);
            }
        }
        for name in app.luts.names() {
            let on = lut.as_deref() == Some(name.as_str());
            let row = Row::named(&name).tick(ui, on);
            if chosen(ui, &row) && !on {
                fx::choose_lut(app, &name);
            }
        }
        menu::separator(ui);
        let row = Row::new("Import LUT…").action(ui);
        if chosen(ui, &row) {
            fx::start_import(&app.luts);
        }
        if let Some(name) = &lut {
            let remove = trf("Remove {name}", &[("name", name)]);
            let row = Row::named(&remove).danger(ui);
            if chosen(ui, &row) {
                app.media.set_lut(None);
                app.luts.remove(name);
            }
        }
    });
    fx::notice(ui, &app.luts);
    if let Some(p) = fx::strength(
        ui,
        "look strength",
        app.media.look_strength(),
        fx::LOOK_STRENGTH_HINT,
    ) {
        app.media.set_look_strength(p);
    }
    let blur = app.media.blur();
    menu_row(ui, "Background blur", tr(fx::blur_label(blur)), |ui| {
        for b in Blur::ALL {
            let row = Row::new(fx::blur_label(b)).tick(ui, b == blur);
            if chosen(ui, &row) && b != blur {
                app.media.set_blur(b);
            }
        }
    });
    if blur != Blur::Off
        && let Some(p) = fx::strength(
            ui,
            "blur strength",
            app.media.blur_strength(),
            fx::BLUR_STRENGTH_HINT,
        )
    {
        app.media.set_blur_strength(p);
    }
    fx::blur_notice(ui, &app.media);
}
