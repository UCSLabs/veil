//! What the call bar's Audio and Video arrows, Effects and More open. More is a small menu. The
//! others have a panel at the side (`device_settings.rs`, `effects.rs`), so the stage moves over
//! and nothing covers the people in the call. The bar's buttons are in `controls.rs`. The phone's
//! More sheet (`mobile/more.rs`) and the menu on a person (`person_menu.rs`) use the pieces here.
//!
//! Invariants:
//! - The device lists are read again each time an arrow is clicked, so a headset plugged in
//!   during the call shows up.
//! - A menu never opens a pop-up of its own (see `parts::menu`).
//! - While Auto is saving data, every data use control says so in words.
//! - Escape closes the menu or the panel, and gives the keyboard back to its button.

use eframe::egui::{
    self, Frame, Key, Margin, Popup, Response, Sense, Stroke, Ui,
};
use eframe::egui::vec2;

use crate::app::VeilApp;
use crate::data_use::DataUse;
use crate::icons::Icon;
use crate::parts::icon_button::{self, IconButton, Place};
use crate::parts::layout::{Lane, bar, fill_for, focus_ring, paint_chevron, rtl};
use crate::parts::row::Row;
use crate::parts::switch::{level, segmented};
use crate::parts::{menu, text};
use crate::screens::call::{CallView, View, toggle};
use crate::screens::panels::Panel;
use crate::screens::{call_menus, effects};
use crate::shortcuts;
use crate::theme::{self, MUTED, RAISED, RAISED_HOVER, S1, S3, Type};

/// Width of the arrow beside Mute and Stop video. It joins its button with no gap.
const ARROW_W: f32 = 22.0;
/// Shown under the data use choice while Auto saves data because the connection is slow.
const AUTO_SAVING: &str = "Auto: saving data";

const AUTO_SAVING_HINT: &str = "Your connection is slow, so Veil sends and asks for a smaller \
     picture, as Data saver does. It goes back to the best picture by itself when the \
     connection has been steady for a while.";

/// The arrow beside Mute, which opens the Audio panel.
pub fn audio(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) {
    let (label, hint) = ("Audio settings", "Microphone, speaker and volume");
    let button = arrow(ui, label, hint, view.panel == Some(Panel::Audio));
    reload_on_open(app, &button);
    opens(view, ui, &button, Panel::Audio);
}

/// The arrow beside Stop video, which opens the Video panel.
pub fn video(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) {
    let (label, hint) = ("Video settings", "Choose a camera");
    let button = arrow(ui, label, hint, view.panel == Some(Panel::Video));
    reload_on_open(app, &button);
    opens(view, ui, &button, Panel::Video);
}

/// The bar's Effects button, which opens the Effects panel.
pub fn effects(view: &mut CallView, ui: &mut Ui) {
    let button = IconButton::new(Icon::Effects, "Effects")
        .hint("Filters, background blur and mirror")
        .place(Place::Bar)
        .selected(view.panel == Some(Panel::Effects))
        .show(ui);
    opens(view, ui, &button, Panel::Effects);
}

/// `button` opens and closes `panel`. Escape closes it too, and puts the keyboard back on
/// `button`, unless a menu or a dialog is open: that takes the key first.
fn opens(view: &mut CallView, ui: &Ui, button: &Response, panel: Panel) {
    let busy = Popup::is_any_open(ui.ctx()) || ui.ctx().memory(|m| m.top_modal_layer()).is_some();
    if button.clicked() {
        view.panel = toggle(view.panel, panel);
    } else if view.panel == Some(panel)
        && !busy
        && ui.input(|input| input.key_pressed(Key::Escape))
    {
        view.panel = None;
        button.request_focus();
    }
}

/// The bar's More button in a call, whose menu also changes the layout.
pub fn more_in_call(view: &mut CallView, app: &mut VeilApp, ui: &mut Ui) {
    more_button(app, view, ui);
}

