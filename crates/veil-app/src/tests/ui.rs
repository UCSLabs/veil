//! Drives the real screens without a window: each test draws frames, finds controls by the
//! name a screen reader gets, and clicks or types as a person would.
//!
//! Invariants:
//! - Nothing here opens a camera, microphone, speaker or socket, or reads this person's own
//!   Veil folder. The app is opened with no folders and no update check.
//! - Clicks go to the control's place on the page, so a control hidden under something else
//!   fails its test.
//! - Time is the harness's own (`STEP` a frame), so pop-ups settle without waiting.

// shortcut: the call's tests use the rest of this harness. They come with their screens, later in
// the UI-01 stack, and this line goes with the last of them.
#![allow(dead_code)]

mod call;
mod chat;
mod connection;
mod effects;
mod home;
mod invite;
mod leaving;
mod nearby;
mod people;
mod phone_home;
mod phone_people;
mod phone_prejoin;
mod prejoin;
mod security;
mod settings;
mod sharing;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use eframe::egui::accesskit::{Node, NodeId, Role, Toggled, TreeUpdate};
use eframe::egui::{self, Event, Modifiers, OutputCommand, PointerButton, Pos2, Vec2, vec2};

use crate::app::{Screen, VeilApp};
use crate::model::{Action, Call, CallStatus, LinkPath, Participant, Waiting};
use crate::parts::layout::{Form, set_form};
use crate::screens::call::CallView;
use crate::screens::panels::Panel;

/// Seconds between frames: longer than egui's animations, so each frame is settled.
const STEP: f64 = 0.5;
/// Frames drawn after an action, for layouts that measure themselves on the first.
const SETTLE: usize = 3;

type Draw = fn(&mut VeilApp, &mut egui::Ui);

/// The app, a page to draw it on, and what the last frame showed.
pub struct Page {
    pub ctx: egui::Context,
    pub app: VeilApp,
    draw: Draw,
    size: Vec2,
    time: f64,
    nodes: Vec<Node>,
    ids: Vec<NodeId>,
    focus: Option<NodeId>,
    painted: Vec<String>,
    /// Where the last frame drew shapes that are not words, and the fill of each box.
    drawn: Vec<(egui::Rect, egui::Color32)>,
    /// The same lines as far as they fit: one that was cut ends in "…".
    visible: Vec<String>,
    commands: Vec<OutputCommand>,
}

impl Page {
    /// The desktop app on Home, in its default window size.
    pub fn desktop() -> Self {
        Self::open(vec2(1280.0, 1000.0), draw_desktop, None)
    }

    /// The desktop app with its settings kept in `folder`. The device key is never saved, as that
    /// asks this person's keychain on Linux and macOS.
    pub fn desktop_in(folder: &Folder) -> Self {
        Self::open(vec2(1280.0, 1000.0), draw_desktop, Some(&folder.0))
    }

    /// The desktop app as it starts for the first time, its settings kept in `folder`.
    pub fn first_start_in(folder: &Folder) -> Self {
        let size = vec2(1280.0, 1000.0);
        Self::start(size, draw_desktop, Some(&folder.0), |_| {})
    }

    /// The phone layout, which only Android picks by itself.
    pub fn phone() -> Self {
        let mut page = Self::open(vec2(412.0, 1100.0), draw_phone, None);
        set_form(&page.ctx, Form::Phone);
        page.settle();
        page
    }

    /// The app once its first run is over.
    fn open(size: Vec2, draw: Draw, folder: Option<&Path>) -> Self {
        Self::start(size, draw, folder, |app| {
            app.name = String::from("Jo");
            app.named = true;
        })
    }

    /// Opens the app, readies it with `ready` and draws its first frames.
    fn start(size: Vec2, draw: Draw, folder: Option<&Path>, ready: fn(&mut VeilApp)) -> Self {
        let ctx = egui::Context::default();
        crate::theme::load_fonts(&ctx).expect("system fonts");
        crate::theme::apply(&ctx);
        ctx.enable_accesskit();
        let mut app = VeilApp::open(&ctx, folder.map(Path::to_path_buf), None, false);
        ready(&mut app);
        app.want_camera = false;
        app.want_mic = false;
        let mut page = Self {
            ctx,
            app,
            draw,
            size,
            time: 0.0,
            nodes: Vec::new(),
            ids: Vec::new(),
            focus: None,
            painted: Vec::new(),
            drawn: Vec::new(),
            visible: Vec::new(),
            commands: Vec::new(),
        };
        page.settle();
        page
    }

