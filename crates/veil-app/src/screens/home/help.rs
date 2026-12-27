//! The names of the tools that show help beside them. Home no longer does: its explanations are
//! tooltips.
//!
//! shortcut: only the old grid of tools (`home_tools.rs`) still reports to this; delete the file
//! once Settings (#173) no longer calls it.

/// Which tool the pointer or the keyboard is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::screens) enum HomeHelp {
    #[default]
    Welcome,
    Demo,
    Connection,
    DeviceKey,
    NewKey,
    Logs,
    Updates,
}

pub(in crate::screens) type HomeHelpState = crate::widgets::HelpState<HomeHelp>;

pub(in crate::screens) fn track_help(
    response: &eframe::egui::Response,
    help: HomeHelp,
    state: &mut HomeHelpState,
) {
    state.track(response, help);
}
