//! The settings before a call that are not a device's: how your picture is shown, how much data
//! the call uses, and for a host whether it goes on without them. The desktop shows them on the page; the phone puts its own in
//! sheets. Both use the controls of the call's menus (`screens/bar_menus.rs`).

use eframe::egui::{Frame, Margin, Rect, Sense, Stroke, Ui, UiBuilder, vec2};

use crate::app::VeilApp;
use crate::parts::layout::{Lane, column, rtl};
use crate::parts::row::{Row, group};
use crate::parts::text;
use crate::screens::{bar_menus, effects};
use crate::theme::{LINE, S1, S5, TEXT, Type};

/// The least height of the Data use row, as the row under it.
const ROW: f32 = 52.0;
const CHOICES: f32 = 208.0;

/// The settings as one block. `host` adds what only a host chooses.
pub fn settings(app: &mut VeilApp, ui: &mut Ui, host: bool) {
    group(ui, |ui| {
        bar_menus::mirror(app, ui);
        effects::framing(app, ui);
        let label = text::line(ui, "Data use", Type::Body, f32::INFINITY);
        let height = ROW.max(label.size().y + S5);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // The hairline of the rows round it (`parts::row`).
        let mut line = Lane::new(ui, rect, 0.0);
        line.start(S5);
        let along = line.rest().x_range();
        ui.painter()
            .hline(along, rect.top(), Stroke::new(1.0, LINE));
        let mut lane = Lane::new(ui, rect, 0.0);
        lane.end(S1 * 2.0);
        let choices = lane.end(CHOICES);
        lane.start(S5);
        text::paint(ui, lane.rest(), label, text::Place::Start, TEXT);
        let choices = Rect::from_center_size(choices.center(), vec2(CHOICES, height - S1 * 4.0));
        let build = UiBuilder::new().max_rect(choices).layout(column(rtl(ui)));
        bar_menus::data_use_choices(app, &mut ui.new_child(build));
        if app.data_use.auto_saving() {
            let margin = Margin::symmetric(S5 as i8, 0);
            Frame::new()
                .inner_margin(margin)
                .show(ui, |ui| bar_menus::saving_line(app, ui));
        }
        if host && !app.demo {
            Row::new("Keep going if I leave")
                .hint(crate::handover_ui::PERSISTENT_TIP)
                .switch(ui, &mut app.persistent_call);
        }
    });
}