    /// Shows `call` with no engine behind it, so what the interface asks for stays in
    /// `Call::outbox`.
    pub fn show_call(&mut self, call: Call) {
        self.app.screen = Screen::Call(Box::new(CallView::new(call, None)));
        self.settle();
    }

    /// Draws one frame with `events`.
    pub fn frame(&mut self, events: Vec<Event>) {
        self.time += STEP;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let (app, draw) = (&mut self.app, self.draw);
        let mut output = self.ctx.run_ui(input, |ui| draw(app, ui));
        output.textures_delta.clear();
        self.painted.clear();
        self.drawn.clear();
        self.visible.clear();
        for shape in &output.shapes {
            collect_places(&shape.shape, &mut self.drawn);
            collect_text(&shape.shape, &mut |galley| {
                self.painted.push(galley.job.text.to_string());
                let rows = galley.rows.iter().map(|row| row.text());
                self.visible.push(rows.collect::<Vec<_>>().join(" "));
            });
        }
        self.commands.append(&mut output.platform_output.commands);
        let update = output.platform_output.accesskit_update;
        self.focus = update.as_ref().map(|update| update.focus);
        let ordered = update.map(in_reading_order).unwrap_or_default();
        (self.ids, self.nodes) = ordered.into_iter().unzip();
    }

    pub fn settle(&mut self) {
        for _ in 0..SETTLE {
            self.frame(Vec::new());
        }
    }

    /// The control or line of text with exactly this name.
    fn node(&self, name: &str) -> Option<&Node> {
        self.nodes
            .iter()
            .find(|node| node.bounds().is_some() && name_of(node) == Some(name))
    }

    /// Whether `text` is on the page: a control's whole name, or part of any painted text.
    pub fn shows(&self, text: &str) -> bool {
        self.node(text).is_some() || self.painted.iter().any(|line| line.contains(text))
    }

    /// What has the keyboard.
    pub fn focused(&self) -> Option<String> {
        let id = self.focus?;
        let (_, node) = self.ids.iter().zip(&self.nodes).find(|(one, _)| **one == id)?;
        name_of(node).map(str::to_owned)
    }

    #[track_caller]
    pub fn expect(&self, text: &str) {
        assert!(
            self.shows(text),
            "{text:?} is not shown in {:?}",
            self.painted
        );
    }

    #[track_caller]
    pub fn expect_none(&self, text: &str) {
        assert!(!self.shows(text), "{text:?} should not be shown");
    }

    /// The middle of the first control or line called `name`.
    #[track_caller]
    pub fn centre(&self, name: &str) -> Pos2 {
        self.places(name)[0]
    }

    /// The whole of the first control called `name`.
    #[track_caller]
    pub fn rect(&self, name: &str) -> egui::Rect {
        let middle = self.centre(name);
        let bounds = self.nodes.iter().filter_map(Node::bounds).map(|b| {
            let corner = |x: f64, y: f64| egui::pos2(x as f32, y as f32);
            egui::Rect::from_min_max(corner(b.x0, b.y0), corner(b.x1, b.y1))
        });
        bounds
            .filter(|rect| rect.center().distance(middle) < 0.1)
            .min_by(|a, b| a.area().total_cmp(&b.area()))
            .expect("just found")
    }

    /// The whole of the heading called `name`, which a row on the page behind may share.
    #[track_caller]
    pub fn heading(&self, name: &str) -> egui::Rect {
        let node = self
            .nodes
            .iter()
            .find(|node| node.role() == Role::Heading && name_of(node) == Some(name));
        let bounds = node.and_then(Node::bounds);
        let b = bounds.unwrap_or_else(|| panic!("no heading named {name:?}"));
        let corner = |x: f64, y: f64| egui::pos2(x as f32, y as f32);
        egui::Rect::from_min_max(corner(b.x0, b.y0), corner(b.x1, b.y1))
    }

