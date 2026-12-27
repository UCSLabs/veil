//! Saving, setups and the size of the cards.

mod flow_tests {
    use super::super::*;

    #[test]
    fn activating_a_loaded_setup_clears_its_pending_removal() {
        let mut store = Store::open(None);
        let original = store.active_id();
        assert!(
            store
                .save_setup(None, "Work VPS", Settings::default())
                .is_ok()
        );
        let selected = store.active_id();
        assert!(store.activate(original).is_ok());
        let mut form = Form::new(&store);
        form.load_setup(&store, selected);
        assert!(form.dirty() && !form.edited());
        form.remove_confirm = true;

        assert!(form.save(&mut store));
        assert_eq!(store.active_id(), selected);
        assert!(!form.remove_confirm);
        assert!(!form.dirty());
        assert_eq!(store.setups().len(), 2);
    }

    #[test]
    fn loading_a_setup_is_only_a_draft_until_saved() {
        let mut store = Store::open(None);
        let default_id = store.active_id();
        let work = Settings {
            local_only: true,
            ..Settings::default()
        };
        assert!(store.save_setup(None, "Work VPS", work.clone()).is_ok());
        let work_id = store.active_id();
        assert!(store.activate(default_id).is_ok());
        let mut form = Form::new(&store);
        form.load_setup(&store, work_id);
        assert!(form.dirty() && !form.edited());
        assert_eq!(store.active_id(), default_id);
        assert!(!store.saved.local_only);
        assert_eq!(form.draft, work);
        form.setup_name = "Work network".into();
        assert!(form.save(&mut store));
        assert_eq!(store.active_id(), work_id);
        assert_eq!(store.active_name(), "Work network");
        assert!(!form.dirty());
    }

    #[test]
    fn failed_validation_preserves_the_unsaved_draft() {
        let mut store = Store::open(None);
        let mut form = Form::new(&store);
        form.draft.port = "70000".into();
        assert!(!form.save(&mut store));
        assert!(form.dirty());
        assert!(form.problems.iter().any(|(field, _)| *field == Field::Port));
        assert_eq!(store.saved, Settings::default());

        form.draft.port = "7710".into();
        // Default keeps blank fields: the port needs a setup of its own.
        assert!(!form.save(&mut store));
        assert!(form.save_error.is_some());
        assert_eq!(store.saved, Settings::default());
        form.setup_name = "Home".into();
        assert!(form.save(&mut store));
        assert!(!form.dirty());
        assert!(form.problems.is_empty() && form.save_error.is_none());
        assert_ne!(store.active_id(), DEFAULT_SETUP);
        assert_eq!(store.setups()[0].settings, Settings::default());
    }

    #[test]
    fn privacy_conflict_keeps_both_choices_until_the_user_resolves_it() {
        let mut store = Store::open(None);
        let mut form = Form::new(&store);
        form.draft.local_only = true;
        form.draft.hide_address = true;
        assert!(!form.save(&mut store));
        assert!(form.dirty() && form.draft.local_only && form.draft.hide_address);
        assert_eq!(store.saved, Settings::default());
        form.draft.hide_address = false;
        assert!(form.save(&mut store));
        assert!(!form.dirty());
        assert!(store.saved.local_only && !store.saved.hide_address);
    }
}

#[cfg(windows)]
#[allow(clippy::expect_used)]
mod layout_tests {
    use super::super::fields::Help;
    use super::super::page::{CONNECTION_FORM_WIDTH, connection_helper, settings};
    use super::super::*;
    use crate::theme::{self, HELP_WIDTH, PAGE_COLUMN_GAP};
    use crate::widgets::HelpState;
    use eframe::egui::{self, Align, Layout};

    #[test]
    fn cards_fit_default_window_for_every_help_topic_and_results_state() {
        let ctx = egui::Context::default();
        theme::load_fonts(&ctx).expect("Windows UI fonts");
        theme::apply(&ctx);
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let topics = [
            Help::Overview,
            Help::LocalOnly,
            Help::Nearby,
            Help::Router,
            Help::Hide,
            Help::Field(Field::Rendezvous),
            Help::Field(Field::Forwarder),
            Help::Field(Field::Advertise),
            Help::Field(Field::Port),
            Help::Save,
            Help::Back,
            Help::Cancel,
        ];
        for (saved_local, conflict) in [(false, false), (true, false), (false, true)] {
            for has_results in [false, true] {
                for topic in topics {
                    let mut form = Form::new(&Store::open(None));
                    form.draft.local_only = conflict;
                    form.draft.hide_address = conflict;
                    if has_results {
                        form.check.result = Some(Vec::new());
                    }
                    let mut measured = None;
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(viewport),
                            ..Default::default()
                        },
                        |ui| {
                            let mut left = ui.new_child(
                                egui::UiBuilder::new()
                                    .id_salt("measure-form")
                                    .max_rect(egui::Rect::from_min_size(
                                        egui::pos2(24.0, 24.0),
                                        egui::vec2(CONNECTION_FORM_WIDTH, 700.0),
                                    ))
                                    .layout(Layout::top_down(Align::Center)),
                            );
                            let settings = settings(
                                &mut left,
                                &mut form,
                                CONNECTION_FORM_WIDTH,
                                &mut HelpState::default(),
                                false,
                                &mut Store::open(None),
                            );
                            let right_rect = egui::Rect::from_min_size(
                                settings.rect.right_top() + egui::vec2(PAGE_COLUMN_GAP, 0.0),
                                egui::vec2(HELP_WIDTH, settings.rect.height()),
                            );
                            let mut right = ui.new_child(
                                egui::UiBuilder::new()
                                    .id_salt("measure-helper")
                                    .max_rect(right_rect)
                                    .layout(Layout::top_down(Align::Center)),
                            );
                            let helper = connection_helper(
                                &mut right,
                                &mut form,
                                topic,
                                right_rect.height(),
                                saved_local,
                            );
                            measured = Some((settings.rect.height(), helper.rect.height()));
                        },
                    );
                    output.textures_delta.clear();
                    let (left, right) = measured.expect("measured cards");
                    assert!(
                        (left - right).abs() < 1.0,
                        "card heights differ: {left} / {right}; results={has_results}, saved_local={saved_local}, conflict={conflict}, topic={topic:?}"
                    );
                    // Allow 130 points for the heading, gaps, actions and status line.
                    assert!(
                        left.max(right) + 130.0 <= 752.0,
                        "default window would overflow: cards={left}/{right}, topic={topic:?}, local={saved_local}, conflict={conflict}"
                    );
                }
            }
        }
    }
}
