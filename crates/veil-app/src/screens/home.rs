//! The first screen, on desktop and phone: your name, start a call, or join one with an invite
//! link. With no name yet it is the first run (`home/welcome.rs`).
//!
//! Purpose: the ways into a call, and in a wide window today's meetings and nearby calls in a
//! card beside them (`page::columns`). Settings, a newer Veil and the connection setup, a chip
//! that opens the saved ones (`home_setup.rs`), are in the corners.
//!
//! Invariants:
//! - An invite is checked here (signature, expiry) before any device or network starts, so a
//!   bad link is reported where it was pasted. A short link is checked for its form only: the
//!   invite it stands for is fetched and verified when the call starts.
//! - Every problem kept in `VeilApp::home_error` is on screen: under the name or the link when it
//!   is about them, otherwise on a line of its own.

use eframe::egui::{self, Frame, Id, Layout, Margin, Rect, Ui, UiBuilder, vec2};

use super::home_setup;
use crate::app::{Screen, VeilApp};
use crate::i18n::tr;
use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::parts::field::Field;
use crate::parts::layout::{Form, Lane, across, form, rtl};
use crate::parts::page::{self, Half, Part};
use crate::parts::{notice, text};
use crate::theme::{self, S2, S3, S4, S5, S6, Type};
use crate::update::{self as updater, Install};

mod help;
mod invite_link;
mod name;
mod update;
mod update_words;
mod welcome;

pub(super) use help::{HomeHelp, HomeHelpState, track_help};
pub(crate) use invite_link::check_invite;

const LOGO: f32 = 96.0;
/// The height of what is in the desktop's corners.
const CORNER: f32 = 40.0;
/// Both columns of a wide window.
const WIDE: f32 = 860.0;
const NO_NAME: &str = "Enter your name first.";
const NEW_CALL: &str = "Check your camera and microphone, then start the call and share an invite link. People you invite wait in the lobby until you admit them.";

/// How your name is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Naming {
    /// A name with a pencil, or the first run if there is none.
    #[default]
    Shown,
    /// The first run, until Continue.
    Welcome,
    /// An input in place of the name.
    Editing,
}

/// What is open over Home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    Update,
    /// The saved setups on the phone. The desktop has a menu.
    Setups,
}

/// A link that was refused, and what was said about it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Refused {
    link: String,
    problem: String,
}

/// What Home remembers between frames. It is kept with the window, not in the app.
#[derive(Clone, Debug, Default)]
struct State {
    naming: Naming,
    /// The name's input takes the keyboard on the next frame.
    focus_name: bool,
    over: Option<Over>,
    refused: Option<Refused>,
}

impl State {
    fn id() -> Id {
        Id::unique("veil-home")
    }

    fn edit_name(&mut self) {
        self.naming = Naming::Editing;
        self.focus_name = true;
    }

    /// Whether this is the first run. Typing the name there does not end it; Continue does.
    fn first_run(&mut self, name: &str, form: Form) -> bool {
        if self.naming == Naming::Shown && name.trim().is_empty() {
            self.naming = Naming::Welcome;
            // The phone would open its keyboard over the words.
            self.focus_name = form == Form::Desktop;
        }
        self.naming == Naming::Welcome
    }

    /// Whether `error` is about the link in the field.
    fn is_about_link(&self, error: &str) -> bool {
        self.refused.as_ref().is_some_and(|r| r.problem == error)
    }
}