    /// The middle of everything called `name`, never empty.
    #[track_caller]
    fn places(&self, name: &str) -> Vec<Pos2> {
        let named = self.nodes.iter().filter(|node| name_of(node) == Some(name));
        let mut named: Vec<_> = named.collect();
        // A control before a line of text with the same words.
        named.sort_by_key(|node| matches!(node.role(), Role::Label | Role::TextRun));
        let places: Vec<_> = named
            .into_iter()
            .filter_map(Node::bounds)
            .map(|b| egui::pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32))
            .collect();
        let names: Vec<_> = self.nodes.iter().filter_map(name_of).collect();
        assert!(!places.is_empty(), "no control named {name:?} in {names:?}");
        let page = egui::Rect::from_min_size(Pos2::ZERO, self.size);
        assert!(
            page.contains(places[0]),
            "{name:?} is off the page: {places:?}"
        );
        places
    }

    /// Whether an icon or other shape is drawn inside `rect`.
    pub fn draws_in(&self, rect: egui::Rect) -> bool {
        let inside = |drawn: egui::Rect| drawn.is_positive() && rect.contains_rect(drawn);
        self.drawn.iter().any(|(drawn, _)| inside(*drawn))
    }

    /// How many accent buttons are on the page.
    pub fn accents(&self) -> usize {
        let accent = |fill: egui::Color32| fill == crate::theme::ACCENT;
        self.drawn.iter().filter(|(_, fill)| accent(*fill)).count()
    }

    /// Whether a switch, tick or choice is on.
    #[track_caller]
    pub fn is_on(&self, name: &str) -> bool {
        let node = self.node(name);
        node.unwrap_or_else(|| panic!("no control named {name:?}"))
            .toggled()
            == Some(Toggled::True)
    }

    #[track_caller]
    pub fn is_disabled(&self, name: &str) -> bool {
        let node = self.node(name);
        node.unwrap_or_else(|| panic!("no control named {name:?}"))
            .is_disabled()
    }

    #[track_caller]
    pub fn click(&mut self, name: &str) {
        let at = self.centre(name);
        self.click_at(at, PointerButton::Primary);
    }

    /// Rests the pointer on a control until its tooltip shows.
    #[track_caller]
    pub fn hover(&mut self, name: &str) {
        let at = self.centre(name);
        self.frame(vec![Event::PointerMoved(at)]);
        self.settle();
    }

    pub fn click_at(&mut self, at: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.settle();
    }

    /// Presses at `from` and lets go at `to`.
    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        for (pos, pressed) in [(from, true), (to, false)] {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.settle();
    }

    /// Turns the wheel at `at`, to the end of what scrolls there.
    pub fn scroll_at(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -2_000.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Modifiers::NONE,
        }]);
        self.settle();
    }

    /// Types into whatever has focus.
    pub fn type_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_owned())]);
        self.settle();
    }

    pub fn press(&mut self, modifiers: Modifiers, key: egui::Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
        self.settle();
    }

    /// The last text put on the clipboard.
    pub fn copied(&self) -> Option<&str> {
        self.commands
            .iter()
            .rev()
            .find_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text.as_str()),
                _ => None,
            })
    }

    #[track_caller]
    pub fn view(&mut self) -> &mut CallView {
        match &mut self.app.screen {
            Screen::Call(view) => view,
            _ => panic!("not in a call"),
        }
    }

    /// What the interface has asked the engine for so far, oldest first.
    #[track_caller]
    pub fn asked(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.view().call.outbox)
    }
}

/// An empty folder for one test, deleted when it goes.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(test: &str) -> Self {
        let name = format!("veil-ui-{test}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temporary folder");
        Self(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn draw_desktop(app: &mut VeilApp, ui: &mut egui::Ui) {
    eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest());
}

