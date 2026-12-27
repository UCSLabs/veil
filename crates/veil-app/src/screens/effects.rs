//! The effects controls shared by the call's Effects panel, the pre-join screen and the phone
//! layout: the colour look (built-in Filters and imported LUTs), importing and removing
//! a LUT, and a Strength slider for the look and for Background blur.
//!
//! Purpose: one place decides how a LUT is imported ([`start_import`], [`take_imports`]) and
//! how strength is shown, so every screen behaves the same. See ADR 0008.
//!
//! Invariants:
//! - Importing never blocks the window: the system chooser runs on its own thread (or, on
//!   macOS, as a panel queued on the main thread) and [`take_imports`] collects the result.
//! - A refused file leaves the current look as it was and shows the reason beside it.
//! - Nothing here opens a pop-up, and nothing here covers the picture it changes.
//! - Blur always says, on hover, that it is not a privacy guarantee.

use eframe::egui::{self, Rect, Sense, Ui, UiBuilder, vec2};
use veil_media::effects::FULL;
use veil_media::lut::MAX_FILE;
use veil_media::pick::{self, Outcome};
use veil_media::{Blur, Filter};

use crate::app::VeilApp;
use crate::i18n::{hover_text, tr};
use crate::luts::Library;
use crate::media::LocalMedia;
use crate::parts::button::link;
use crate::parts::layout::{Lane, across, column, form, rtl};
use crate::parts::row::{Row, inset_group};
use crate::parts::text::{self, Place};
use crate::parts::{notice as notices, switch};
use crate::screens::bar_menus;
use crate::screens::swatches::{self, Action, Paint, Swatch};
use crate::theme::{MUTED, S2, S3, S6, Type};

/// Tooltip for the look's strength.
pub const LOOK_STRENGTH_HINT: &str =
    "How strongly the filter or LUT is applied. 0% is your normal picture.";
/// Tooltip for blur's strength.
pub const BLUR_STRENGTH_HINT: &str =
    "How much of the blurred background replaces the real one. 0% is no blur.";
/// The most width three blur pictures need in the strip.
const BLUR_MOST: f32 = 400.0;
const IMPORT_HINT: &str =
    "Add a colour look from a .cube LUT file. Veil keeps its own copy on this device.";

/// The LUT import's name in `veil_media::pick`, so it never takes another page's file.
const PICK_OWNER: pick::Owner = "luts";

/// Shown wherever mirroring can be turned on or off.
pub const MIRROR_HINT: &str =
    "Flips your camera left to right, for you and everyone in the call. Your choice is remembered.";

/// Shown wherever face framing can be turned on or off.
pub const FRAMING_HINT: &str = "Keeps faces in view when a tile crops a picture to fill it.      Faces are found on this device and nothing is sent. Off keeps every crop centred.";

/// The call's Effects panel.
pub fn panel(app: &mut VeilApp, ui: &mut Ui) {
    looks(app, ui);
    ui.add_space(S2);
    inset_group(ui, |ui| {
        bar_menus::mirror(app, ui);
        framing(app, ui);
    });
}

/// Blur, then the look, in one column.
pub fn looks(app: &VeilApp, ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = S2;
    text::section(ui, "Background blur");
    blur_menu(app, ui);
    ui.add_space(S2);
    look_section(app, ui);
}

/// Blur and the look side by side, for the wide space under the pre-join picture.
pub fn strip(app: &VeilApp, ui: &mut Ui) {
    let whole = ui.available_rect_before_wrap();
    let mut lane = Lane::new(whole, 0.0);
    let blur = lane.start(((whole.width() - S6) * 0.36).min(BLUR_MOST));
    lane.start(S6);
    let look = lane.rest();
    let mut half = |rect, id, add: &dyn Fn(&mut Ui)| {
        let build = UiBuilder::new().id_salt(id).max_rect(rect).layout(column(rtl()));
        let mut ui = ui.new_child(build);
        ui.spacing_mut().item_spacing.y = S2;
        add(&mut ui);
        ui.min_rect().height()
    };
    let left = half(blur, "strip-blur", &|ui| {
        text::section(ui, "Background blur");
        blur_menu(app, ui);
    });
    let right = half(look, "strip-look", &|ui| look_section(app, ui));
    ui.allocate_space(vec2(whole.width(), left.max(right)));
}

