//! How nearby calls look: their place in Home's column, the host's code, and the question before
//! joining. One set of functions for desktop and phone.
//!
//! Each function takes only what it shows and returns what was pressed, so a test needs no app
//! and no network.
//!
//! Invariant: a call in the list and a host you have not verified both say so on screen, in
//! words, not only in a tooltip.

use eframe::egui::{self, ScrollArea, Sense, Ui, accesskit, vec2};
use veil_net::nearby::{Code, Found};

use super::{Problem, digits};
use crate::icons::Icon;
use crate::parts::button::{Button, link, pair};
use crate::parts::hint;
use crate::parts::layout::{across, bar, column, form, rtl};
use crate::parts::overlay::{DIALOG, overlay};
use crate::parts::row::{Row, group};
use crate::parts::text;
use crate::theme::{self, MUTED, S1, S2, S3, Type};

const SEARCH_HINT: &str = "Looks for calls on the same Wi-Fi or hotspot for 20 seconds. \
                           Hosts turn on nearby discovery in Connection.";
const PICK_HINT: &str = "Ask this host for an invite. Nearby calls are unverified, and the \
                         host still admits you.";
const UNVERIFIED_HINT: &str = "You have not verified this host. Anyone on this network can \
                               announce a call, so continue only if you expect it.";
const NOTHING: &str = "No nearby calls found. The host must turn on nearby discovery.";
/// The icon or spinner before a line in the middle of the column.
const MARK: f32 = 16.0;
/// The sign over the question before joining.
const SIGN: f32 = 30.0;
/// Rows in view before the list scrolls. The half shows that there is more. Anyone on the
/// network can announce a call, so a flood of them must not push Home's own buttons away.
const ROWS: f32 = 3.5;

/// What the place on Home shows.
pub(super) struct Shown<'a> {
    pub searching: bool,
    pub fetching: bool,
    /// A search has ended and there is no call to show.
    pub nothing: bool,
    pub calls: &'a [Found],
    pub problem: Option<&'a Problem>,
}

/// What was pressed there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Pressed {
    Find,
    Stop,
    Pick(Found),
}

/// How a question was answered. Closing it is always `No`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer<T> {
    Yes(T),
    No,
}

/// Nearby calls in Home's column: a link to look for them, then the search, then what it found.
pub(super) fn slot(ui: &mut Ui, shown: &Shown<'_>) -> Option<Pressed> {
    let width = ui.available_width();
    let draw = |ui: &mut Ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = S2;
        let pressed = if shown.fetching {
            busy(ui, "Getting invite…", "Asking the host for the invitation.")
        } else if !shown.calls.is_empty() {
            list(ui, shown)
        } else if shown.searching {
            busy(ui, "Searching…", SEARCH_HINT)
        } else {
            find(ui)
        };
        if shown.nothing {
            announce(&text::centred(ui, NOTHING, Type::Small, MUTED));
        }
        if let Some(problem) = shown.problem {
            let line = text::centred(ui, problem.say, Type::Small, theme::DANGER_TEXT);
            announce(&line);
            // On screen, as a tooltip cannot be reached by keyboard or by touch.
            text::centred(ui, &problem.why, Type::Small, MUTED);
        }
        pressed
    };
    // Centring starts a layout of its own, so the reading direction is read before it.
    let reading = column(rtl(ui));
    ui.vertical_centered(|ui| {
        ui.allocate_ui_with_layout(vec2(width, 0.0), reading, draw)
            .inner
    })
    .inner
}

/// Asks a screen reader to read a line when it appears, without moving the focus.
fn announce(line: &egui::Response) {
    line.ctx.accesskit_node_builder(line.id, |node| {
        node.set_live(accesskit::Live::Polite);
    });
}

/// A row `width` wide in reading order: at the start of the desktop's column, under its headings,
/// and in the middle of the phone's.
fn middle<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let form = form(ui.ctx());
    bar(ui, form.target(), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(
            form.pick(0.0, (ui.available_width() - width) / 2.0)
                .max(0.0),
        );
        add(ui)
    })
}

/// The width of `label` as a link or a quiet line, without the link's own margins.
fn width_of(ui: &Ui, label: &str) -> f32 {
    text::line(ui, label, Type::Secondary, f32::INFINITY)
        .size()
        .x
}

fn find(ui: &mut Ui) -> Option<Pressed> {
    let words = width_of(ui, "Find nearby calls");
    let pressed = middle(ui, MARK + words + 2.0 * S2, |ui| {
        let size = vec2(MARK, ui.available_height());
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        Icon::Signal.paint(ui.painter(), rect.center(), MARK, theme::LINK);
        hint::on(link(ui, "Find nearby calls"), SEARCH_HINT).clicked()
    });
    pressed.then_some(Pressed::Find)
}

