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
//! - Blur always says, on hover, that it is not a privacy guarantee.

use eframe::egui::{self, ScrollArea, Sense, Ui, UiBuilder, vec2};
use veil_media::effects::FULL;
use veil_media::lut::MAX_FILE;
use veil_media::pick::{self, Outcome};
use veil_media::{Blur, Filter};

use crate::app::VeilApp;
use crate::i18n::{hover_text, tr};
use crate::icons::Icon;
use crate::luts::Library;
use crate::media::LocalMedia;
use crate::parts::button::{Button, Size};
use crate::parts::layout::{Lane, form};
use crate::parts::row::{Row, inset_group};
use crate::parts::text::{self, Place};
use crate::parts::{notice as notices, switch};
use crate::screens::bar_menus;
use crate::screens::swatches::{self, Action, Paint, Swatch};
use crate::theme::{MUTED, S2, S3, Type};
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

/// The room the menu leaves for the call bar under it and the window's edge above.
const AROUND: f32 = 140.0;

fn effects_menu(app: &mut VeilApp, ui: &mut Ui) {
    let most = (ui.ctx().content_rect().height() - AROUND).max(160.0);
    // A pop-up remembers its last height; without this the content could never grow.
    ui.set_max_height(most);
    ScrollArea::vertical()
        .max_height(most)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = S2;
            text::section(ui, "Background blur");
            blur_menu(app, ui);
            ui.add_space(S2);
            text::section(ui, "Filter");
            look_menu(app, ui);
            ui.add_space(S2);
            inset_group(ui, |ui| {
                let mut mirrored = app.media.mirror();
                let mirror = Row::new("Mirror my camera").hint(MIRROR_HINT);
                if mirror.switch(ui, &mut mirrored).changed() {
                    app.media.set_mirror(mirrored);
                }
                let mut framing = app.framing.enabled();
                let row = Row::new("Face framing").hint(FRAMING_HINT);
                if row.switch(ui, &mut framing).changed() {
                    app.framing.set_enabled(framing);
                }
            });
            import(ui, &app.luts);
        });
}

/// Import, and why the last one failed.
fn import(ui: &mut Ui, luts: &Library) {
    let button = Button::secondary("Import LUT…")
        .icon(Icon::Folder)
        .size(Size::Dialog)
        .wide()
        .hint(IMPORT_HINT);
    if button.show(ui).clicked() {
        start_import(luts);
    }
    notice(ui, luts);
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

/// The Effects menu's look section: one grid of swatches for the built-in Filters and the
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
    match swatches::grid(ui, swatches::LOOKS, &cells) {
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

/// The Effects menu's blur section: Off, Light and Strong, then its strength.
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
            swatches::BACKGROUNDS,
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
