//! The phone call's options: the button in the header and the menu it opens. Data use is a
//! second page of the same menu, since egui cannot open a pop-up from inside one.

use super::widgets as w;
use crate::app::VeilApp;
use crate::icons::Icon;
use crate::screens::call::{CallView, View};
use crate::screens::{effects, panels::Panel};
use eframe::egui;

/// The options button, with its menu while open.
pub fn button(view: &mut CallView, app: &mut VeilApp, ui: &mut egui::Ui) {
    let more = w::more(ui);
    let page_id = more.id.with("data-page");
    let mut page = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(page_id))
        .unwrap_or(false);
    let shown = w::menu(&more, |ui| {
        if page {
            if w::menu_back(ui, crate::i18n::tr("Data use")).clicked() {
                page = false;
            }
            data_choices(app, ui);
            return;
        }
        for (icon, label, choice) in [
            (Icon::Grid, "Group", View::Group),
            (Icon::SpeakerView, "Focus", View::Focus),
        ] {
            if w::menu_item(ui, Some(icon), crate::i18n::tr(label), view.view == choice)
                .clicked()
            {
                view.view = choice;
                ui.close();
            }
        }
        if view.call.is_host
            && w::menu_item(
                ui,
                Some(Icon::Link),
                crate::i18n::tr("Invite someone"),
                false,
            )
            .clicked()
        {
            view.mobile_invite = !view.mobile_invite;
            view.panel = None;
            ui.close();
        }
        if w::menu_item(
            ui,
            Some(Icon::Lock),
            crate::i18n::tr("Call security"),
            false,
        )
        .clicked()
        {
            view.panel = Some(Panel::Security);
            ui.close();
        }
        let mirrored = app.media.mirror();
        if crate::i18n::hover_text(
            w::menu_item(
                ui,
                Some(Icon::Mirror),
                crate::i18n::tr("Mirror my camera"),
                mirrored,
            ),
            crate::i18n::tr(effects::MIRROR_HINT),
        )
        .clicked()
        {
            app.media.set_mirror(!mirrored);
        }
        let framing = app.framing.enabled();
        if crate::i18n::hover_text(
            w::menu_item(
                ui,
                Some(Icon::People),
                crate::i18n::tr("Face framing"),
                framing,
            ),
            crate::i18n::tr(effects::FRAMING_HINT),
        )
        .clicked()
        {
            app.framing.set_enabled(!framing);
        }
        if w::menu_item(
            ui,
            Some(Icon::Info),
            crate::i18n::tr("Connection report"),
            false,
        )
        .clicked()
        {
            app.diagnostics.open();
            ui.close();
        }
        data_row(app, ui, &mut page);
    });
    // A closed menu always reopens on its first page.
    let page = page && shown.is_some();
    ui.ctx().data_mut(|d| d.insert_temp(page_id, page));
}

/// The Data use row of a menu. Tapping it sets `page`, and the caller shows
/// [`data_choices`] in the same menu, since egui cannot open a pop-up from inside one.
fn data_row(app: &VeilApp, ui: &mut egui::Ui, page: &mut bool) {
    let value = crate::i18n::tr(match app.data_use.get() {
        crate::data_use::DataUse::Auto => "Auto",
        crate::data_use::DataUse::Saver => "Saver",
        crate::data_use::DataUse::AudioOnly => "Audio",
    });
    if w::menu_value(ui, Some(Icon::Signal), crate::i18n::tr("Data use"), value).clicked() {
        *page = true;
    }
}

/// The Data use choices as menu rows, the current one checked. Closes the menu on a pick.
fn data_choices(app: &mut VeilApp, ui: &mut egui::Ui) {
    let current = app.data_use.get();
    for choice in crate::data_use::DataUse::ALL {
        if w::menu_item(ui, None, crate::i18n::tr(choice.label()), current == choice).clicked() {
            app.set_data_use(choice);
            ui.close();
        }
    }
}

/// The Data use choices, opened from `response`.
pub fn data_menu(app: &mut VeilApp, response: &egui::Response) {
    w::menu(response, |ui| data_choices(app, ui));
}
