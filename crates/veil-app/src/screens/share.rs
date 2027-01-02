//! Screen sharing on the call screen: the picker behind the Share button.
//!
//! Purpose: [`SharePicker`] has a Screen tab and an Application tab, each a grid of live
//! thumbnails (`share/sources.rs`), with one row of actions under it (`share/dock.rs`).
//! "Select area" shows the chosen source large, to drag out the part to share
//! (`share/area.rs`). Where the desktop's own chooser picks the source (Wayland), the picker
//! waits for it and then goes straight to "Select area", and "Choose again" opens the chooser
//! again. The shared picture in the call is `share/stage.rs`, and the floating bar is
//! `share_bar.rs`.
//!
//! Invariants:
//! - Nothing goes to the call until a source is chosen and Share is pressed. A double press on a
//!   thumbnail does both. Closing the picker by any other way changes nothing.
//! - Only a source you can see can be shared: changing tab, or the source closing, drops it.
//! - While you share, the picker changes the source only when you press Switch.
//! - The crop is held as fractions of the source (`veil_media::screen::Crop`).
//! - "Computer sound" starts off for each new share, and keeps the current choice when you
//!   change what you share. Where this computer cannot capture its sound, it is off, cannot be
//!   pressed, and says why.

use std::collections::HashMap;

use eframe::egui::{
    self, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions, Ui, UiBuilder, pos2,
};
use veil_media::screen::{self, Crop, ScreenChoice, ScreenSource};

use crate::app::VeilApp;
use crate::convert::Rgba;
use crate::parts::layout::{column, rtl};
use crate::parts::{notice, overlay, switch, text};
use crate::share::SoundSupport;
use crate::theme::{MUTED, S1, S2, S4, S6, Type};

mod area;
pub(crate) mod dock;
mod sources;
mod stage;
#[cfg(all(test, windows))]
mod tests;
pub(crate) mod what;

pub use stage::stage;

use what::What;

/// The picker's width, with its margins.
const WIDTH: f32 = 880.0;
/// Its width while the desktop's own chooser is open, with only a line to show.
const WAITING_WIDTH: f32 = 600.0;
/// The least width of the two tabs.
const TABS_W: f32 = 200.0;
/// The least height of the thumbnails or the picture.
const LEAST_H: f32 = 160.0;
/// What a dialog keeps for its title and margins (`parts::overlay`).
const DIALOG_CHROME: f32 = 120.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Screen,
    Application,
}

