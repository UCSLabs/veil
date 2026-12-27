//! A newer Veil: the quiet chip in Home's corner, and the dialog it opens.
//!
//! Invariants:
//! - Nothing is downloaded until Install is pressed. Closing the dialog changes nothing, and an
//!   install already under way goes on; the chip then says how far it is.
//! - A failure keeps its reason on screen until the next try.

use eframe::egui::{Response, Spinner, Ui};

use super::update_words::{translate_install_failure, translate_install_step};
use crate::i18n::{hover_text, tr, trf};
use crate::parts::button::{Button, centred_link, pair};
use crate::parts::chip::{self, Meaning};
use crate::parts::{notice, overlay, text};
use crate::theme::{LINK, MUTED, S2, S5, TEXT, Type};
use crate::update::{Install, Status, Updates, Version};

/// What the chip and the dialog show.
pub(super) struct Update {
    pub version: Version,
    /// The version in use, as the app shows it.
    pub installed: String,
    /// This copy can install the update itself.
    pub can_install: bool,
    pub install: Install,
}

/// What was pressed in the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pressed {
    Later,
    Install,
    /// The release page, to read about the update or to get it by hand.
    Page,
}

impl Update {
    /// The update that is out, if there is one.
    pub fn of(updates: &Updates) -> Option<Self> {
        let Status::Available(version) = updates.status() else {
            return None;
        };
        Some(Self {
            version,
            installed: crate::update::shown_version(crate::update::DEV_BUILD),
            can_install: updates.can_install(),
            install: updates.install_state(),
        })
    }

    fn why(&self) -> String {
        trf(
            "You have {installed}. Update so you can open the newest invite links.",
            &[("installed", &self.installed)],
        )
    }
}

pub(super) fn chip(ui: &mut Ui, update: &Update) -> Response {
    let (label, meaning) = match &update.install {
        Install::Working(step) => (translate_install_step(step), Meaning::New),
        Install::Failed(_) => (tr("Update failed.").to_owned(), Meaning::Warn),
        Install::Idle | Install::Started => (
            trf(
                "Veil {version} is out",
                &[("version", &update.version.to_string())],
            ),
            Meaning::New,
        ),
    };
    chip::status(ui, &label, meaning, &update.why())
}

pub(super) fn dialog(ui: &Ui, update: &Update) -> Option<Pressed> {
    let mut pressed = None;
    let open = overlay::overlay(ui, "update", "Update", "Close", overlay::DIALOG, |ui| {
        ui.add_space(S2);
        let version = format!("Veil {}", update.version);
        text::centred(ui, &version, Type::Dialog, TEXT);
        text::centred(ui, &update.why(), Type::Secondary, MUTED);
        let news = hover_text(
            centred_link(ui, "What's new"),
            tr("Opens the release page."),
        );
        if news.clicked() {
            pressed = Some(Pressed::Page);
        }
        if let Install::Failed(why) = &update.install {
            notice::error(ui, "Update failed.");
            notice::error(ui, &translate_install_failure(why));
        }
        ui.add_space(S2);
        if let Install::Working(step) = &update.install {
            ui.vertical_centered(|ui| ui.add(Spinner::new().size(S5).color(LINK)));
            text::centred(ui, &translate_install_step(step), Type::Secondary, MUTED);
            if Button::secondary("Close").wide().show(ui).clicked() {
                pressed = Some(Pressed::Later);
            }
            return;
        }
        let (main, does) = if update.can_install {
            let hint = "Downloads it from GitHub, checks Veil's release signature, then installs it. Veil restarts to finish.";
            (
                Button::primary("Install and restart").hint(hint),
                Pressed::Install,
            )
        } else {
            (
                Button::primary("Get the update").hint("Opens the release page."),
                Pressed::Page,
            )
        };
        let (later, main) = pair(ui, Button::secondary("Later"), main);
        if later.clicked() {
            pressed = Some(Pressed::Later);
        }
        if main.clicked() {
            pressed = Some(does);
        }
    });
    if open { pressed } else { Some(Pressed::Later) }
}
