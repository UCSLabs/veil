//! Settings > Connection: your own servers, a fixed port, and opening it on your router.
//!
//! Purpose: edits a copy of the saved [`Settings`]; Save checks every field and keeps them
//! only if all are good (`connection::Store::save`), showing each problem under its field.
//! Back leaves without saving. A field an environment variable replaces says so.
//! `page.rs` draws it, `check_page.rs` the connection check that is reached from it.
//!
//! Invariants:
//! - Only an explicit connection check touches the network; settings apply to the next call.
//! - Short labels: a row says what is in use, its tooltip or open field explains it.

use crate::connection::{DEFAULT_NAME, DEFAULT_SETUP, Field, SaveError, Settings, Store};

mod check;
mod check_page;
mod fields;
mod page;
mod setups;
pub(crate) mod status_row;
#[cfg(test)]
mod tests;

#[cfg(any(test, target_os = "android"))]
pub use page::back;
pub use page::show;
pub(crate) use setups::in_use;

/// Which of the screen's two pages is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Settings,
    Check,
}

/// Where the way back leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    /// It closed a page inside this screen. The edits are kept.
    Stay,
    Settings,
    Home,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum SaveProblem {
    Fields,
    Conflict(&'static str),
    Setup(String),
}

impl SaveProblem {
    fn text(&self) -> String {
        match self {
            Self::Fields => "Changes not saved. Fix the highlighted fields.".into(),
            Self::Conflict(problem) => format!("Changes not saved: {problem}"),
            Self::Setup(problem) => problem.clone(),
        }
    }
}

/// The fields being edited and the outcome of the last Save.
pub struct Form {
    draft: Settings,
    problems: Vec<(Field, String)>,
    saved: bool,
    check: check::Checker,
    view: View,
    /// Opened from Settings, so the way back leads there and not to Home.
    from_settings: bool,
    /// The rows that are open to be typed in.
    open: Vec<Field>,
    /// The first field with something wrong scrolls into view when it is next drawn.
    reveal: bool,
    /// The name box takes the keyboard when it next appears.
    name_next: bool,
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
            view: View::Settings,
            from_settings: false,
            open: Vec::new(),
            reveal: false,
            name_next: false,
            baseline: store.saved.clone(),
            save_error: None,
            setup_id: Some(store.active_id()),
            active_baseline: store.active_id(),
            setup_name: store.active_name().to_owned(),
            baseline_name: store.active_name().to_owned(),
            remove_confirm: false,
        }
    }

    /// The same, opened from Settings.
    pub fn from_settings(store: &Store) -> Self {
        Self {
            from_settings: true,
            ..Self::new(store)
        }
    }

    /// One step back, for the arrow at the top and for Android's own.
    fn back(&mut self) -> Back {
        if self.view == View::Check {
            self.view = View::Settings;
            Back::Stay
        } else if self.from_settings {
            Back::Settings
        } else {
            Back::Home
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

    /// Starts a setup with the values on the page. It exists once it is saved.
    fn new_setup(&mut self) {
        self.setup_id = None;
        self.setup_name.clear();
        self.name_next = true;
        self.remove_confirm = false;
        self.saved = false;
        self.save_error = None;
        self.check.clear();
    }

    /// Keeps what is wrong with the fields, and opens those rows and scrolls to the first, so that
    /// it can be seen.
    fn show_problems(&mut self, problems: Vec<(Field, String)>) {
        for (field, _) in &problems {
            if !self.open.contains(field) {
                self.open.push(*field);
            }
        }
        self.reveal = !problems.is_empty();
        self.problems = problems;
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
                self.show_problems(problems);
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