/// Work in progress on one line, with the way out of it.
fn busy(ui: &mut Ui, label: &str, hint: &str) -> Option<Pressed> {
    let cancel = width_of(ui, "Cancel") + 2.0 * S2;
    let width = MARK + S2 + width_of(ui, label) + S2 + cancel;
    let stopped = middle(ui, width, |ui| {
        ui.add(egui::Spinner::new().size(MARK).color(theme::LINK));
        ui.add_space(S2);
        let line = text::muted(ui, label, Type::Secondary);
        announce(&line);
        line.on_hover_text(hint);
        ui.add_space(S2);
        link(ui, "Cancel").clicked()
    });
    stopped.then_some(Pressed::Stop)
}

/// The calls found. Each opens the question for its host's code.
fn list(ui: &mut Ui, shown: &Shown<'_>) -> Option<Pressed> {
    let mut pressed = None;
    bar(ui, form(ui.ctx()).target(), |ui| {
        let row = ui.max_rect();
        text::section(ui, "Nearby calls");
        let end = egui::UiBuilder::new()
            .max_rect(row)
            .layout(across(!rtl(ui)));
        let mut corner = ui.new_child(end);
        if shown.searching {
            if hint::on(link(&mut corner, "Stop"), "Stop searching").clicked() {
                pressed = Some(Pressed::Stop);
            }
        } else if hint::on(link(&mut corner, "Find nearby calls"), SEARCH_HINT).clicked() {
            pressed = Some(Pressed::Find);
        }
    });
    group(ui, |ui| {
        let most = ui.spacing().interact_size.y * ROWS;
        ScrollArea::vertical()
            .id_salt("nearby-calls")
            .max_height(most)
            // Home's column gives no height of its own, which would cut the list to one row.
            .min_scrolled_height(most)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.with_layout(column(rtl(ui)), |ui| {
                    for found in shown.calls {
                        let row = Row::new(&title(found))
                            .icon(Icon::Signal)
                            .hint(PICK_HINT)
                            .nav(ui);
                        if row.gained_focus() {
                            row.scroll_to_me(None);
                        }
                        if row.clicked() {
                            pressed = Some(Pressed::Pick(found.clone()));
                        }
                    }
                });
            });
    });
    let line = "Nearby calls are unverified. The host still admits you.";
    text::centred(ui, line, Type::Small, MUTED);
    pressed
}

/// A call's temporary label. The network says nothing about its title or its host.
fn title(found: &Found) -> String {
    format!("Call {label}", label = found.label())
}

/// Asks for the code on the host's screen. `focus` is true until its boxes have the keyboard.
pub(super) fn code(
    ui: &Ui,
    found: &Found,
    typed: &mut String,
    focus: &mut bool,
) -> Option<Answer<Code>> {
    let mut answer = None;
    let open = overlay(ui, "nearby-code", &title(found), "Close", DIALOG, |ui| {
        let line = "Type the code on the host's screen.";
        text::centred(ui, line, Type::Secondary, MUTED);
        let entered = digits::show(ui, typed, focus);
        let code = Code::parse(typed);
        ui.add_space(S3);
        let (cancel, get) = pair(
            ui,
            Button::secondary("Cancel"),
            Button::primary("Get invite")
                .enabled(code.is_some())
                .hint("Type all six digits of the code on the host's screen."),
        );
        if cancel.clicked() {
            answer = Some(Answer::No);
        } else if (get.clicked() || entered)
            && let Some(code) = code
        {
            answer = Some(Answer::Yes(code));
        }
    });
    if open { answer } else { Some(Answer::No) }
}

/// Says which call this is and whether the person verified its host, and asks before joining it.
pub(super) fn confirm(ui: &Ui, found: &Found, verified: bool) -> Option<Answer<()>> {
    let mut answer = None;
    let open = overlay(
        ui,
        "nearby-confirm",
        "Before you join",
        "Close",
        DIALOG,
        |ui| {
            let (sign, colour) = if verified {
                (Icon::Shield, theme::SPEAKING)
            } else {
                (Icon::Warn, theme::WARN)
            };
            let row = vec2(ui.available_width(), SIGN);
            let (rect, _) = ui.allocate_exact_size(row, Sense::hover());
            sign.paint(ui.painter(), rect.center(), SIGN, colour);
            ui.add_space(S1);
            text::centred(ui, &title(found), Type::Secondary, MUTED);
            let hint = if verified {
                let line = text::centred_heading(ui, "Verified host", Type::Bar);
                announce(&line);
                let detail = "This host is a device you verified.";
                text::centred(ui, detail, Type::Secondary, MUTED);
                "Go to the pre-join screen for this call. The host still admits you."
            } else {
                let line = text::centred_heading(ui, "You have not verified this host", Type::Bar);
                announce(&line);
                let detail =
                    "Anyone on this network can announce a call. The host still admits you.";
                text::centred(ui, detail, Type::Secondary, MUTED);
                UNVERIFIED_HINT
            };
            ui.add_space(S3);
            let (cancel, go) = pair(
                ui,
                Button::secondary("Cancel"),
                Button::primary("Continue").hint(hint),
            );
            if cancel.clicked() {
                answer = Some(Answer::No);
            } else if go.clicked() {
                answer = Some(Answer::Yes(()));
            }
        },
    );
    if open { answer } else { Some(Answer::No) }
}