pub fn show(app: &mut VeilApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if let Some(Err(problem)) = app.log_opener.poll() {
        app.set_localized_home_error(problem.localized());
    }
    let mut state: State = ctx.data(|d| d.get_temp(State::id())).unwrap_or_default();
    forget_old_refusal(app, &mut state);
    let update = update::Update::of(&app.updates);
    if update
        .as_ref()
        .is_some_and(|u| u.install == Install::Started)
    {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    if state.first_run(&app.name, form(&ctx)) {
        first_run(app, ui, &mut state);
    } else {
        home(app, ui, &mut state, update.as_ref());
        over(app, ui, &mut state, update.as_ref());
    }
    ctx.data_mut(|d| d.insert_temp(State::id(), state));
    if matches!(app.screen, Screen::Home) {
        super::calendar::show_quick_join(app, &ctx);
    }
}

/// A new link, pasted here or handed over by Android, takes the refusal of the last one away.
fn forget_old_refusal(app: &mut VeilApp, state: &mut State) {
    let Some(refused) = &state.refused else {
        return;
    };
    let still_said = app.home_error.as_ref() == Some(&refused.problem);
    if still_said && app.invite == refused.link {
        return;
    }
    if still_said {
        app.clear_home_error();
    }
    state.refused = None;
}

fn first_run(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    let focus = std::mem::take(&mut state.focus_name);
    let error = app.home_error.clone();
    let done = welcome::draw(ui, &mut app.name, focus, error.as_deref());
    if done.typed.changed {
        app.clear_home_error();
    }
    if done.demo {
        app.demo = true;
        start(app, true);
        state.focus_name = app.home_error.is_some();
    } else if done.go_on {
        if app.name.trim().is_empty() {
            app.set_localized_home_error(tr(NO_NAME).to_owned());
            state.focus_name = true;
        } else {
            app.clear_home_error();
            state.naming = Naming::Shown;
        }
    }
    if !matches!(app.screen, Screen::Home) {
        state.naming = Naming::Shown;
    }
}

fn home(app: &mut VeilApp, ui: &mut Ui, state: &mut State, update: Option<&update::Update>) {
    let area = ui.available_rect_before_wrap();
    if form(ui.ctx()) == Form::Desktop {
        return desktop(app, ui, state, update, area);
    }
    page::start(ui, "home", page::COLUMN, |ui, part| match part {
        Part::Body => {
            corners(app, ui, state, update, area);
            let chips = if update.is_some() { 2.0 } else { 1.0 };
            ui.add_space(chips * (Form::Phone.target() + S2));
            you(app, ui, state);
        }
        Part::Actions => {
            nearby(app, ui);
            invite_field(app, ui, state);
            let keys = crate::media::lock(&app.keys).problem.clone();
            if let Some(problem) = keys {
                text::coloured(ui, &problem, Type::Small, theme::WARN);
            }
            new_call(app, ui);
        }
    });
}

/// Starting and joining, with today and nearby calls beside them, or under them in a narrow window.
fn desktop(
    app: &mut VeilApp,
    ui: &mut Ui,
    state: &mut State,
    update: Option<&update::Update>,
    area: Rect,
) {
    let wide = page::is_wide(ui, area.width() - 2.0 * S4);
    let width = if wide { WIDE } else { page::COLUMN };
    page::start(ui, "home", width, |ui, part| {
        if part == Part::Actions {
            return;
        }
        corners(app, ui, state, update, area);
        // The corners' own line, so that a low window has nothing under them.
        ui.add_space(CORNER + S2);
        page::columns(ui, 0.45, |ui, half| match half {
            Half::First => {
                you(app, ui, state);
                new_call(app, ui);
                invite_field(app, ui, state);
            }
            Half::Second if wide => {
                let height = ui.available_height();
                Frame::new()
                    .fill(theme::SURFACE)
                    .corner_radius(theme::R_MD)
                    .inner_margin(Margin::same(S5 as i8))
                    .show(ui, |ui| {
                        ui.set_min_height(height - 2.0 * S5);
                        around(app, ui, state, true);
                    });
            }
            Half::Second => around(app, ui, state, false),
        });
    });
}

/// Calls that others started or planned: today's meetings, then what is nearby.
fn around(app: &mut VeilApp, ui: &mut Ui, state: &mut State, in_card: bool) {
    if super::calendar::home_today(app, ui, ui.available_width()) {
        state.edit_name();
    }
    // At the foot of the card, or just below in a narrow window.
    let left = ui.available_height() - Form::Desktop.target() - S3;
    ui.add_space(if in_card { left.max(S2) } else { 0.0 });
    nearby(app, ui);
}

/// Veil's mark and your name.
fn you(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    logo(ui);
    ui.add_space(S5 - S3);
    your_name(app, ui, state);
}

/// Settings, a newer Veil and the connection setup in the top corners. `area` is
/// the page. They stay in place when a small window scrolls.
fn corners(
    app: &mut VeilApp,
    ui: &mut Ui,
    state: &mut State,
    update: Option<&update::Update>,
    area: Rect,
) {
    let form = form(ui.ctx());
    let edge = vec2(form.pick(S6, S4), form.pick(S6, S2));
    let height = form.pick(CORNER, 44.0);
    let strip = Rect::from_min_size(
        area.min + edge,
        vec2((area.width() - 2.0 * edge.x).max(1.0), height),
    );
    super::settings::gear(app, ui, strip);
    let mut lane = Lane::new(strip, 0.0);
    match form {
        Form::Desktop => {
            let start = lane.start(260.0_f32.min(strip.width() * 0.4));
            let place = UiBuilder::new().max_rect(start).layout(across(rtl()));
            let chip = home_setup::chip(&mut ui.new_child(place), &app.connection);
            if let Some(action) = home_setup::menu(ui, &chip, &app.connection) {
                home_setup::apply(app, action);
            }
            lane.end(height + S3);
            // Narrow enough to stay clear of the mark in a small window.
            let mut place = at_end(ui, lane.end(200.0));
            if update.is_some_and(|u| update::chip(&mut place, u).clicked()) {
                state.over = Some(Over::Update);
            }
        }
        Form::Phone => {
            lane.start(height + S2);
            let mut place = at_end(ui, lane.rest());
            if home_setup::chip(&mut place, &app.connection).clicked() {
                state.over = Some(Over::Setups);
            }
            if let Some(update) = update {
                let below = strip.translate(vec2(0.0, height + S2));
                let middle = Layout::top_down(egui::Align::Center);
                let mut place = ui.new_child(UiBuilder::new().max_rect(below).layout(middle));
                if update::chip(&mut place, update).clicked() {
                    state.over = Some(Over::Update);
                }
            }
        }
    }
}

/// A place in `rect` whose content stands at the end of the line.
fn at_end(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(UiBuilder::new().max_rect(rect).layout(across(!rtl())))
}

/// What is open over Home: the update, or the saved setups on the phone.
fn over(app: &mut VeilApp, ui: &Ui, state: &mut State, update: Option<&update::Update>) {
    match (state.over, update) {
        (Some(Over::Update), Some(shown)) => match update::dialog(ui, shown) {
            Some(update::Pressed::Later) => state.over = None,
            Some(update::Pressed::Install) => app.updates.install(shown.version, ui.ctx()),
            Some(update::Pressed::Page) => updater::open(shown.version),
            None => {}
        },
        // It was turned off meanwhile.
        (Some(Over::Update), None) => state.over = None,
        (Some(Over::Setups), _) => {
            let (open, action) = home_setup::sheet(ui, &app.connection);
            if !open || action.is_some() {
                state.over = None;
            }
            if let Some(action) = action {
                home_setup::apply(app, action);
            }
        }
        (None, _) => {}
    }
}

/// Veil's mark, in the middle of the column.
fn logo(ui: &mut Ui) {
    ui.vertical_centered(|ui| crate::logo::show(ui, LOGO, theme::PAGE));
}

fn your_name(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    if state.naming != Naming::Editing {
        if name::shown(ui, &app.name) {
            state.edit_name();
        }
        return;
    }
    let focus = std::mem::take(&mut state.focus_name);
    let error = app.home_error.clone().filter(|e| e == tr(NO_NAME));
    let typed = name::input(ui, &mut app.name, focus, error.as_deref());
    if typed.changed && error.is_some() {
        app.clear_home_error();
    }
    if (typed.left || typed.entered) && !app.name.trim().is_empty() {
        state.naming = Naming::Shown;
    }
}

fn new_call(app: &mut VeilApp, ui: &mut Ui) {
    let button = Button::primary("New call")
        .icon(Icon::Video)
        .hint(NEW_CALL)
        .size(Size::Screen)
        .wide();
    if button.show(ui).clicked() {
        app.demo = false;
        start(app, true);
    }
}

/// The invite link, with Join inside it, and what is wrong with the last one. While the phone's
/// field has nothing to join with, its button pastes.
fn invite_field(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    let form = form(ui.ctx());
    let error = app.home_error.clone().filter(|e| e != tr(NO_NAME));
    let (refusal, other) = match error {
        Some(error) if state.is_about_link(&error) => (Some(error), None),
        other => (None, other),
    };
    let pastes = form == Form::Phone && (app.invite.trim().is_empty() || refusal.is_some());
    let limit = match form {
        Form::Desktop => usize::MAX,
        Form::Phone => veil_security::invite::MAX_LINK_LEN,
    };
    let mut field = Field::new(&mut app.invite, "Paste an invite link")
        .hint("Paste an invite link")
        .error(refusal.as_deref())
        .limit(limit);
    field = if pastes {
        field.submit("Paste", true)
    } else {
        field.submit("Join", true)
    };
    if field.show(ui).submitted {
        if pastes {
            paste(app);
        } else {
            join(app, state);
        }
    }
    if let Some(problem) = other {
        notice::error(ui, &problem);
    }
}

/// Takes the invite from the clipboard. Android's field has no paste of its own.
#[cfg(target_os = "android")]
fn paste(app: &mut VeilApp) {
    match veil_media::ffi::android::paste_text() {
        Ok(value) => app.invite = value,
        Err(error) => app.set_home_error(error.to_string()),
    }
}

#[cfg(not(target_os = "android"))]
fn paste(_: &mut VeilApp) {}

fn join(app: &mut VeilApp, state: &mut State) {
    match check_invite(&app.invite) {
        Ok(invite) => {
            app.joining = Some(invite);
            app.demo = false;
            start(app, false);
        }
        Err(mut problem) => {
            if matches!(app.updates.status(), updater::Status::Available(_)) {
                problem.push(' ');
                problem.push_str(tr(
                    "It may be from a newer Veil: update above, then try again.",
                ));
            }
            state.refused = Some(Refused {
                link: app.invite.clone(),
                problem: problem.clone(),
            });
            app.set_localized_home_error(problem);
        }
    }
}

fn nearby(app: &mut VeilApp, ui: &mut Ui) {
    let keys = app.keys.clone();
    let verified = move |key: &veil_security::PublicId| crate::media::lock(&keys).is_verified(key);
    if let Some(invite) = app.nearby.ui(ui, verified) {
        app.joining = Some(invite);
        app.demo = false;
        start(app, false);
    }
}

pub(crate) fn start(app: &mut VeilApp, host: bool) {
    if app.name.trim().is_empty() {
        app.set_localized_home_error(tr(NO_NAME).to_owned());
        return;
    }
    app.clear_home_error();
    app.nearby.stop();
    app.go_pre_join(host);
}

/// A small text button with no frame.
///
/// shortcut: only the frozen `i18n/tests.rs` still draws it; delete it when that test draws
/// `parts::button::link`.
#[cfg(test)]
pub(crate) fn link(ui: &mut Ui, text: &str, colour: egui::Color32) -> egui::Response {
    let shown = crate::i18n::rich_widget(ui, text, |rt| rt.small().color(colour));
    let resp = ui.add(egui::Button::new(shown).frame(false));
    crate::i18n::set_button_name(ui, &resp, false, text);
    resp
}

#[cfg(all(test, windows))]
mod tests;
