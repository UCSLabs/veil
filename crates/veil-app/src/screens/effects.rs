//! The effects controls shared by the call bar's Effects menu, the pre-join screen and the
//! phone layout: the colour look (built-in Filters and imported LUTs), importing and removing
//! a LUT, and a Strength slider for the look and for Background blur.
//!
//! Purpose: one place decides how a LUT is imported ([`start_import`], [`take_imports`]) and
//! how strength is shown, so every screen behaves the same. See ADR 0008.
//!
//! Invariants:
//! - Importing never blocks the window: the system chooser runs on its own thread (or, on
//!   macOS, as a panel queued on the main thread) and [`take_imports`] collects the result.
//! - A refused file leaves the current look as it was and shows the reason in the menu.
//! - Nothing here opens a pop-up inside the call menu (see `call_menus.rs`).

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Rect, Role, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, pos2, vec2,
};
use veil_media::effects::FULL;
use veil_media::lut::MAX_FILE;
use veil_media::pick::{self, Outcome};
use veil_media::{Blur, Filter};

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::luts::Library;
use crate::media::LocalMedia;
use crate::screens::{bar_menus, call_menus};
use crate::screens::swatches::{self, Action, Paint, Swatch};
use crate::theme::{self, ACCENT, MUTED, RAISED, RAISED_HOVER, TEXT};
use crate::widgets::{ControlState, control};

/// Tooltip for the look's strength.
pub const LOOK_STRENGTH_HINT: &str =
    "How strongly the filter or LUT is applied. 0% is your normal picture.";
/// Tooltip for blur's strength.
pub const BLUR_STRENGTH_HINT: &str =
    "How much of the blurred background replaces the real one. 0% is no blur.";
const IMPORT_HINT: &str =
    "Add a colour look from a .cube LUT file. Veil keeps its own copy on this device.";

/// The LUT import's name in `veil_media::pick`, so it never takes another page's file.
const PICK_OWNER: pick::Owner = "luts";

/// Shown wherever mirroring can be turned on or off.
pub const MIRROR_HINT: &str =
    "Flips your camera left to right, for you and everyone in the call. Your choice is remembered.";

/// Shown wherever face framing can be turned on or off.
pub const FRAMING_HINT: &str = "Keeps faces in view when a tile crops a picture to fill it.      Faces are found on this device and nothing is sent. Off keeps every crop centred.";

/// The bar's Effects button and the menu it opens.
pub fn button(app: &mut VeilApp, ui: &mut Ui) {
    let effects = control(
        ui,
        Icon::Effects,
        crate::i18n::tr("Effects"),
        crate::i18n::tr("Filters, background blur and mirror"),
        ControlState::default(),
    );
    bar_menus::menu(&effects, |ui| effects_menu(app, ui));
}

fn effects_menu(app: &mut VeilApp, ui: &mut Ui) {
    call_menus::section(ui, Icon::Effects, crate::i18n::tr("Background blur"));
    blur_menu(app, ui);
    call_menus::divider(ui);
    call_menus::section(ui, Icon::Effects, crate::i18n::tr("Filter"));
    look_menu(app, ui);
    call_menus::divider(ui);
    let mirrored = app.media.mirror();
    let mirror = call_menus::toggle_button(
        ui,
        Icon::Mirror,
        crate::i18n::tr("Mirror my camera"),
        mirrored,
    );
    if crate::i18n::hover_text(mirror, crate::i18n::tr(MIRROR_HINT)).clicked() {
        app.media.set_mirror(!mirrored);
    }
    ui.add_space(4.0);
    let framing = app.framing.enabled();
    let button =
        call_menus::toggle_button(ui, Icon::People, crate::i18n::tr("Face framing"), framing);
    if crate::i18n::hover_text(button, crate::i18n::tr(FRAMING_HINT)).clicked() {
        app.framing.set_enabled(!framing);
    }
}

/// Opens the system's file chooser for a `.cube` file. Does nothing if one is open.
pub fn start_import(luts: &Library) {
    luts.clear_notice();
    pick::start(
        PICK_OWNER,
        "Import a LUT",
        "LUT (.cube)",
        "*.cube",
        MAX_FILE,
    );
}

