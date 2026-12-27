//! Draws Settings > Connection, on the desktop and the phone: the setup, the local network,
//! your servers and your privacy, each a group of rows, and the way to the connection check.
//!
//! Invariants:
//! - While something is not saved, "Unsaved changes" and Save stay in view at the bottom.
//! - Leaving never saves. With unsaved changes the way back is called Cancel.

use eframe::egui::{Frame, Id, Margin, Panel, Ui, accesskit, vec2};

use super::{Form, View, check_page, fields, setups};
use crate::app::{Screen, VeilApp};
use crate::parts::button::{Button, Size, pair};
use crate::parts::layout::{self, column, form as shape, rtl};
use crate::parts::page::Half;
use crate::parts::row::{Row, group};
use crate::parts::{notice, page, text};
use crate::theme::{PAGE, S2, S3, S4, S6, Type, WARN};

const SAVE_HELP: &str = "Save validates the fields and checks that the connection choices can work together. Saved changes apply to your next call.";
const LOCAL_HELP: &str = "Call only devices on connected local networks. Ignores internet servers and router port opening, and disables update checks. Use a full invitation. A request already in flight may finish; restart Veil for a clean local-only session.";
const NEARBY_HELP: &str = "Needs Local only. Devices on this network can find your call and ask for its invitation using the six-digit code on the host's screen. The host still decides who may join.";
const HIDE_HELP: &str = "When you join a call, reach everyone through the call's relay \
     only, so the others never learn your IP address. The relay still sees it, as it sees \
     everyone's. Slightly slower, and the call fails if the relay cannot be reached. Has no \
     effect when you host: your invite carries your addresses. Off by default.";

/// Draws the screen. Returns false when the person leaves it.
pub fn show(app: &mut VeilApp, ui: &mut Ui, form: &mut Form) -> bool {
    form.check
        .refresh(&form.draft, app.connection.saved.local_only);
    if let Some(snapshot) = form.check.snapshot() {
        app.diagnostics.check = Some(snapshot);
    }
    if let Some(report) = form.check.report()
        && app
            .connection
            .summary_config()
            .is_ok_and(|config| report.config == config)
    {
        app.connection.checked = Some(report);
    }
    match form.view {
        View::Settings => settings(app, ui, form),
        View::Check => {
            check_page::show(app, ui, form);
            true
        }
    }
}

fn settings(app: &mut VeilApp, ui: &mut Ui, form: &mut Form) -> bool {
    save_bar(app, ui, form);
    let back = match (form.dirty(), form.from_settings) {
        (true, _) => "Cancel",
        (false, true) => "Settings",
        (false, false) => "Home",
    };
    let before = form.draft.clone();
    let gone = page::page(ui, "connection", "Connection", back, page::WIDE, |ui| {
        if form.saved && !form.dirty() && app.connection.problem.is_none() {
            let line = text::muted(ui, "Saved. Used from your next call.", Type::Secondary);
            announce(ui, line.id);
        } else {
            text::muted(
                ui,
                "Saved changes apply to your next call.",
                Type::Secondary,
            );
        }
        ui.add_space(S2);
        setups::show(ui, form, &mut app.connection);
        ui.add_space(S2);
        page::columns(ui, 0.5, |ui, half| match half {
            Half::First => {
                local_network(ui, form);
                ui.add_space(S2);
                privacy(ui, form);
            }
            Half::Second => {
                fields::servers(ui, form, &app.connection);
                ui.add_space(S2);
                let check = group(ui, |ui| Row::new("Connection check").nav(ui));
                if check.clicked() {
                    form.view = View::Check;
                }
            }
        });
    });
    if form.draft != before {
        form.saved = false;
        form.save_error = None;
    }
    if gone && form.from_settings {
        app.screen = Screen::Settings;
    } else if gone {
        app.go_home();
    }
    !gone
}

/// What is wrong or not saved yet, with Save under it. Nothing at all when there is neither.
fn save_bar(app: &mut VeilApp, ui: &mut Ui, form: &mut Form) {
    let problem = app.connection.problem.as_ref().map(|p| p.localized());
    if !form.dirty() && problem.is_none() {
        return;
    }
    pinned(ui, "save", page::WIDE, |ui| {
        page::columns(ui, 0.5, |ui, half| match half {
            Half::First => unsaved(ui, form, problem.as_deref()),
            Half::Second => save_buttons(app, ui, form),
        });
    });
}

