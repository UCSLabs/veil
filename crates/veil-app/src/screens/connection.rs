//! Settings > Connection: your own servers, a fixed port, and opening it on your router.
//!
//! Purpose: edits a copy of the saved [`Settings`]; Save checks every field and keeps them
//! only if all are good (`connection::Store::save`), showing each problem under its field.
//! Back leaves without saving. A field an environment variable replaces says so.
//!
//! Invariants:
//! - Only an explicit connection check touches the network; settings apply to the next call.
//! - Short labels, detail in the contextual helper (tooltips on narrow windows).

use crate::connection::{DEFAULT_NAME, DEFAULT_SETUP, Field, SaveError, Settings, Store};

mod check;
mod fields;
mod page;
mod setups;
#[cfg(test)]
mod tests;

pub use page::show;

#[derive(Clone, Debug, PartialEq, Eq)]
enum SaveProblem {
    Fields,
    Conflict(&'static str),
    Setup(String),
}

impl SaveProblem {
    fn localized(&self) -> String {
        match self {
            Self::Fields => {
                crate::i18n::tr("Changes not saved. Fix the highlighted fields.").into()
            }
            Self::Conflict(problem) => crate::i18n::trf(
                "Changes not saved: {problem}",
                &[("problem", crate::i18n::tr(problem))],
            ),
            Self::Setup(problem) => crate::i18n::tr(problem).into(),
        }
    }
}

/// The fields being edited and the outcome of the last Save.
pub struct Form {
    draft: Settings,
    problems: Vec<(Field, String)>,
    saved: bool,
    check: check::Checker,
    results_open: bool,
    baseline: Settings,
    save_error: Option<SaveProblem>,
    setup_id: Option<u64>,
    active_baseline: u64,
    setup_name: String,
    baseline_name: String,
    remove_confirm: bool,
}

impl Form {
    pub fn new(store: &Store) -> Self {
        Self {
            draft: store.saved.clone(),
            problems: Vec::new(),
            saved: false,
            check: check::Checker::default(),
            results_open: false,
            baseline: store.saved.clone(),
            save_error: None,
            setup_id: Some(store.active_id()),
            active_baseline: store.active_id(),
            setup_name: store.active_name().to_owned(),
            baseline_name: store.active_name().to_owned(),
            remove_confirm: false,
        }
    }
    fn dirty(&self) -> bool {
        self.edited() || self.setup_id != Some(self.active_baseline)
    }

    fn edited(&self) -> bool {
        self.draft != self.baseline
            || self.setup_name != self.baseline_name
            || self.setup_id.is_none()
    }

    fn load_setup(&mut self, store: &Store, id: u64) {
        if let Some(setup) = store.setups().iter().find(|s| s.id == id) {
            self.draft = setup.settings.clone();
            self.baseline = self.draft.clone();
            self.setup_name = setup.name.clone();
            self.baseline_name = setup.name.clone();
            self.setup_id = Some(id);
            self.problems.clear();
            self.save_error = None;
            self.saved = false;
            self.remove_confirm = false;
            self.check.clear();
        }
    }

    fn save(&mut self, store: &mut Store) -> bool {
        // Default keeps blank servers and its name: servers or a new name saved from it make
        // a new setup, so the defaults stay one load away.
        let renamed = !self.setup_name.trim().eq_ignore_ascii_case(DEFAULT_NAME);
        let id = match self.setup_id {
            Some(DEFAULT_SETUP) if renamed => None,
            id => id,
        };
        match store.save_setup(id, &self.setup_name, self.draft.clone()) {
            Ok(()) => {
                self.baseline = store.saved.clone();
                self.setup_id = Some(store.active_id());
                self.active_baseline = store.active_id();
                self.setup_name = store.active_name().to_owned();
                self.baseline_name = self.setup_name.clone();
                self.problems.clear();
                self.save_error = None;
                self.saved = true;
                self.remove_confirm = false;
                true
            }
            Err(SaveError::Fields(problems)) => {
                self.problems = problems;
                self.save_error = Some(SaveProblem::Fields);
                self.saved = false;
                false
            }
            Err(SaveError::Conflict(problem)) => {
                self.save_error = Some(SaveProblem::Conflict(problem));
                self.saved = false;
                false
            }
            Err(SaveError::Setup(problem)) => {
                self.save_error = Some(SaveProblem::Setup(problem));
                self.saved = false;
                false
            }
        }
    }
}

/// The router setting's tooltip, also used by the question before the first hosted call.
pub const ROUTER_HELP: &str = "While you host a call, Veil asks your router (UPnP, NAT-PMP or \
     PCP) to open the call's UDP port, and the UDP port guests use to reach each other, so \
     people on the internet can join. Two ports, for that call only: renewed while it runs, \
     removed when it ends. With your own rendezvous set, only the call's port is opened. \
     Your router must allow this; if it does not, Veil shows what to do instead.";