/// Called once a frame: imports a file the chooser returned or one dropped on the window,
/// and uses it as the look.
pub fn take_imports(app: &VeilApp, ctx: &egui::Context) {
    let dropped = ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .find(|p| {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("cube"))
            })
    });
    let outcome = match dropped {
        Some(path) => Some(match pick::read_capped(&path, MAX_FILE) {
            Ok(picked) => Outcome::Picked(picked),
            Err(why) => Outcome::Failed(why),
        }),
        None => pick::poll(PICK_OWNER),
    };
    match outcome {
        Some(Outcome::Picked(picked)) => {
            if let Ok(look) = app.luts.import(&picked) {
                app.media.set_lut(Some(look));
            }
            ctx.request_repaint();
        }
        Some(Outcome::Failed(why)) => {
            app.luts.set_notice(why);
            ctx.request_repaint();
        }
        Some(Outcome::Cancelled | Outcome::SavePath(_)) => {}
        // Android reports back by polling, so look again shortly while a chooser is open.
        None if cfg!(target_os = "android") => {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        None => {}
    }
}

/// Chooses the LUT called `name`, or shows why it no longer loads.
pub fn choose_lut(app: &VeilApp, name: &str) {
    if let Some(look) = app.luts.load(name) {
        app.media.set_lut(Some(look));
    }
}

/// The name of the look in use, for a drop-down's closed state.
pub fn look_label(media: &LocalMedia) -> String {
    match media.lut() {
        Some(look) => look.name,
        None => crate::i18n::tr(filter_label(media.filter())).to_string(),
    }
}

pub fn filter_label(filter: Filter) -> &'static str {
    match filter {
        Filter::None => "None",
        Filter::Warm => "Warm",
        Filter::Cool => "Cool",
        Filter::BlackWhite => "Black & white",
        Filter::Bright => "Bright",
    }
}

pub fn blur_label(blur: Blur) -> &'static str {
    match blur {
        Blur::Off => "Off",
        Blur::Light => "Light",
        Blur::Strong => "Strong",
    }
}

/// A Strength row: the word, a 0 to 100% slider and the value. Returns the new percent when
/// it moved.
pub fn strength(ui: &mut Ui, id: &str, percent: u8, hint: &str) -> Option<u8> {
    let mut changed = None;
    let rtl = crate::i18n::is_rtl();
    let label_text = crate::i18n::tr("Strength");
    let hint_text = crate::i18n::tr(hint);
    ui.push_id(id, |ui| {
        crate::i18n::row(ui, egui::Align::Center, |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let (label, _) = ui.allocate_exact_size(vec2(58.0, 24.0), Sense::hover());
            crate::i18n::paint_visual_text(
                ui.painter(),
                if rtl {
                    label.right_center()
                } else {
                    label.left_center()
                },
                if rtl {
                    Align2::RIGHT_CENTER
                } else {
                    Align2::LEFT_CENTER
                },
                label_text,
                FontId::proportional(12.5),
                MUTED,
            );
            let mut value = f32::from(percent) / 100.0;
            let width = (ui.available_width() - 44.0).max(40.0);
            let moved = crate::i18n::hover_text(
                call_menus::slider(ui, &mut value, 1.0, width, label_text),
                hint_text,
            )
            .changed();
            if moved {
                changed = Some((value * 100.0).round().clamp(0.0, f32::from(FULL)) as u8);
            }
            let (text, _) = ui.allocate_exact_size(vec2(36.0, 24.0), Sense::hover());
            ui.painter().text(
                if rtl {
                    text.left_center()
                } else {
                    text.right_center()
                },
                if rtl {
                    Align2::LEFT_CENTER
                } else {
                    Align2::RIGHT_CENTER
                },
                format!("{}%", changed.unwrap_or(percent)),
                FontId::proportional(12.5),
                MUTED,
            );
        });
    });
    changed
}

