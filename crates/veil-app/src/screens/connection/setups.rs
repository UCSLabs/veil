//! Editing a saved connection never activates it before Save changes.

use super::*;
use crate::parts::layout::chosen_edge;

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
            ui.label(RichText::new("Saved setup").color(MUTED));
            let response = ui
                .add_enabled_ui(!edited, |ui| {
                    egui::ComboBox::from_id_salt("connection-setup")
                        .truncate()
                        .width(ui.available_width().min(FORM_CONTROL_WIDTH))
                        .selected_text(if form.setup_id.is_none() {
                            "New setup"
                        } else {
                            &form.baseline_name
                        })
                        .show_ui(ui, |ui| {
                            for setup in store.setups() {
                                let label = if setup.id == store.active_id() {
                                    format!("{} · Active", setup.name)
                                } else {
                                    setup.name.clone()
                                };
                                let chosen = selected == Some(setup.id);
                                let option =
                                    ui.selectable_value(&mut selected, Some(setup.id), label);
                                if chosen {
                                    chosen_edge(ui.painter(), option.rect, theme::RADIUS);
                                }
                            }
                        })
                        .response
                })
                .inner
                .on_disabled_hover_text("Save or discard edits before loading another setup.");
            track_setup_help(&response, help, show_tooltips);
        });
        columns[1].with_layout(Layout::top_down(Align::Center), |ui| {
            let label = ui.label(RichText::new("Setup name").color(MUTED));
            let response = ui
                .add(
                    TextEdit::singleline(&mut form.setup_name)
                        .align(egui::Align2::CENTER_CENTER)
                        .hint_text("Work VPS")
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
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.label(RichText::new("Remove this setup?").small());
                if ui
                    .add(
                        egui::Button::new(RichText::new("Remove").color(theme::DANGER_TEXT))
                            .min_size(egui::vec2(88.0, 32.0)),
                    )
                    .clicked()
                    && let Some(id) = form.setup_id
                {
                    match store.remove_setup(id) {
                        Ok(()) => form.load_setup(store, store.active_id()),
                        Err(problem) => form.save_error = Some(problem),
                    }
                }
                if ui
                    .add(egui::Button::new("Keep setup").min_size(egui::vec2(88.0, 32.0)))
                    .clicked()
                {
                    form.remove_confirm = false;
                }
            },
        );
        return;
    }
    ui.allocate_ui_with_layout(
        egui::vec2(352.0, 32.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            let add = ui.add_enabled(
                !edited && store.setups().len() < crate::connection::MAX_SETUPS,
                egui::Button::new("New setup").min_size(egui::vec2(112.0, 32.0)),
            );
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
            let remove = ui
                .add_enabled(
                    removable,
                    egui::Button::new("Remove setup").min_size(egui::vec2(112.0, 32.0)),
                )
                .on_disabled_hover_text(
                    "Load an inactive setup with no unsaved edits to remove it. Default always stays.",
                );
            track_setup_help(&remove, help, show_tooltips);
            if remove.clicked() {
                form.remove_confirm = !form.remove_confirm;
            }
            let discard = ui.add_enabled(
                edited,
                egui::Button::new("Discard edits").min_size(egui::vec2(112.0, 32.0)),
            );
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
        response.clone().on_hover_text(Help::Setup.text().1);
    }
}

#[cfg(all(test, windows))]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use crate::parts::layout::Form as Shape;
    use crate::parts::testing::{Bench, chosen_edges, painted};

    #[test]
    fn only_the_loaded_setup_has_an_edge_in_the_open_list() {
        let mut store = Store::open(None);
        let work = crate::connection::Settings::default();
        assert!(store.save_setup(None, "Work", work).is_ok());
        let mut bench = Bench::new(Shape::Desktop, false);
        // A list that is fading in paints its edge half clear.
        bench.ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut form = Form::new(&store);
        let mut help = HelpState::default();
        let mut draw = |ui: &mut egui::Ui| controls(ui, &mut form, &mut store, &mut help, false);
        let found = bench.nodes(&mut draw);
        let list = found.iter().find(|node| node.role == egui::Role::ComboBox);
        bench.click(list.expect("the list of setups").rect.center());
        for _ in 0..3 {
            bench.frame(&mut draw);
        }
        let output = bench.frame(&mut draw);
        let edges = chosen_edges(&output);
        assert_eq!(edges.len(), 1, "{edges:?}");
        let edge = edges[0];
        let (chosen, other) = (painted(&output, "Work · Active"), painted(&output, "Default"));
        assert!(edge.contains_rect(chosen.expect("the loaded setup")));
        assert!(!edge.intersects(other.expect("the other setup")));
    }
}