impl Tab {
    fn holds(self, source: ScreenSource) -> bool {
        matches!(
            (self, source),
            (Self::Screen, ScreenSource::Monitor(_)) | (Self::Application, ScreenSource::Window(_))
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Choose,
    /// Waiting for the desktop's own chooser.
    Desktop,
    SelectArea,
}

/// What the person did in the picker this frame.
#[derive(Default)]
struct Clicked {
    pick: Option<ScreenSource>,
    share: bool,
    close: bool,
    step: Option<Step>,
}

/// What the picker shows that comes from the share itself.
struct Shown {
    /// `None` until the list has been read.
    choices: Option<Vec<ScreenChoice>>,
    error: Option<String>,
    sharing: bool,
    sound: Option<SoundSupport>,
}

impl Shown {
    /// The list has been read, and holds nothing for `tab`.
    fn nothing(&self, tab: Tab) -> bool {
        let holds = |all: &Vec<ScreenChoice>| all.iter().any(|c| tab.holds(c.source));
        self.choices.as_ref().is_some_and(|all| !holds(all))
    }
}

pub struct SharePicker {
    tab: Tab,
    step: Step,
    selected: Option<ScreenSource>,
    /// The chosen part of the picture, as fractions of it.
    crop: Option<Rect>,
    drag_from: Option<Pos2>,
    preview: Option<TextureHandle>,
    thumbnails: HashMap<ScreenSource, TextureHandle>,
    /// "Computer sound" is on.
    with_sound: bool,
    /// The height of everything but the thumbnails or picture, as last drawn.
    around: f32,
}

fn image_of(picture: &Rgba) -> egui::ColorImage {
    egui::ColorImage::from_rgba_unmultiplied([picture.width, picture.height], &picture.pixels)
}

impl SharePicker {
    pub fn open(app: &mut VeilApp) -> Self {
        let step = if screen::uses_system_chooser() {
            app.share.choose_on_desktop();
            Step::Desktop
        } else {
            app.share.browse();
            Step::Choose
        };
        Self {
            tab: Tab::Screen,
            step,
            selected: None,
            crop: None,
            drag_from: None,
            preview: None,
            thumbnails: HashMap::new(),
            with_sound: app.share.is_sharing() && app.share.sound.state().is_on(),
            around: 0.0,
        }
    }

    /// Whether the chosen source is on the open tab and still in the list. One picked in the
    /// desktop's own chooser is in no list, and a list that could not be read proves nothing.
    fn still_there(&self, shown: &Shown) -> bool {
        let Some(source) = self.selected else {
            return true;
        };
        if matches!(source, ScreenSource::Picked(_)) {
            return true;
        }
        let listed = shown.choices.as_ref().is_none_or(|all| {
            (all.is_empty() && shown.error.is_some()) || all.iter().any(|c| c.source == source)
        });
        self.tab.holds(source) && listed
    }

    fn forget_source(&mut self) {
        self.selected = None;
        self.crop = None;
        self.drag_from = None;
    }

    fn upload(&mut self, app: &VeilApp, ctx: &egui::Context) {
        let options = TextureOptions::LINEAR;
        if let Some(picture) = app.share.take_preview() {
            let image = image_of(&picture);
            match &mut self.preview {
                Some(texture) => texture.set(image, options),
                None => self.preview = Some(ctx.load_texture("share-preview", image, options)),
            }
        }
        // Mipmaps keep small text from shimmering when a thumbnail is drawn smaller.
        let small = options.with_mipmap_mode(Some(TextureFilter::Linear));
        for (source, picture) in app.share.take_thumbnails() {
            let image = image_of(&picture);
            match self.thumbnails.get_mut(&source) {
                Some(texture) => texture.set(image, small),
                None => {
                    let texture = ctx.load_texture("share-thumbnail", image, small);
                    self.thumbnails.insert(source, texture);
                }
            }
        }
    }

    /// Draws the picker. Returns false once it is closed.
    pub fn show(&mut self, app: &mut VeilApp, ui: &Ui) -> bool {
        let ctx = ui.ctx().clone();
        if self.step == Step::Desktop {
            match app.share.take_chosen() {
                Some(Ok(Some(source))) => {
                    self.selected = Some(source);
                    self.crop = None;
                    self.step = Step::SelectArea;
                    self.preview = None;
                    app.share.start_preview(source);
                }
                // Cancelled in the desktop's chooser: back to the call, nothing changed.
                Some(Ok(None)) => {
                    app.share.close_picker();
                    return false;
                }
                Some(Err(())) | None => {}
            }
        }
        self.upload(app, &ctx);
        app.share.set_windows_tab(self.tab == Tab::Application);
        let shown = Shown {
            choices: app.share.choices(),
            error: app.share.error(),
            sharing: app.share.is_sharing(),
            sound: app.share.sound.support(),
        };
        let (clicked, open) = self.draw(ui, &shown);
        self.apply(app, &ctx, clicked, !open)
    }

    /// One frame of the picker: what was pressed, and false once it was closed.
    fn draw(&mut self, ui: &Ui, shown: &Shown) -> (Clicked, bool) {
        let mut clicked = Clicked::default();
        if self.step == Step::SelectArea && !self.still_there(shown) {
            self.forget_source();
            clicked.step = Some(Step::Choose);
        }
        let room = ui.ctx().content_rect().height() - 2.0 * S6 - DIALOG_CHROME;
        let height = (room - self.around).clamp(LEAST_H, sources::TWO_ROWS);
        let width = if self.step == Step::Desktop {
            WAITING_WIDTH
        } else {
            WIDTH
        };
        let open = overlay::overlay(
            ui,
            "share-picker",
            match (self.step, shown.sharing) {
                (Step::SelectArea, _) => "Select an area",
                (_, false) => "Share",
                (_, true) => "Change what you share",
            },
            "Close",
            width,
            |ui| {
                match self.step {
                    Step::Choose => {
                        self.tabs(ui);
                        if !self.still_there(shown) {
                            self.forget_source();
                        }
                        self.grid(ui, shown, height, &mut clicked);
                    }
                    Step::Desktop => {
                        text::centred(
                            ui,
                            "Pick a screen or window in the window your desktop opened.",
                            Type::Secondary,
                            MUTED,
                        );
                    }
                    Step::SelectArea => self.picture(ui, height),
                }
                // An empty grid has the error in its place.
                if let Some(error) = &shown.error
                    && !(self.step == Step::Choose && shown.nothing(self.tab))
                {
                    notice::error(ui, error);
                }
                ui.add_space(S2);
                self.dock(ui, shown.sharing, shown.sound.as_ref(), &mut clicked);
                if self.step != Step::Desktop {
                    let around = ui.min_rect().height() - height;
                    if (around - self.around).abs() > 0.5 {
                        self.around = around;
                        ui.ctx().request_repaint();
                    }
                }
            },
        );
        (clicked, open)
    }

    fn apply(
        &mut self,
        app: &mut VeilApp,
        ctx: &egui::Context,
        clicked: Clicked,
        dismissed: bool,
    ) -> bool {
        if let Some(source) = clicked.pick
            && self.selected != Some(source)
        {
            self.selected = Some(source);
            self.crop = None;
        }
        if let (true, Some(source)) = (clicked.share, self.selected) {
            what::remember(ctx, What::of(source, self.crop.is_some()));
            app.share
                .start(source, self.crop.map(to_crop), self.with_sound);
            return false;
        }
        if clicked.close || dismissed {
            app.share.close_picker();
            return false;
        }
        match (clicked.step, self.selected) {
            (Some(Step::SelectArea), Some(source)) => {
                self.step = Step::SelectArea;
                self.preview = None;
                app.share.start_preview(source);
            }
            (Some(Step::Desktop), _) => {
                self.step = Step::Desktop;
                self.drag_from = None;
                app.share.stop_preview();
                app.share.choose_on_desktop();
            }
            (Some(Step::Choose), _) => {
                self.step = Step::Choose;
                self.drag_from = None;
                app.share.stop_preview();
            }
            _ => {}
        }
        true
    }

    fn tabs(&mut self, ui: &mut Ui) {
        let widest = ["Screen", "Application"]
            .iter()
            .fold(0.0_f32, |widest, tab| {
                let words = text::line(ui, tab, Type::Button, f32::INFINITY);
                widest.max(words.size().x)
            });
        let width = TABS_W.max(2.0 * (widest + 2.0 * S4 + S1));
        let mut chosen = usize::from(self.tab == Tab::Application);
        centred(ui, width, |ui| {
            switch::segmented(
                ui,
                "Choose what to share",
                &["Screen", "Application"],
                &mut chosen,
            );
        });
        self.tab = if chosen == 0 {
            Tab::Screen
        } else {
            Tab::Application
        };
    }
}

/// Runs `add` in the middle of the column, `width` wide or as wide as there is room for.
fn centred<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let area = ui.available_rect_before_wrap();
    let half = width.min(area.width()) / 2.0;
    let middle = Rect::from_min_max(
        pos2(area.center().x - half, area.top()),
        pos2(area.center().x + half, area.bottom()),
    );
    let builder = UiBuilder::new().max_rect(middle).layout(column(rtl(ui)));
    ui.scope_builder(builder, add).inner
}

fn to_crop(rect: Rect) -> Crop {
    Crop {
        left: rect.left(),
        top: rect.top(),
        right: rect.right(),
        bottom: rect.bottom(),
    }
}
