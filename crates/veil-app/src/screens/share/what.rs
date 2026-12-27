//! Says what you are sharing: a screen, an application, or an area of one.
//!
//! Purpose: the picker knows what was chosen, and the floating bar has to say it. The choice is
//! kept in memory for as long as the app runs. A window's title is never part of it.

use eframe::egui;
use veil_media::screen::ScreenSource;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum What {
    Screen,
    Application,
    /// Part of a screen or application.
    Area,
    /// Picked in the desktop's own chooser, which does not say what it was.
    #[default]
    Unknown,
}

impl What {
    pub fn of(source: ScreenSource, cropped: bool) -> Self {
        match source {
            _ if cropped => Self::Area,
            ScreenSource::Monitor(_) => Self::Screen,
            ScreenSource::Window(_) => Self::Application,
            ScreenSource::Picked(_) => Self::Unknown,
        }
    }

    /// The words for it, in the language in use.
    pub fn words(self) -> &'static str {
        crate::i18n::tr(match self {
            Self::Screen => "Sharing screen",
            Self::Application => "Sharing app",
            Self::Area => "Sharing area",
            Self::Unknown => "Sharing",
        })
    }
}

fn id() -> egui::Id {
    egui::Id::unique("veil-share-what")
}

pub fn remember(ctx: &egui::Context, what: What) {
    ctx.data_mut(|data| data.insert_temp(id(), what));
}

/// What the current share was started with.
pub fn current(ctx: &egui::Context) -> What {
    ctx.data(|data| data.get_temp(id())).unwrap_or_default()
}
