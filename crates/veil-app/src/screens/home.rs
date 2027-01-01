//! The first screen, on desktop and phone: your name, start a call, or join one with an invite
//! link. Until you have confirmed a name it is the first run (`home/welcome.rs`).
//!
//! Purpose: the ways into a call, in one column. Settings and a newer Veil are in the corners. The
//! connection setup, a chip that opens the saved ones (`home_setup.rs`), ends the desktop's column
//! (LAY-01) and has a corner of its own on the phone.
//!
//! Invariants:
//! - An invite is checked here (signature, expiry) before any device or network starts, so a
//!   bad link is reported where it was pasted. A short link is checked for its form only: the
//!   invite it stands for is fetched and verified when the call starts.
//! - What is in the corners has a strip of its own, so nothing scrolls under it.
//! - While you change your name on the phone, its input is with the actions, which stay above the
//!   keyboard.
//! - Every problem kept in `VeilApp::home_error` is on screen: under the name or the link when it
//!   is about them, otherwise on a line of its own.

use eframe::egui::{self, Frame, Id, Layout, Panel, Rect, Ui, UiBuilder, vec2};

use super::home_setup;
use crate::app::{Screen, VeilApp};
use crate::icons::Icon;
use crate::parts::button::{Button, Size, centred_link};
use crate::parts::field::Field;
use crate::parts::layout::{Form, Lane, across, form, rtl};
use crate::parts::page::{self, Part};
use crate::parts::{notice, text};
use crate::theme::{self, S2, S3, S4, S5, S6, S8, Type};
use crate::update::{self as updater, Install};

mod invite_link;
mod name;
mod update;
mod welcome;

pub(crate) use invite_link::check_invite;

const LOGO: f32 = 96.0;
/// The height of what is in the desktop's corners.
const CORNER: f32 = 40.0;
const NO_NAME: &str = "Enter your name first.";
const NEW_CALL: &str = "Check your camera and microphone, then start the call and share an invite link. People you invite wait in the lobby until you admit them.";

const JOIN: &str = "Veil checks the link before it opens your camera or connects. You can check your camera and microphone before you ask to join.";

/// How your name is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Naming {
    /// A name with a pencil, or the first run if none is confirmed.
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
    fn first_run(&mut self, name: &str, named: bool, form: Form) -> bool {
        if self.naming == Naming::Shown && (!named || name.trim().is_empty()) {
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
        app.home_error = Some(problem.clone());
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
    if state.first_run(&app.name, app.named, form(&ctx)) {
        first_run(app, ui, &mut state);
    } else {
        home(app, ui, &mut state, update.as_ref());
        over(app, ui, &mut state, update.as_ref());
    }
    ctx.data_mut(|d| d.insert_temp(State::id(), state));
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
        app.home_error = None;
    }
    state.refused = None;
}

fn first_run(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    let focus = std::mem::take(&mut state.focus_name);
    let error = app.home_error.clone();
    let done = welcome::draw(ui, &mut app.name, focus, error.as_deref());
    if done.typed.changed {
        app.home_error = None;
    }
    if done.demo {
        app.demo = true;
        start(app, true);
        state.focus_name = app.home_error.is_some();
    } else if done.go_on {
        if app.name.trim().is_empty() {
            app.home_error = Some(NO_NAME.to_owned());
            state.focus_name = true;
        } else {
            app.home_error = None;
            app.named = true;
            state.naming = Naming::Shown;
        }
    }
    // The demo started, and took the name with it.
    if !matches!(app.screen, Screen::Home) {
        app.named = true;
        state.naming = Naming::Shown;
    }
}

fn home(app: &mut VeilApp, ui: &mut Ui, state: &mut State, update: Option<&update::Update>) {
    corners(app, ui, state, update);
    if form(ui.ctx()) == Form::Desktop {
        return desktop(app, ui, state);
    }
    // Read once: the actions are drawn first and may end the editing.
    let editing = state.naming == Naming::Editing;
    page::start(ui, "home", page::COLUMN, |ui, part| match part {
        Part::Body if editing => logo(ui),
        Part::Body => you(app, ui, state),
        Part::Actions => {
            if editing {
                your_name(app, ui, state);
            }
            nearby(app, ui, state);
            invite_field(app, ui, state);
            let keys = crate::media::lock(&app.keys).problem.clone();
            if let Some(problem) = keys {
                text::coloured(ui, &problem, Type::Small, theme::WARN);
            }
            new_call(app, ui, state);
        }
    });
}

/// Your name, starting and joining, nearby calls and the connection setup, in one column.
fn desktop(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    page::start(ui, "home", page::COLUMN, |ui, part| {
        if part == Part::Actions {
            return;
        }
        you(app, ui, state);
        new_call(app, ui, state);
        invite_field(app, ui, state);
        nearby(app, ui, state);
        ui.add_space(S8 - S3);
        setup(app, ui);
    });
}

/// The connection setup at the end of the column, and the menu it opens.
fn setup(app: &mut VeilApp, ui: &mut Ui) {
    let mirrored = rtl(ui);
    let chip = ui
        .vertical_centered(|ui| home_setup::chip(ui, mirrored, &app.connection))
        .inner;
    if let Some(action) = home_setup::menu(ui, &chip, &app.connection) {
        home_setup::apply(app, action);
    }
}

/// Veil's mark and your name.
fn you(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    logo(ui);
    ui.add_space(S5 - S3);
    your_name(app, ui, state);
}