/// The Effects menu's look section: one grid of swatches for the built-in Filters and the
/// imported LUTs (`swatches.rs`), Import, and the look's strength.
pub fn look_menu(app: &VeilApp, ui: &mut Ui) {
    let chosen = app.media.lut().map(|look| look.name);
    // Favourites first, then the rest, each in name order.
    let mut names = app.luts.names();
    names.sort_by_key(|name| !app.luts.is_favourite(name));
    let mut cells = swatches::filters(&app.media);
    let first_lut = cells.len();
    cells.extend(names.iter().map(|name| Swatch {
        short: name.clone(),
        full: name.clone(),
        chosen: chosen.as_deref() == Some(name.as_str()),
        paint: app.luts.ramp(name).map_or(Paint::Unreadable, Paint::Ramp),
        lut: true,
        favourite: app.luts.is_favourite(name),
    }));
    match swatches::grid(ui, &cells) {
        Some(Action::Choose(i)) if i < first_lut => app.media.set_filter(Filter::ALL[i]),
        Some(Action::Choose(i)) => choose_lut(app, &names[i - first_lut]),
        Some(Action::Remove(i)) if i >= first_lut => {
            let name = &names[i - first_lut];
            if chosen.as_deref() == Some(name.as_str()) {
                app.media.set_lut(None);
            }
            app.luts.remove(name);
        }
        Some(Action::Favourite(i)) if i >= first_lut => {
            app.luts.toggle_favourite(&names[i - first_lut]);
        }
        Some(Action::Remove(_) | Action::Favourite(_)) | None => {}
    }
    ui.add_space(4.0);
    let import = call_menus::toggle_button(ui, Icon::Folder, crate::i18n::tr("Import LUT…"), false);
    if crate::i18n::hover_text(import, crate::i18n::tr(IMPORT_HINT)).clicked() {
        start_import(&app.luts);
    }
    notice(ui, &app.luts);
    if let Some(p) = strength(
        ui,
        "look strength",
        app.media.look_strength(),
        LOOK_STRENGTH_HINT,
    ) {
        app.media.set_look_strength(p);
    }
}

/// The Effects menu's blur section: Off, Light and Strong, then its strength.
pub fn blur_menu(app: &VeilApp, ui: &mut Ui) {
    blur_switch(ui, &app.media);
    if app.media.blur() != Blur::Off
        && let Some(p) = strength(
            ui,
            "blur strength",
            app.media.blur_strength(),
            BLUR_STRENGTH_HINT,
        )
    {
        app.media.set_blur_strength(p);
    }
}

/// Why the last import or removal failed, in small red text, until the next try.
pub fn notice(ui: &mut Ui, luts: &Library) {
    if let Some(why) = luts.notice() {
        crate::i18n::ui_label(ui, crate::i18n::tr(&why), |rt| {
            rt.small().color(theme::DANGER_TEXT)
        });
    }
}

/// Off, Light and Strong side by side; the chosen one filled. Sets blur when another is
/// clicked, and shows the notice if blur turned itself off.
pub fn blur_switch(ui: &mut Ui, media: &LocalMedia) {
    let current = media.blur();
    let (rect, frame) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
    crate::i18n::hover_text(
        frame,
        crate::i18n::tr(
            "Blur is not a privacy guarantee: edges and hair can show what is behind you.",
        ),
    );
    ui.painter()
        .rect_filled(rect, CornerRadius::same(8), RAISED);
    let w = (rect.width() - 6.0) / Blur::ALL.len() as f32;
    let rtl = crate::i18n::is_rtl();
    let count = Blur::ALL.len();
    for (i, blur) in Blur::ALL.into_iter().enumerate() {
        let slot = if rtl { count - 1 - i } else { i };
        let part = Rect::from_min_size(
            pos2(rect.left() + 3.0 + slot as f32 * w, rect.top() + 3.0),
            vec2(w, rect.height() - 6.0),
        );
        let label = crate::i18n::tr(blur_label(blur));
        let chosen = blur == current;
        let response = ui.interact(part, ui.scope_id().with(("blur", i)), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, label));
        let painter = ui.painter();
        let fill = if chosen {
            ACCENT
        } else if response.hovered() {
            RAISED_HOVER
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(part, CornerRadius::same(6), fill);
        if response.has_focus() {
            painter.rect_stroke(part, 6, Stroke::new(2.0, TEXT), StrokeKind::Inside);
        }
        crate::i18n::paint_visual_text(
            painter,
            part.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.0),
            if chosen { Color32::WHITE } else { TEXT },
        );
        if response.clicked() && !chosen {
            media.set_blur(blur);
        }
    }
    if let Some(notice) = media.blur_notice() {
        ui.add_space(4.0);
        let shown_notice = crate::i18n::tr(&notice);
        crate::i18n::hover_text(
            crate::i18n::ui_label(ui, shown_notice, |rt| rt.small().color(theme::DANGER_TEXT)),
            crate::i18n::tr(
                "Turn the camera on again when fewer apps are running, or turn blur off.",
            ),
        );
    }
}
