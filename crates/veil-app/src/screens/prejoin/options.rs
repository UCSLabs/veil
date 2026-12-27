//! The settings before a call that are not a device's: how your picture is shown, how much data
//! the call uses, and for a host whether it goes on without them. The desktop shows them on the page ([`settings`]); the phone puts
//! [`data_use`] and [`mirror`] in its sheets.

use eframe::egui::{Rect, Sense, Stroke, Ui, UiBuilder, vec2};

use crate::app::VeilApp;
use crate::data_use::DataUse;
use crate::parts::layout::{Lane, column, rtl};
use crate::parts::row::{Row, group};
use crate::parts::switch::segmented;
use crate::parts::text;
use crate::screens::effects;
use crate::theme::{LINE, S1, S5, TEXT, Type};

/// The least height of the Data use row, as the row under it.
const ROW: f32 = 52.0;
const CHOICES: f32 = 208.0;

/// The settings as one block. `host` adds what only a host chooses.
pub fn settings(app: &mut VeilApp, ui: &mut Ui, host: bool) {
    group(ui, |ui| {
        mirror(app, ui);
        effects::framing(app, ui);
        let label = text::line(ui, crate::i18n::tr("Data use"), Type::Body, f32::INFINITY);
        let height = ROW.max(label.size().y + S5);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        // The hairline of the rows round it (`parts::row`).
        let mut line = Lane::new(rect, 0.0);
        line.start(S5);
        let along = line.rest().x_range();
        ui.painter()
            .hline(along, rect.top(), Stroke::new(1.0, LINE));
        let mut lane = Lane::new(rect, 0.0);
        lane.end(S1 * 2.0);
        let choices = lane.end(CHOICES);
        lane.start(S5);
        text::paint(ui, lane.rest(), label, text::Place::Start, TEXT);
        let choices = Rect::from_center_size(choices.center(), vec2(CHOICES, height - S1 * 4.0));
        let build = UiBuilder::new().max_rect(choices).layout(column(rtl()));
        data_use(app, &mut ui.new_child(build));
        if host && !app.demo {
            Row::new("Keep going if I leave")
                .hint(crate::handover_ui::PERSISTENT_TIP)
                .switch(ui, &mut app.persistent_call);
        }
    });
}

/// Data use as three short options. Resting the pointer on one explains it.
pub fn data_use(app: &mut VeilApp, ui: &mut Ui) {
    let current = app.data_use.get();
    let all = DataUse::ALL;
    let mut chosen = all.iter().position(|one| *one == current).unwrap_or(0);
    let shown = ui.scope(|ui| segmented(ui, "Data use", &["Auto", "Saver", "Audio"], &mut chosen));
    if shown.inner {
        app.set_data_use(all[chosen]);
    }
    let rect = shown.response.rect;
    let over = ui.interact(rect, ui.scope_id().with("data-use-help"), Sense::hover());
    if let Some(at) = over.hover_pos() {
        let along = ((at.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 0.999);
        let along = if rtl() { 0.999 - along } else { along };
        let option = all[(along * all.len() as f32) as usize];
        crate::i18n::hover_text(over, crate::i18n::tr(option.help()));
    }
}

/// The switch that flips your camera left to right.
pub fn mirror(app: &VeilApp, ui: &mut Ui) {
    let mut mirrored = app.media.mirror();
    if Row::new("Mirror my camera")
        .hint(effects::MIRROR_HINT)
        .switch(ui, &mut mirrored)
        .changed()
    {
        app.media.set_mirror(mirrored);
    }
}
