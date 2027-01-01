//! The call bar's menus: Audio and Video (each opened by the arrow beside its button), Effects and
//! Data use. What they hold is in `device_settings.rs` and `effects.rs`, and the buttons are in
//! `controls.rs`. Pre-join, the phone's More sheet (`mobile/more.rs`) and the menu on a person
//! (`person_menu.rs`) use the pieces here.
//!
//! Invariants:
//! - The device lists are read again each time an arrow is clicked, so a headset plugged in
//!   during the call shows up.
//! - A menu never opens a pop-up of its own (see `parts::menu`).
//! - While Auto is saving data, every data use control says so in words.
//! - Escape closes the menu, and gives the keyboard back to its button.

use eframe::egui::{
    self, CornerRadius, Frame, Key, Margin, Popup, Response, Sense, Stroke, Ui, pos2, vec2,
};

use crate::app::VeilApp;
use crate::data_use::DataUse;
use crate::icons::Icon;
use crate::parts::layout::{Lane, bar};
use crate::parts::row::Row;
use crate::parts::switch::{level, segmented};
use crate::parts::{menu, text};
use crate::screens::{call_menus, device_settings, effects};
use crate::theme::{self, MUTED, RAISED, RAISED_HOVER, S1, S3, Type};
use crate::widgets::{ControlState, chevron, control};

/// Width of the arrow beside Mute and Stop video. It joins its button with no gap.
pub const MENU_W: f32 = 22.0;
/// As wide as the same controls in a side panel.
const PANEL_W: f32 = 320.0;
/// Shown under the data use choice while Auto saves data because the connection is slow.
const AUTO_SAVING: &str = "Auto: saving data";

const AUTO_SAVING_HINT: &str = "Your connection is slow, so Veil sends and asks for a smaller \
     picture, as Data saver does. It goes back to the best picture by itself when the \
     connection has been steady for a while.";

/// The arrow beside Mute, and the Audio menu it opens.
pub fn audio(app: &mut VeilApp, ui: &mut Ui) {
    let button = menu_button(ui, "Audio settings", "Microphone, speaker and volume");
    reload_on_open(app, &button);
    open(ui, &button, "Audio settings", PANEL_W, |ui| {
        device_settings::audio_panel(app, ui);
    });
}

/// The arrow beside Stop video, and the Video menu it opens.
pub fn video(app: &mut VeilApp, ui: &mut Ui) {
    let button = menu_button(ui, "Video settings", "Choose a camera");
    reload_on_open(app, &button);
    open(ui, &button, "Video settings", PANEL_W, |ui| {
        device_settings::video_panel(app, ui);
    });
}

/// The Effects button, and what the Effects panel holds in a menu.
pub fn effects(app: &mut VeilApp, ui: &mut Ui) {
    let hint = "Filters, background blur and mirror";
    let button = control(ui, Icon::Effects, "Effects", hint, ControlState::default());
    open(ui, &button, "Effects", PANEL_W, |ui| effects::panel(app, ui));
}

/// The bar's last menu button: Data use today.
pub fn more(app: &mut VeilApp, ui: &mut Ui) {
    let hint = "How much picture and sound Veil sends and asks for";
    let button = control(ui, Icon::Signal, "Data use", hint, ControlState::default());
    open(ui, &button, "Data use", menu::WIDTH, |ui| {
        menu::heading(ui, "Data use");
        data_use(app, ui);
    });
}

/// Shows the menu of `button`. Escape closes it and puts the keyboard back on `button`.
pub(crate) fn open<R>(
    ui: &Ui,
    button: &Response,
    name: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let was_open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(button));
    let shown = menu::menu(ui, button, name, width, |ui| {
        let shown = add(ui);
        follow_keyboard(ui);
        shown
    });
    if was_open && ui.input(|input| input.key_pressed(Key::Escape)) {
        button.request_focus();
    }
    shown
}

/// Scrolls the menu, sheet or panel to what the keyboard has just moved to. Call it after the
/// content.
pub(crate) fn follow_keyboard(ui: &Ui) {
    // A click is not the keyboard, and `read_response` would take the focus it gave to a field.
    if ui.input(|input| input.pointer.any_pressed() || input.pointer.any_click()) {
        return;
    }
    let focused = ui.ctx().memory(|memory| memory.focused());
    if let Some(response) = focused.and_then(|id| ui.ctx().read_response(id))
        && response.layer_id == ui.layer_id()
        && response.gained_focus()
    {
        // A panel shares its layer with the rest of the window: what can be seen outside the
        // panel is not in it.
        let seen = response.interact_rect;
        if seen.is_positive() && !ui.clip_rect().intersects(seen) {
            return;
        }
        ui.scroll_to_rect(response.rect, None);
    }
}

