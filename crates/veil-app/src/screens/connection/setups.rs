//! Editing a saved connection never activates it before Save changes.

use super::*;

pub(super) fn controls(
    ui: &mut egui::Ui,
    form: &mut Form,
    store: &mut Store,
    help: &mut HelpState<Help>,
    show_tooltips: bool,
) {
    let edited = form.edited();
    let mut selected = form.setup_id;
    ui.columns(2, |columns| {
        columns[0].with_layout(Layout::top_down(Align::Center), |ui| {
            crate::i18n::ui_label(ui, crate::i18n::tr("Saved setup"), |rt| rt.color(MUTED));
            let response = ui
                .add_enabled_ui(!edited, |ui| {
                    egui::ComboBox::from_id_salt("connection-setup")
                        .truncate()
                        .width(ui.available_width().min(FORM_CONTROL_WIDTH))
                        .selected_text(if form.setup_id.is_none() {
                            crate::i18n::display(crate::i18n::tr("New setup")).into_owned()
                        } else {
                            crate::i18n::display(&form.baseline_name).into_owned()
                        })
                        .show_ui(ui, |ui| {
                            for setup in store.setups() {
                                let label = if setup.id == store.active_id() {
                                    crate::i18n::trf(
                                        "{name} · Active",
                                        &[("name", &setup.name)],
                                    )
                                } else {
                                    setup.name.clone()
                                };
                                crate::i18n::ui_selectable_value(
                                    ui,
                                    &mut selected,
                                    Some(setup.id),
                                    &label,
                                );
                            }
                        })
                        .response
                })
                .inner
                .on_disabled_hover_text(
                    crate::i18n::display(crate::i18n::tr(
                        "Save or discard edits before loading another setup.",
                    ))
                    .as_ref(),
                );
            track_setup_help(&response, help, show_tooltips);
        });
        columns[1].with_layout(Layout::top_down(Align::Center), |ui| {
            let label = crate::i18n::ui_label(ui, crate::i18n::tr("Setup name"), |rt| rt.color(MUTED));
            let response = ui
                .add(
                    TextEdit::singleline(&mut form.setup_name)
                        .align(egui::Align2::CENTER_CENTER)
                        .hint_text(crate::i18n::display(crate::i18n::tr("Work VPS")).as_ref())
                        .char_limit(crate::connection::MAX_SETUP_NAME)
                        .desired_width(ui.available_width().min(FORM_CONTROL_WIDTH)),
                )
                .labelled_by(label.id);
            if response.changed() {
                form.saved = false;
                form.save_error = None;
            }
            track_setup_help(&response, help, show_tooltips);
        });
    });
    if selected != form.setup_id
        && let Some(id) = selected
    {
        form.load_setup(store, id);
    }
    ui.add_space(4.0);
    if form.edited() {
        form.remove_confirm = false;
    }
    if form.remove_confirm {
        ui.allocate_ui_with_layout(
            egui::vec2(352.0, 32.0),
            crate::i18n::row_layout(Align::Center),
            |ui| {
                crate::i18n::ui_label(ui, crate::i18n::tr("Remove this setup?"), |rt| rt.small());
                let remove_lbl = crate::i18n::tr("Remove");
                let remove_btn = ui.add(
                    egui::Button::new(
                        RichText::new(crate::i18n::display(remove_lbl).as_ref())
                            .color(theme::DANGER_HOVER),
                    )
                    .min_size(egui::vec2(88.0, 32.0)),
                );
                crate::i18n::set_button_name(ui, &remove_btn, false, remove_lbl);
                if remove_btn.clicked()
                    && let Some(id) = form.setup_id
                {
                    match store.remove_setup(id) {
                        Ok(()) => form.load_setup(store, store.active_id()),
                        Err(problem) => form.save_error = Some(crate::i18n::tr(&problem).to_owned()),
                    }
                }
                let keep_lbl = crate::i18n::tr("Keep setup");
                let keep_btn = ui.add(
                    egui::Button::new(crate::i18n::display(keep_lbl).as_ref())
                        .min_size(egui::vec2(88.0, 32.0)),
                );
                crate::i18n::set_button_name(ui, &keep_btn, false, keep_lbl);
                if keep_btn.clicked() {
                    form.remove_confirm = false;
                }
            },
        );
        return;
    }
    ui.allocate_ui_with_layout(
        egui::vec2(352.0, 32.0),
        crate::i18n::row_layout(Align::Center),
        |ui| {
            let add_lbl = crate::i18n::tr("New setup");
            let add = ui.add_enabled(
                !edited && store.setups().len() < crate::connection::MAX_SETUPS,
                egui::Button::new(crate::i18n::display(add_lbl).as_ref())
                    .min_size(egui::vec2(112.0, 32.0)),
            );
            crate::i18n::set_button_name(ui, &add, false, add_lbl);
            track_setup_help(&add, help, show_tooltips);
            if add.clicked() {
                form.setup_id = None;
                form.setup_name.clear();
                form.remove_confirm = false;
                form.saved = false;
                form.check.clear();
            }
            let removable = !edited && form.setup_id.is_some_and(|id| id != store.active_id());
            let remove_lbl = crate::i18n::tr("Remove setup");
            let remove = ui
                .add_enabled(
                    removable,
                    egui::Button::new(crate::i18n::display(remove_lbl).as_ref())
                        .min_size(egui::vec2(112.0, 32.0)),
                )
                .on_disabled_hover_text(
                    crate::i18n::display(crate::i18n::tr(
                        "Load an inactive setup with no unsaved edits to remove it.",
                    ))
                    .as_ref(),
                );
            crate::i18n::set_button_name(ui, &remove, false, remove_lbl);
            track_setup_help(&remove, help, show_tooltips);
            if remove.clicked() {
                form.remove_confirm = !form.remove_confirm;
            }
            let discard_lbl = crate::i18n::tr("Discard edits");
            let discard = ui.add_enabled(
                edited,
                egui::Button::new(crate::i18n::display(discard_lbl).as_ref())
                    .min_size(egui::vec2(112.0, 32.0)),
            );
            crate::i18n::set_button_name(ui, &discard, false, discard_lbl);
            if discard.clicked() {
                form.load_setup(store, form.setup_id.unwrap_or(store.active_id()));
            }
            track_setup_help(&discard, help, show_tooltips);
        },
    );
}

fn track_setup_help(response: &egui::Response, help: &mut HelpState<Help>, show_tooltips: bool) {
    help.track(response, Help::Setup);
    if show_tooltips {
        response
            .clone()
            .on_hover_text(crate::i18n::display(Help::Setup.text().1).as_ref());
    }
}