fn more_button(app: &mut VeilApp, view: &mut CallView, ui: &mut Ui) {
    let button = IconButton::new(Icon::More, "More")
        .place(Place::Bar)
        .show(ui);
    open(ui, &button, "More", menu::WIDTH, |ui| {
        menu::heading(ui, "Data use");
        data_use(app, ui);
        menu::heading(ui, "Layout");
        layout(view, ui);
        menu::separator(ui);
        let tip = shortcuts::label(
            ui.ctx(),
            crate::i18n::tr("Call stats: delay, loss, bit rate"),
            &shortcuts::STATS,
        );
        Row::new("Call stats")
            .hint(&tip)
            .switch(ui, &mut view.stats);
        if Row::new("Connection report").nav(ui).clicked() {
            app.diagnostics.open();
            ui.close();
        }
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

/// The data use choices with their full names, for a menu that has only them. True when one
/// was picked.
pub(crate) fn data_use_list(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let current = app.data_use.get();
    let mut picked = false;
    for choice in DataUse::ALL {
        let row = Row::new(choice.label()).hint(choice.help());
        if row.tick(ui, choice == current).clicked() {
            app.set_data_use(choice);
            picked = true;
        }
    }
    saving_line(app, ui);
    picked
}

/// Says that Auto is saving data, while it is.
fn saving_line(app: &VeilApp, ui: &mut Ui) {
    if app.data_use.auto_saving() {
        padded(ui, S1, |ui| {
            let line = text::muted(ui, AUTO_SAVING, Type::Small);
            crate::i18n::hover_text(line, crate::i18n::tr(AUTO_SAVING_HINT));
        });
    }
}

/// Auto, Saver or Audio, and a line that says so while Auto is saving data. True when the
/// choice changed.
pub(crate) fn data_use(app: &mut VeilApp, ui: &mut Ui) -> bool {
    let current = app.data_use.get();
    let mut index = DataUse::ALL
        .iter()
        .position(|choice| *choice == current)
        .unwrap_or(0);
    let shown = padded(ui, S1, |ui| {
        let shown = ui.scope(|ui| {
            // In the order of `DataUse::ALL`.
            segmented(ui, "Data use", &["Auto", "Saver", "Audio"], &mut index)
        });
        let mut lane = Lane::new(shown.response.rect, S1);
        let each = lane.rest().width() / DataUse::ALL.len() as f32;
        for choice in DataUse::ALL {
            // Over the option but not in the way of a press: it only adds the tooltip.
            let id = ui.scope_id().with(("data-use-help", choice.label()));
            let over = ui.interact(lane.start(each), id, Sense::hover());
            crate::i18n::hover_text(over, crate::i18n::tr(choice.help()));
        }
        shown.inner
    });
    saving_line(app, ui);
    if shown {
        app.set_data_use(DataUse::ALL[index]);
    }
    shown
}

/// Everyone at once, or the person speaking large. True when the choice changed.
pub(crate) fn layout(view: &mut CallView, ui: &mut Ui) -> bool {
    const VIEWS: [View; 2] = [View::Group, View::Focus];
    let mut index = usize::from(view.view == View::Focus);
    let changed = padded(ui, S1, |ui| {
        segmented(ui, "Layout", &["Group", "Focus"], &mut index)
    });
    if changed {
        view.view = VIEWS[index];
    }
    changed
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
            let tip = format!("{percent}%\n{}", crate::i18n::tr(hint));
            crate::i18n::hover_text(moved, &tip).changed()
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

/// The arrow beside a control, which opens its panel: the trailing half of a pair, the same
/// height as the button it joins ([`IconButton::joined`]). It points to the side the panel is on.
fn arrow(ui: &mut Ui, label: &str, hint: &str, open: bool) -> Response {
    let height = icon_button::side(ui.ctx(), Place::Bar);
    let (rect, response) = ui.allocate_exact_size(vec2(ARROW_W, height), Sense::click());
    let response = crate::i18n::hover_text(response, crate::i18n::tr(hint));
    let label = crate::i18n::tr(label);
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, label));
    if ui.is_rect_visible(rect) {
        let rest = if open { RAISED_HOVER } else { RAISED };
        let fill = fill_for(&response, rest, RAISED_HOVER, theme::RAISED_PRESSED);
        let painter = ui.painter();
        painter.rect_filled(rect, icon_button::joined_corners(false), fill);
        let edge = if rtl() { rect.right() } else { rect.left() };
        let line = rect.shrink2(vec2(0.0, 12.0)).y_range();
        painter.vline(edge, line, Stroke::new(1.0, theme::LINE));
        let ink = if open { theme::LINK } else { MUTED };
        paint_chevron(ui, rect.center(), false, ink);
        focus_ring(ui, &response, rect, theme::R_SM);
    }
    response
}