/// What is wrong, or that there is something to save.
fn unsaved(ui: &mut Ui, form: &Form, problem: Option<&str>) {
    if let Some(error) = &form.save_error {
        notice::error(ui, &error.localized());
    } else if form.dirty() {
        text::muted(ui, "Unsaved changes", Type::Small);
    }
    if let Some(problem) = problem {
        let line = text::coloured(ui, problem, Type::Small, WARN);
        announce(ui, line.id);
    }
}

fn save_buttons(app: &mut VeilApp, ui: &mut Ui, form: &mut Form) {
    if !form.dirty() {
        return;
    }
    let save = Button::primary("Save changes")
        .hint(SAVE_HELP)
        .size(Size::Panel);
    let save = if form.edited() {
        let discard = Button::secondary("Discard edits").size(Size::Panel);
        let (discard, save) = pair(ui, discard, save);
        if discard.clicked() {
            let id = form.setup_id.unwrap_or(app.connection.active_id());
            form.load_setup(&app.connection, id);
            return;
        }
        save
    } else {
        save.wide().show(ui)
    };
    if save.clicked() && form.save(&mut app.connection) {
        app.updates
            .set_network_allowed(!app.connection.saved.local_only);
        app.data_use.set(app.connection.saved.data_use);
    }
}

fn local_network(ui: &mut Ui, form: &mut Form) {
    let phone = shape(ui.ctx()) == layout::Form::Phone;
    text::section(ui, "Local network");
    group(ui, |ui| {
        let mut local = Row::new("Local only").hint(LOCAL_HELP);
        if phone {
            local = local.detail("Use the same Wi-Fi or hotspot. No internet helpers.");
        }
        local.switch(ui, &mut form.draft.local_only);
        let mut nearby = Row::new("Discoverable nearby").hint(NEARBY_HELP);
        if !form.draft.local_only {
            nearby = nearby.enabled(false).detail("Turn on Local only first.");
        } else if phone {
            nearby = nearby.detail("Let others find your call while you host.");
        }
        nearby.switch(ui, &mut form.draft.nearby_discovery);
    });
}

fn privacy(ui: &mut Ui, form: &mut Form) {
    let phone = shape(ui.ctx()) == layout::Form::Phone;
    text::section(ui, "Privacy");
    group(ui, |ui| {
        Row::new("Hide my address")
            .detail("When you join. Uses a relay, slightly slower.")
            .hint(HIDE_HELP)
            .switch(ui, &mut form.draft.hide_address);
        let mut router = Row::new("Open a port on my router").hint(super::ROUTER_HELP);
        if form.draft.local_only {
            router = router
                .enabled(false)
                .detail("Router opening is ignored in Local only.");
        } else if phone {
            router = router.detail("Ask your router to make this device reachable.");
        }
        if router.switch(ui, &mut form.draft.open_port).changed() {
            form.draft.asked_open_port = true;
        }
    });
    if form.draft.local_only && form.draft.hide_address {
        notice::error(
            ui,
            "Choose either Local only or Hide my address. Local only has no relay.",
        );
    }
}

/// Asks a screen reader to read a line when it appears, without moving the focus.
pub(super) fn announce(ui: &Ui, id: Id) {
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_live(accesskit::Live::Polite));
}

/// A strip at the bottom of the window, its content `width` wide like the page above it. Draw it
/// before the page, which takes what is left.
pub(super) fn pinned(ui: &mut Ui, id: &str, width: f32, add: impl FnOnce(&mut Ui)) {
    Panel::bottom(Id::unique(("connection-foot", id)))
        .show_separator_line(false)
        .frame(Frame::new().fill(PAGE).inner_margin(Margin {
            left: S4 as i8,
            right: S4 as i8,
            top: S3 as i8,
            bottom: S6 as i8,
        }))
        .show(ui, |ui| {
            let width = shape(ui.ctx()).pick(width, f32::INFINITY);
            narrow(ui, width, add);
        });
}

/// Runs `add` in a column at most `width` wide, in the middle of the space there is.
pub(super) fn narrow(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    let whole = ui.available_width();
    let width = width.min(whole);
    // The same space on both sides, so it does not matter which way the row runs.
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space((whole - width) / 2.0);
        ui.allocate_ui_with_layout(vec2(width, 0.0), column(rtl()), |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = S2;
            add(ui);
        });
    });
}
