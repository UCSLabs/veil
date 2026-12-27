//! The floating "you are sharing" bar, shown over other apps until hidden or stopped.
//!
//! Purpose: says that you are sharing, what, and whether your computer's sound goes with it,
//! wherever you are working. It lets you move the bar by its handle, change what you share,
//! hide the bar or stop. While the share includes computer sound, it also has a switch (mute
//! for everyone), a volume and the level going out.
//!
//! Layout: one row of groups split by thin dividers: handle and status, then sound, then
//! Change, Hide and Stop last. [`Widths`] measures the words, and the window is sized to them.
//!
//! Invariants:
//! - On Windows the bar is kept out of screen captures, so people watching a share of the whole
//!   screen do not see it. You still do.
//! - Change only opens the picker. What you share stays the same until you choose something
//!   else, and Cancel leaves it alone. Those watching never see the picker (`share.rs`).
//! - Closing the bar's window hides it. Only Stop stops the share.
//!
//! shortcut: the bar assumes the screen holding Veil starts at the desktop's origin, so on some
//! multi-screen layouts it opens on another screen. It can be dragged.
//! shortcut: the window has square corners, as egui clears every window alike; round them when
//! a window can have its own clear colour.

use std::time::Duration;

use eframe::egui::{
    self, CursorIcon, Id, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, ViewportBuilder,
    ViewportCommand, ViewportId, WidgetInfo, pos2, vec2,
};

use crate::app::VeilApp;
use crate::parts::button::{Button, Size};
use crate::parts::layout::{Lane, across, form, rtl};
use crate::parts::switch;
use crate::parts::text::{self, Place};
use crate::screens::call_menus::percent;
use crate::screens::share::dock::{button_width, divider, slot, sound_switch, sound_width};
use crate::screens::share::what::{self, What};
use crate::share::{ShareBar, SoundState};
use crate::theme::{self, MUTED, S1, S2, S3, S5, TEXT, Type};
use crate::volume::SPEAKER_MAX;

/// Also how the window is found to keep it out of captures.
const TITLE: &str = "Veil is sharing your screen";
/// The least height of the row, and the space above and below it.
const ROW_H: f32 = 36.0;
const EDGE: f32 = S2;
const HANDLE_W: f32 = 18.0;
const DOT: f32 = 10.0;
const DIVIDER_H: f32 = 28.0;
/// A divider and the space either side of it.
const DIVIDER_W: f32 = 1.0 + 2.0 * S3;
const LEVEL_W: f32 = 80.0;
/// The level going out: six bars, each taller than the last.
const BARS: usize = 6;
const BAR_W: f32 = 4.0;
const BAR_GAP: f32 = 2.0;
const METER_W: f32 = BARS as f32 * (BAR_W + BAR_GAP) - BAR_GAP;
const RETRY: Duration = Duration::from_millis(100);

/// The computer sound going out with the share.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sound {
    muted: bool,
    level: f32,
    /// How loud it is now, 0 to 1.
    meter: f32,
}

