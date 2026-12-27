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