/// Reads the device lists again when the button that shows them is clicked.
/// shortcut: listing runs on the interface thread (as the pre-join screen does when it
/// opens) and can take a moment; move it to a worker if a slow driver makes clicks stutter.
pub(crate) fn reload_on_open(app: &mut VeilApp, button: &Response) {
    if button.clicked() {
        app.devices = crate::devices::DeviceLists::load();
    }
}

/// The switch that mirrors your camera, in the Video panel and the phone's More sheet.
pub(crate) fn mirror(app: &mut VeilApp, ui: &mut Ui) {
    let mut mirrored = app.media.mirror();
    let row = Row::new("Mirror my camera").hint(effects::MIRROR_HINT);
    if row.switch(ui, &mut mirrored).changed() {
        app.media.set_mirror(mirrored);
    }
}

/// Says that Auto is saving data, while it is.
pub(crate) fn saving_line(app: &VeilApp, ui: &mut Ui) {
    if app.data_use.auto_saving() {
        padded(ui, S1, |ui| {
            let line = text::muted(ui, AUTO_SAVING, Type::Small);
            line.on_hover_text(AUTO_SAVING_HINT);
        });
    }
}

/// Auto, Saver or Audio, and a line that says so while Auto is saving data. True when the
/// choice changed.
pub(crate) fn data_use(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let changed = padded(ui, S1, |ui| data_use_choices(app, ui));
    saving_line(app, ui);
    changed
}

/// The three choices alone, for a row that puts [`saving_line`] under itself.
pub(crate) fn data_use_choices(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let current = app.data_use.get();
    let mut index = DataUse::ALL
        .iter()
        .position(|choice| *choice == current)
        .unwrap_or(0);
    let shown = ui.scope(|ui| {
        // In the order of `DataUse::ALL`.
        segmented(ui, "Data use", &["Auto", "Saver", "Audio"], &mut index)
    });
    let mut lane = Lane::new(ui, shown.response.rect, S1);
    let each = lane.rest().width() / DataUse::ALL.len() as f32;
    for choice in DataUse::ALL {
        // Over the option but not in the way of a press: it only adds the tooltip.
        let id = ui.scope_id().with(("data-use-help", choice.label()));
        let over = ui.interact(lane.start(each), id, Sense::hover());
        over.on_hover_text(choice.help());
    }
    if shown.inner {
        app.set_data_use(DataUse::ALL[index]);
    }
    shown.inner
}

/// A volume: a level, after `icon` where nothing beside it says what it is of, with the
/// percentage in the tooltip. True when it moved.
pub(crate) fn volume(
    ui: &mut Ui,
    icon: Option<Icon>,
    name: &str,
    gain: &mut f32,
    max: f32,
    hint: &str,
) -> bool {
    padded(ui, 0.0, |ui| {
        let height = ui.spacing().interact_size.y;
        bar(ui, height, |ui| {
            ui.spacing_mut().item_spacing.x = S3;
            if let Some(icon) = icon {
                let (at, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                icon.paint(ui.painter(), at.center(), 18.0, MUTED);
            }
            let moved = level(ui, name, gain, max);
            let percent = call_menus::percent(*gain);
            let tip = format!("{percent}%\n{}", hint);
            moved.on_hover_text(&tip).changed()
        })
    })
}

/// Content that is not a row: in line with the words of the rows in a menu, and as wide as
/// the groups in a sheet.
pub(crate) fn padded<R>(ui: &mut Ui, above: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let in_menu = ui.stack().contained_in(egui::UiKind::Menu);
    let side = if in_menu { S3 } else { 0.0 };
    Frame::new()
        .inner_margin(Margin::symmetric(side as i8, above as i8))
        .show(ui, add)
        .inner
}

/// The arrow beside a control that opens its device menu: the right half of a split
/// button, joined to the control just drawn (`ControlState::split` leaves no gap after it).
fn menu_button(ui: &mut egui::Ui, label: &str, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(MENU_W, 58.0), Sense::click());
    let response = response.on_hover_text(hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if response.hovered() {
            RAISED_HOVER
        } else {
            RAISED
        };
        let corners = CornerRadius {
            nw: 0,
            sw: 0,
            ne: theme::RADIUS,
            se: theme::RADIUS,
        };
        painter.rect_filled(rect, corners, fill);
        painter.line_segment(
            [
                pos2(rect.left(), rect.top() + 14.0),
                pos2(rect.left(), rect.bottom() - 14.0),
            ],
            Stroke::new(1.0, theme::LINE),
        );
        if response.has_focus() {
            let stroke = Stroke::new(2.0, theme::LINK);
            painter.rect_stroke(rect, corners, stroke, egui::StrokeKind::Inside);
        }
        // An upward chevron, centred on the divider: the menu opens above the bar.
        chevron(painter, rect.center(), true, theme::MUTED);
    }
    response
}