/// Settings, a newer Veil and, on the phone, the connection setup in the top corners, in a strip
/// over the page.
fn corners(app: &mut VeilApp, ui: &mut Ui, state: &mut State, update: Option<&update::Update>) {
    let (form, mirrored) = (form(ui.ctx()), rtl(ui));
    let edge = vec2(form.pick(S6, S4), form.pick(S6, S2));
    let height = form.pick(CORNER, 44.0);
    // The phone has the update under the other two.
    let rows = if form == Form::Phone && update.is_some() {
        2.0
    } else {
        1.0
    };
    let area = Panel::top("home-corners")
        .show_separator_line(false)
        .resizable(false)
        .exact_size(edge.y + rows * height + (rows - 1.0) * S2)
        .frame(Frame::new().fill(theme::PAGE))
        .show(ui, |ui| ui.max_rect())
        .inner;
    let strip = Rect::from_min_size(
        area.min + edge,
        vec2((area.width() - 2.0 * edge.x).max(1.0), height),
    );
    super::settings::gear(app, ui, strip);
    let mut lane = Lane::new(ui, strip, 0.0);
    match form {
        Form::Desktop => {
            lane.end(height + S3);
            // Narrow enough to stay clear of the mark in a small window.
            let mut place = at_end(ui, lane.end(200.0));
            if update.is_some_and(|u| update::chip(&mut place, mirrored, u).clicked()) {
                state.over = Some(Over::Update);
            }
        }
        Form::Phone => {
            lane.start(height + S2);
            let mut place = at_end(ui, lane.rest());
            if home_setup::chip(&mut place, mirrored, &app.connection).clicked() {
                state.over = Some(Over::Setups);
            }
            if let Some(update) = update {
                let below = strip.translate(vec2(0.0, height + S2));
                let middle = Layout::top_down(egui::Align::Center);
                let mut place = ui.new_child(UiBuilder::new().max_rect(below).layout(middle));
                if update::chip(&mut place, mirrored, update).clicked() {
                    state.over = Some(Over::Update);
                }
            }
        }
    }
}

/// A place in `rect` whose content stands at the end of the line. It runs the other way from the
/// screen, so tell what is drawn in it the screen's own direction.
fn at_end(ui: &mut Ui, rect: Rect) -> Ui {
    ui.new_child(UiBuilder::new().max_rect(rect).layout(across(!rtl(ui))))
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
    let error = app.home_error.clone().filter(|e| e == NO_NAME);
    let typed = name::input(ui, &mut app.name, focus, error.as_deref());
    if typed.changed && error.is_some() {
        app.home_error = None;
    }
    if (typed.left || typed.entered) && !app.name.trim().is_empty() {
        state.naming = Naming::Shown;
    }
}

fn new_call(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    let button = Button::primary("New call")
        .icon(Icon::Video)
        .hint(NEW_CALL)
        .size(Size::Screen)
        .wide();
    if button.show(ui).clicked() {
        begin(app, state, true);
    }
}

/// Starts a call, or joins one. If the name is missing, its input takes the keyboard.
fn begin(app: &mut VeilApp, state: &mut State, host: bool) {
    app.demo = false;
    start(app, host);
    state.focus_name = app.home_error.as_deref() == Some(NO_NAME);
}

/// The invite link, with Join inside it, and what is wrong with the last one. While the phone's
/// field has nothing to join with, its button pastes: when it is empty, and when its link was just
/// refused. Pasting takes the refusal away, so the same link can be tried again. With a link to
/// join, pasting another is a choice under it: the link of the last call is still there.
fn invite_field(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    let form = form(ui.ctx());
    let error = app.home_error.clone().filter(|e| e != NO_NAME);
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
        field.submit("Join", true).submit_hint(JOIN)
    };
    let submitted = field.show(ui).submitted;
    let another =
        form == Form::Phone && !pastes && centred_link(ui, "Paste another link").clicked();
    if submitted || another {
        if pastes || another {
            if refusal.is_some() {
                state.refused = None;
                app.home_error = None;
            }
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
        Err(error) => app.home_error = Some(error.to_string()),
    }
}

#[cfg(not(target_os = "android"))]
fn paste(_: &mut VeilApp) {}

fn join(app: &mut VeilApp, state: &mut State) {
    match check_invite(&app.invite) {
        Ok(invite) => {
            app.joining = Some(invite);
            begin(app, state, false);
        }
        Err(refusal) => {
            let newer = matches!(app.updates.status(), updater::Status::Available(_));
            let problem = refusal.said(newer);
            state.refused = Some(Refused {
                link: app.invite.clone(),
                problem: problem.clone(),
            });
            app.home_error = Some(problem);
        }
    }
}

fn nearby(app: &mut VeilApp, ui: &mut Ui, state: &mut State) {
    let keys = app.keys.clone();
    let verified = move |key: &veil_security::PublicId| crate::media::lock(&keys).is_verified(key);
    if let Some(invite) = app.nearby.ui(ui, verified) {
        app.joining = Some(invite);
        begin(app, state, false);
    }
}

pub(crate) fn start(app: &mut VeilApp, host: bool) {
    if app.name.trim().is_empty() {
        app.home_error = Some(NO_NAME.to_owned());
        return;
    }
    app.home_error = None;
    app.nearby.stop();
    app.go_pre_join(host);
}

#[cfg(all(test, windows))]
mod tests;