impl Sound {
    /// `None` where the share does not include sound.
    fn of(state: &SoundState) -> Option<Self> {
        state.is_on().then(|| Self {
            muted: state.muted(),
            level: state.level(),
            meter: state.meter(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pressed {
    Drag,
    Mute(bool),
    Level(f32),
    Change,
    Hide,
    Stop,
}

/// The width of each group, from its words.
struct Widths {
    status: f32,
    sound: f32,
    buttons: f32,
    height: f32,
}

impl Widths {
    fn of(ui: &Ui, what: What, with_sound: bool) -> Self {
        let status = text::line(ui, what.words(), Type::Button, f32::INFINITY).size();
        let sound = if with_sound {
            let switch = sound_width(ui, crate::i18n::tr("Sound"));
            switch + S2 + LEVEL_W + S2 + METER_W
        } else {
            let off = text::line(
                ui,
                crate::i18n::tr("Sound off"),
                Type::Secondary,
                f32::INFINITY,
            );
            off.size().x.ceil()
        };
        let buttons = ["Change", "Hide", "Stop"].map(|b| button_width(ui, crate::i18n::tr(b)));
        Self {
            status: DOT + S2 + status.x.ceil(),
            sound,
            buttons: buttons.iter().sum::<f32>() + 2.0 * S2,
            height: ROW_H.max(status.y + 2.0 * S2),
        }
    }

    /// The bar window's size: the row and its edges.
    fn window(&self) -> egui::Vec2 {
        let row = HANDLE_W + S1 + self.status + self.sound + self.buttons + 2.0 * DIVIDER_W;
        vec2(row + 2.0 * S3, self.height + 2.0 * EDGE)
    }
}

pub fn show(app: &VeilApp, ctx: &egui::Context) {
    if !app.share.is_sharing() || app.share.bar_hidden() || ctx.embed_viewports() {
        return;
    }
    let what = what::current(ctx);
    // Only for measuring: nothing is drawn with it.
    let measure = Ui::new(
        ctx.clone(),
        Id::unique("veil-share-bar-measure"),
        UiBuilder::new().invisible(),
    );
    let size = Widths::of(&measure, what, app.share.sound.state().is_on()).window();
    let monitor = ctx
        .input(|i| i.viewport().monitor_size)
        .unwrap_or(vec2(1_920.0, 1_080.0));
    let title = crate::i18n::tr(TITLE);
    let builder = ViewportBuilder::default()
        .with_title(title)
        .with_inner_size(size)
        .with_position(pos2((monitor.x - size.x) / 2.0, S5))
        .with_decorations(false)
        .with_resizable(false)
        .with_taskbar(false)
        .with_always_on_top();
    let control = app.share.bar();
    ctx.show_viewport_deferred(
        ViewportId::from_hash_of("veil-share-bar"),
        builder,
        move |ui, _class| contents(ui, &control, what),
    );
}

/// The bar's window: draws the bar and does what was pressed.
fn contents(ui: &mut Ui, control: &ShareBar, what: What) {
    let ctx = ui.ctx().clone();
    if control.keep_out_of_capture(crate::i18n::tr(TITLE)) {
        ctx.request_repaint_after(RETRY);
    }
    let sound = Sound::of(control.sound());
    if sound.is_some() {
        // The level moves only while it is drawn again.
        ctx.request_repaint_after(Duration::from_millis(200));
    }
    let mut close = ui.input(|i| i.viewport().close_requested());
    match draw(ui, what, sound) {
        None => {}
        Some(Pressed::Drag) => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
        Some(Pressed::Mute(muted)) => control.sound().set_muted(muted),
        Some(Pressed::Level(level)) => control.sound().set_level(level),
        Some(Pressed::Change) => {
            control.change();
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            ctx.request_repaint_of(ViewportId::ROOT);
        }
        Some(Pressed::Hide) => close = true,
        Some(Pressed::Stop) => {
            control.stop();
            close = true;
        }
    }
    if close {
        control.hide();
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        ctx.request_repaint_of(ViewportId::ROOT);
    }
}

/// One frame of the bar across the whole of `ui`, and what was pressed.
fn draw(ui: &mut Ui, what: What, sound: Option<Sound>) -> Option<Pressed> {
    let frame = egui::Frame::new()
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::LINE));
    egui::CentralPanel::default()
        .frame(frame)
        .show(ui, |ui| {
            let widths = Widths::of(ui, what, sound.is_some());
            let size = ui.available_size();
            ui.allocate_ui_with_layout(size, across(rtl()), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.add_space(S3);
                let mut pressed = None;
                let grip = handle(ui);
                ui.add_space(S1);
                let label = status(ui, what, &widths);
                if grip.drag_started() || label.drag_started() {
                    pressed = Some(Pressed::Drag);
                }
                split(ui);
                match sound {
                    Some(sound) => pressed = pressed.or(sound_group(ui, sound)),
                    None => no_sound(ui, &widths),
                }
                split(ui);
                pressed.or(buttons(ui))
            })
            .inner
        })
        .inner
}

fn split(ui: &mut Ui) {
    ui.add_space(S3);
    divider(ui, DIVIDER_H);
    ui.add_space(S3);
}

/// Six dots that say the bar can be dragged from here.
fn handle(ui: &mut Ui) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(HANDLE_W, 32.0), Sense::DRAG);
    let colour = if response.hovered() || response.dragged() {
        TEXT
    } else {
        MUTED
    };
    for column in [-3.5, 3.5] {
        for row in [-7.0, 0.0, 7.0] {
            ui.painter()
                .circle_filled(rect.center() + vec2(column, row), 2.0, colour);
        }
    }
    crate::i18n::hover_text(
        response.on_hover_cursor(CursorIcon::Grab),
        crate::i18n::tr("Move"),
    )
}

/// A red dot and what you are sharing, draggable like the handle.
fn status(ui: &mut Ui, what: What, widths: &Widths) -> Response {
    let size = vec2(widths.status, widths.height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::DRAG);
    let words = what.words();
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    live(ui, rect, words);
    crate::i18n::hover_text(
        response.on_hover_cursor(CursorIcon::Grab),
        crate::i18n::tr(
            "Only you see this bar. It is kept out of what you share, and hiding it does not \
             stop the share.",
        ),
    )
}

