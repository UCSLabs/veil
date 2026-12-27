//! Editing a saved connection never activates it before Save changes.

use super::fields::Help;
use super::*;
use crate::theme::{self, FORM_CONTROL_WIDTH, MUTED};
use crate::widgets::HelpState;
use eframe::egui::{self, Align, Layout, TextEdit};

pub(super) fn controls(
    ui: &mut egui::Ui,
    form: &mut Form,
    store: &mut Store,
    help: &mut HelpState<Help>,
    show_tooltips: bool,
) {
    let edited = form.edited();
    let mut selected = form.setup_id;
    let spacing = ui.spacing().item_spacing.x;
    let total_width = ui.available_width();
    let col_width = ((total_width - spacing) * 0.5).max(0.0);
    // Keep each column's child Ui salted by role rather than column index so mirroring in RTL
    // never changes the ComboBox or TextEdit widget IDs (which own popup, focus, and cursor state).
    ui.allocate_ui_with_layout(
        egui::vec2(total_width, 0.0),
        crate::i18n::row_layout(Align::Min),
        |ui| {
            ui.scope_builder(
                egui::UiBuilder::new()
                    .id_salt("saved-setup")
                    .layout(Layout::top_down(Align::Center)),
                |ui| {
                    ui.set_width(col_width);
                    ui.set_max_width(col_width);
                    crate::i18n::ui_label(ui, crate::i18n::tr("Saved setup"), |rt| rt.color(MUTED));
                    let inner = ui
                        .add_enabled_ui(!edited, |ui| {
                            egui::ComboBox::from_id_salt("connection-setup")
                                .truncate()
                                .width(ui.available_width().min(FORM_CONTROL_WIDTH))
                                .selected_text(crate::i18n::display_button(
                                    ui,
                                    if form.setup_id.is_none() {
                                        crate::i18n::tr("New setup")
                                    } else {
                                        &form.baseline_name
                                    },
                                ))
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
                        .inner;
                    let response = crate::i18n::disabled_hover_text(
                        inner,
                        crate::i18n::tr("Save or discard edits before loading another setup."),
                    );
                    track_setup_help(&response, help, show_tooltips);
                },
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .id_salt("setup-name")
                    .layout(Layout::top_down(Align::Center)),
                |ui| {
                    ui.set_width(col_width);
                    ui.set_max_width(col_width);
                    let label = crate::i18n::ui_label(ui, crate::i18n::tr("Setup name"), |rt| {
                        rt.color(MUTED)
                    });
                    let setup_hint = crate::i18n::tr("Work VPS");
                    let response = ui
                        .add(
                            TextEdit::singleline(&mut form.setup_name)
                                .align(egui::Align2::CENTER_CENTER)
                                .hint_text(crate::i18n::display_body(ui, setup_hint))
                                .char_limit(crate::connection::MAX_SETUP_NAME)
                                .desired_width(ui.available_width().min(FORM_CONTROL_WIDTH)),
                        )
                        .labelled_by(label.id);
                    crate::i18n::set_text_edit_hint(ui, &response, setup_hint);
                    if response.changed() {
                        form.saved = false;
                        form.save_error = None;
                    }
                    track_setup_help(&response, help, show_tooltips);
                },
            );
        },
    );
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
                    egui::Button::new(crate::i18n::rich_widget(ui, remove_lbl, |rt| {
                        rt.color(theme::DANGER_TEXT)
                    }))
                    .min_size(egui::vec2(88.0, 32.0)),
                );
                crate::i18n::set_button_name(ui, &remove_btn, false, remove_lbl);
                if remove_btn.clicked()
                    && let Some(id) = form.setup_id
                {
                    match store.remove_setup(id) {
                        Ok(()) => form.load_setup(store, store.active_id()),
                        Err(problem) => form.save_error = Some(SaveProblem::Setup(problem)),
                    }
                }
                let keep_lbl = crate::i18n::tr("Keep setup");
                let keep_btn = ui.add(
                    egui::Button::new(crate::i18n::display_button(ui, keep_lbl))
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
                egui::Button::new(crate::i18n::display_button(ui, add_lbl))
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
            let removable = !edited
                && form
                    .setup_id
                    .is_some_and(|id| id != store.active_id() && id != DEFAULT_SETUP);
            let remove_lbl = crate::i18n::tr("Remove setup");
            let remove = ui.add_enabled(
                removable,
                egui::Button::new(crate::i18n::display_button(ui, remove_lbl))
                    .min_size(egui::vec2(112.0, 32.0)),
            );
            crate::i18n::set_button_name(ui, &remove, false, remove_lbl);
            let remove = crate::i18n::disabled_hover_text(
                remove,
                crate::i18n::tr(
                    "Load an inactive setup with no unsaved edits to remove it. Default always stays.",
                ),
            );
            track_setup_help(&remove, help, show_tooltips);
            if remove.clicked() {
                form.remove_confirm = !form.remove_confirm;
            }
            let discard_lbl = crate::i18n::tr("Discard edits");
            let discard = ui.add_enabled(
                edited,
                egui::Button::new(crate::i18n::display_button(ui, discard_lbl))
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
        crate::i18n::hover_text(response.clone(), Help::Setup.text().1);
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn render_controls(
        ctx: &egui::Context,
    ) -> (egui::accesskit::NodeId, f64, egui::accesskit::NodeId, f64) {
        let mut store = Store::open(None);
        let mut form = Form::new(&store);
        let mut help = HelpState::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(560.0, 200.0),
                )),
                ..Default::default()
            },
            |ui| {
                ui.set_width(520.0);
                controls(ui, &mut form, &mut store, &mut help, false);
            },
        );
        output.textures_delta.clear();
        let update = output.platform_output.accesskit_update.expect("accesskit");
        let combo = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == egui::accesskit::Role::ComboBox)
            .expect("combo box");
        let edit = update
            .nodes
            .iter()
            .find(|(_, n)| n.role() == egui::accesskit::Role::TextInput)
            .expect("setup name input");
        (
            combo.0,
            combo.1.bounds().expect("combo bounds").x0,
            edit.0,
            edit.1.bounds().expect("edit bounds").x0,
        )
    }

    #[test]
    fn setup_controls_mirror_in_rtl_without_changing_widget_ids() {
        let _lock = crate::i18n::lock_lang_for_test();
        let ctx = egui::Context::default();
        let _ = crate::theme::load_fonts(&ctx);
        crate::theme::apply(&ctx);
        ctx.enable_accesskit();

        let (combo_en, combo_x_en, edit_en, edit_x_en) = {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
            render_controls(&ctx)
        };
        let (combo_he, combo_x_he, edit_he, edit_x_he) = {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
            render_controls(&ctx)
        };

        assert_eq!(
            combo_en, combo_he,
            "ComboBox ID must survive language toggle"
        );
        assert_eq!(edit_en, edit_he, "TextEdit ID must survive language toggle");
        assert!(
            combo_x_en < edit_x_en,
            "LTR: saved setup on left ({combo_x_en} < {edit_x_en})"
        );
        assert!(
            combo_x_he > edit_x_he,
            "RTL: saved setup on right ({combo_x_he} > {edit_x_he})"
        );
    }
}