/// The switch that keeps faces in view.
pub fn framing(app: &mut VeilApp, ui: &mut Ui) {
    let mut framing = app.framing.enabled();
    let row = Row::new("Face framing").hint(FRAMING_HINT);
    if row.switch(ui, &mut framing).changed() {
        app.framing.set_enabled(framing);
    }
}

/// The look, with Import at the end of its heading.
fn look_section(app: &VeilApp, ui: &mut Ui) {
    let heading = text::section(ui, "Filter").rect;
    let size = vec2(heading.width(), form(ui.ctx()).target());
    let place = Rect::from_center_size(heading.center(), size);
    let build = UiBuilder::new().max_rect(place).layout(across(!rtl()));
    let import = link(&mut ui.new_child(build), "Import LUT…");
    if hover_text(import, tr(IMPORT_HINT)).clicked() {
        start_import(&app.luts);
    }
    look_menu(app, ui);
    notice(ui, &app.luts);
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
    ui.push_id(id, |ui| {
        let width = ui.available_width();
        let word = text::line(ui, tr("Strength"), Type::Small, width / 3.0);
        let widest = text::line(ui, "100%", Type::Small, width).size().x;
        let height = form(ui.ctx()).target().max(word.size().y);
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let mut lane = Lane::new(rect, 0.0);
        let at = lane.start(word.size().x);
        text::paint(ui, at, word, Place::Start, MUTED);
        lane.start(S3);
        let value_at = lane.end(widest);
        lane.end(S3);
        let mut value = f32::from(percent) / 100.0;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(lane.rest()));
        let level = switch::level(&mut inside, "Strength", &mut value, 1.0);
        let changed = hover_text(level, tr(hint))
            .changed()
            .then(|| (value * 100.0).round().clamp(0.0, f32::from(FULL)) as u8);
        let shown = format!("{}%", changed.unwrap_or(percent));
        let shown = text::line(ui, &shown, Type::Small, widest + 1.0);
        text::paint(ui, value_at, shown, Place::End, MUTED);
        changed
    })
    .inner
}

/// The look: one grid of swatches for the built-in Filters and the
/// imported LUTs (`swatches.rs`), and the look's strength.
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
    match swatches::grid(ui, swatches::looks(ui.available_width(), cells.len()), &cells) {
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
    if let Some(p) = strength(
        ui,
        "look strength",
        app.media.look_strength(),
        LOOK_STRENGTH_HINT,
    ) {
        app.media.set_look_strength(p);
    }
}

/// Blur: Off, Light and Strong, then its strength.
pub fn blur_menu(app: &VeilApp, ui: &mut Ui) {
    blur_choice(ui, &app.media);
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

/// Why the last import or removal failed, until the next try.
pub fn notice(ui: &mut Ui, luts: &Library) {
    if let Some(why) = luts.notice() {
        notices::error(ui, tr(&why));
    }
}

/// Off, Light and Strong as pictures of what others see. Sets blur when another is pressed,
/// and says why if blur turned itself off.
fn blur_choice(ui: &mut Ui, media: &LocalMedia) {
    let current = media.blur();
    let cells: Vec<Swatch> = Blur::ALL
        .into_iter()
        .map(|blur| {
            let name = tr(blur_label(blur)).to_owned();
            Swatch {
                short: name.clone(),
                full: name,
                chosen: blur == current,
                paint: Paint::Blur(blur),
                lut: false,
                favourite: false,
            }
        })
        .collect();
    let chosen = ui.push_id("blur", |ui| {
        swatches::grid_with(
            ui,
            swatches::backgrounds(ui.available_width()),
            &cells,
            tr("Blur is not a privacy guarantee: edges and hair can show what is behind you."),
        )
    });
    if let Some(Action::Choose(i)) = chosen.inner {
        media.set_blur(Blur::ALL[i]);
    }
    blur_notice(ui, media);
}

/// Why blur turned itself off, if it did.
pub fn blur_notice(ui: &mut Ui, media: &LocalMedia) {
    if let Some(why) = media.blur_notice() {
        hover_text(
            notices::error(ui, tr(&why)),
            tr("Turn the camera on again when fewer apps are running, or turn blur off."),
        );
    }
}