/// The red dot and the translated `words` that say you are sharing, in `rect`.
pub(crate) fn live(ui: &Ui, rect: Rect, words: &str) {
    let mut lane = Lane::new(rect, 0.0);
    let dot = lane.start(DOT).center();
    ui.painter()
        .circle_filled(dot, DOT / 2.0, theme::DANGER_TEXT);
    lane.start(S2);
    let words = text::wrapped(ui, words, Type::Button, lane.rest().width() + 1.0);
    text::paint(ui, lane.rest(), words, Place::Start, TEXT);
}

/// Says that your computer's sound is not going out.
fn no_sound(ui: &mut Ui, widths: &Widths) {
    let size = vec2(widths.sound, widths.height);
    let hint = "Your computer's sound is not shared. Press Change to include it.";
    quiet(
        ui,
        size,
        "Sound off",
        Type::Secondary,
        crate::i18n::tr(hint),
    );
}

/// A quiet fact in a row, `size` large, with its detail as a tooltip.
pub(crate) fn quiet(ui: &mut Ui, size: egui::Vec2, says: &str, role: Type, hint: &str) {
    let says = crate::i18n::tr(says);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    let words = text::line(ui, says, role, f32::INFINITY);
    text::paint(ui, rect, words, Place::Start, MUTED);
    crate::i18n::hover_text(response, hint);
}

/// Sound's switch, volume and the level going out.
fn sound_group(ui: &mut Ui, sound: Sound) -> Option<Pressed> {
    let mut pressed = None;
    let mut on = !sound.muted;
    let hint = crate::i18n::tr(if sound.muted {
        "Send your computer's sound again"
    } else {
        "Your computer's sound goes out with your share. Click to mute it for everyone; your \
         screen stays shared."
    });
    let switched = sound_switch(ui, crate::i18n::tr("Sound"), &mut on);
    crate::i18n::hover_text(switched, hint);
    if on == sound.muted {
        pressed = Some(Pressed::Mute(!on));
    }
    ui.add_space(S2);
    let mut level = sound.level;
    let hint = crate::i18n::trf(
        "How loud your computer's sound is for everyone: {pct}%",
        &[("pct", &percent(level).to_string())],
    );
    let slider = slot(ui, LEVEL_W, form(ui.ctx()).target(), |ui| {
        switch::level(ui, "Share sound volume", &mut level, SPEAKER_MAX)
    });
    if crate::i18n::hover_text(slider, &hint).changed() {
        pressed = Some(Pressed::Level(level));
    }
    ui.add_space(S2);
    meter(ui, if sound.muted { 0.0 } else { sound.meter });
    pressed
}

/// Six bars that fill with the level going out.
fn meter(ui: &mut Ui, level: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(METER_W, 18.0), Sense::hover());
    let name = crate::i18n::tr("Shared sound level");
    response.widget_info(|| WidgetInfo::labeled(Role::ProgressIndicator, true, name));
    let lit = lit_bars(level);
    let mut lane = Lane::new(rect, 0.0);
    for bar in 0..BARS {
        let mut place = lane.start(BAR_W);
        lane.start(BAR_GAP);
        place.min.y = place.max.y - 8.0 - 2.0 * bar as f32;
        let colour = if bar < lit {
            theme::SPEAKING
        } else {
            theme::LINE
        };
        ui.painter().rect_filled(place, BAR_W / 2.0, colour);
    }
    crate::i18n::hover_text(response, crate::i18n::tr("Sound going out"));
}

/// How many bars are lit. Any sound at all lights one.
fn lit_bars(level: f32) -> usize {
    (level.clamp(0.0, 1.0) * BARS as f32).ceil() as usize
}

fn buttons(ui: &mut Ui) -> Option<Pressed> {
    let all = [
        (
            Button::secondary("Change").hint("Share something else"),
            Pressed::Change,
        ),
        (
            Button::secondary("Hide")
                .hint("Hide this bar. You keep sharing; change or stop it from the call window."),
            Pressed::Hide,
        ),
        (Button::danger("Stop").hint("Stop sharing"), Pressed::Stop),
    ];
    let mut pressed = None;
    for (index, (button, does)) in all.into_iter().enumerate() {
        if index > 0 {
            ui.add_space(S2);
        }
        if button.size(Size::Compact).show(ui).clicked() {
            pressed = Some(does);
        }
    }
    pressed
}

#[cfg(all(test, windows))]
mod tests;