/// `App::ui`'s Android branch, for the screens that have a phone layout.
fn draw_phone(app: &mut VeilApp, ui: &mut egui::Ui) {
    match std::mem::replace(&mut app.screen, Screen::Home) {
        Screen::Home => crate::mobile::home(app, ui),
        Screen::PreJoin { host } => {
            app.screen = Screen::PreJoin { host };
            crate::mobile::prejoin(app, ui, host);
        }
        Screen::Call(mut view) => {
            if crate::mobile::call(&mut view, app, ui) {
                app.screen = Screen::Call(view);
            } else {
                app.leave(&view.call);
            }
        }
        Screen::Settings => {
            app.screen = Screen::Settings;
            crate::screens::settings::show(app, ui);
        }
        ended @ Screen::Ended(_) => {
            app.screen = ended;
            crate::screens::ended::show(app, ui);
        }
        Screen::Connection(mut form) => {
            if crate::screens::connection::show(app, ui, &mut form) {
                app.screen = Screen::Connection(form);
            }
        }
    }
    app.diagnostics.ui(&ui.ctx().clone());
}

/// The nodes as a screen reader walks them, so tests do not depend on a hash map's order.
fn in_reading_order(update: TreeUpdate) -> Vec<(NodeId, Node)> {
    let mut nodes: HashMap<NodeId, Node> = update.nodes.into_iter().collect();
    let mut next: Vec<NodeId> = update.tree.map(|tree| tree.root).into_iter().collect();
    let mut ordered = Vec::with_capacity(nodes.len());
    while let Some(id) = next.pop() {
        let Some(node) = nodes.remove(&id) else {
            continue;
        };
        next.extend(node.children().iter().rev());
        ordered.push((id, node));
    }
    ordered
}

fn name_of(node: &Node) -> Option<&str> {
    [node.label(), node.value(), node.placeholder()]
        .into_iter()
        .flatten()
        .find(|name| !name.is_empty())
}

/// Where `shape` is, unless it is words. Icons are text too, in a font of their own.
fn collect_places(shape: &egui::Shape, into: &mut Vec<(egui::Rect, egui::Color32)>) {
    match shape {
        egui::Shape::Text(text) if text.galley.text().contains(char::is_alphanumeric) => {}
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_places(shape, into);
            }
        }
        egui::Shape::Rect(rect) => into.push((shape.visual_bounding_rect(), rect.fill)),
        _ => into.push((shape.visual_bounding_rect(), egui::Color32::TRANSPARENT)),
    }
}

fn collect_text(shape: &egui::Shape, into: &mut impl FnMut(&egui::Galley)) {
    match shape {
        egui::Shape::Text(text) => into(&text.galley),
        egui::Shape::Vec(shapes) => {
            for shape in shapes {
                collect_text(shape, into);
            }
        }
        _ => {}
    }
}

/// A real call that is under way, with `others` in it. Ids count from 1; you are 0.
pub fn live(is_host: bool, others: &[&str]) -> Call {
    let mut call = Call::live("Team call".into(), "Jo", is_host, Instant::now());
    call.status = CallStatus::Live;
    call.invite = String::from("veil:short");
    call.invite_full = String::from("veil:full-invite");
    for (i, name) in others.iter().enumerate() {
        call.participants.push(Participant {
            id: i as u32 + 1,
            name: (*name).to_owned(),
            is_you: false,
            is_host: !is_host && i == 0,
            safety: crate::demo::safety_number(i as u32 + 1),
            path: LinkPath::Direct,
            ..call.participants[0].clone()
        });
    }
    call
}

pub fn waiting(id: u32, name: &str) -> Waiting {
    Waiting {
        id,
        name: name.to_owned(),
        since: Instant::now(),
        safety: crate::demo::safety_number(id),
        verified: false,
    }
}

/// The desktop call with its People panel open.
pub fn hosting(call: Call) -> Page {
    let mut page = Page::desktop();
    page.show_call(call);
    page.view().panel = Some(Panel::People);
    page.settle();
    page
}

/// The call on the phone.
pub fn on_phone(call: Call) -> Page {
    let mut page = Page::phone();
    page.show_call(call);
    page
}
