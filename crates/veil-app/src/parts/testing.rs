//! Draws parts with no window, for the tests: a frame at a known size and form, what a screen
//! reader would get from it, and where the words landed.

use eframe::egui::{
    self, Event, Key, Modifiers, Pos2, Rect, Role, Stroke, Ui, accesskit, pos2, vec2,
};

use super::layout::{Form, column, set_form, set_rtl};
use crate::theme::LINK;

/// One thing a screen reader can find.
#[derive(Clone, Debug)]
pub struct Node {
    pub role: Role,
    pub name: String,
    pub toggled: Option<bool>,
    pub disabled: bool,
    pub live: bool,
    pub focused: bool,
    pub rect: Rect,
}

pub struct Bench {
    pub ctx: egui::Context,
    pub size: egui::Vec2,
    mirrored: bool,
    events: Vec<Event>,
}

impl Bench {
    #[allow(clippy::expect_used)]
    pub fn new(form: Form, mirrored: bool) -> Self {
        let ctx = egui::Context::default();
        let found = crate::theme::load_fonts(&ctx).expect("Windows UI fonts");
        crate::icons::set_segoe(found.segoe_icons);
        crate::theme::apply(&ctx);
        ctx.enable_accesskit();
        set_form(&ctx, form);
        set_rtl(&ctx, mirrored);
        let size = match form {
            Form::Desktop => vec2(1280.0, 800.0),
            Form::Phone => vec2(390.0, 844.0),
        };
        Self {
            ctx,
            size,
            mirrored,
            events: Vec::new(),
        }
    }

    pub fn press(&mut self, key: Key) {
        self.events.push(Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }

    pub fn type_text(&mut self, text: &str) {
        self.events.push(Event::Text(text.to_owned()));
    }

    /// Rests the pointer at `at`.
    pub fn point(&mut self, at: Pos2) {
        self.events.push(Event::PointerMoved(at));
    }

    pub fn click(&mut self, at: Pos2) {
        self.point(at);
        for pressed in [true, false] {
            self.events.push(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
    }

    /// Draws one frame, with a 16 point margin and the bench's reading direction.
    pub fn frame(&mut self, mut add: impl FnMut(&mut Ui)) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            events: std::mem::take(&mut self.events),
            focused: true,
            ..Default::default()
        };
        let mirrored = self.mirrored;
        let mut output = self.ctx.run_ui(input, |ui| {
            let area = ui.max_rect().shrink(16.0);
            let layout = column(mirrored);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(layout));
            add(&mut child);
        });
        output.textures_delta.clear();
        output
    }

    /// Two frames, as a pop-up or a remembered height needs, then what a screen reader gets.
    pub fn nodes(&mut self, mut add: impl FnMut(&mut Ui)) -> Vec<Node> {
        self.frame(&mut add);
        nodes(&self.frame(&mut add))
    }
}

#[allow(clippy::expect_used)]
pub fn nodes(output: &egui::FullOutput) -> Vec<Node> {
    let update = output
        .platform_output
        .accesskit_update
        .as_ref()
        .expect("AccessKit is on");
    update
        .nodes
        .iter()
        // The letters inside a label, which a screen reader reads as part of it.
        .filter(|(_, node)| node.role() != Role::TextRun)
        .map(|(id, node)| {
            let bounds = node.bounds().unwrap_or(accesskit::Rect::ZERO);
            Node {
                role: node.role(),
                name: node.label().or(node.value()).unwrap_or_default().to_owned(),
                toggled: node.toggled().map(|on| on == accesskit::Toggled::True),
                disabled: node.is_disabled(),
                live: node.live() == Some(accesskit::Live::Polite),
                focused: *id == update.focus,
                rect: Rect::from_min_max(
                    pos2(bounds.x0 as f32, bounds.y0 as f32),
                    pos2(bounds.x1 as f32, bounds.y1 as f32),
                ),
            }
        })
        .collect()
}

/// The one node called `name`.
#[allow(clippy::panic)]
pub fn named<'a>(nodes: &'a [Node], name: &str) -> &'a Node {
    let found: Vec<_> = nodes.iter().filter(|node| node.name == name).collect();
    match found[..] {
        [one] => one,
        _ => panic!("{} nodes named {name:?} in {nodes:#?}", found.len()),
    }
}

/// The edges in the mark colour, which show what is chosen without relying on its fill.
pub fn chosen_edges(output: &egui::FullOutput) -> Vec<Rect> {
    let edge = |shape: &egui::epaint::ClippedShape| match &shape.shape {
        egui::Shape::Rect(rect) if rect.stroke == Stroke::new(1.5, LINK) => Some(rect.rect),
        _ => None,
    };
    output.shapes.iter().filter_map(edge).collect()
}

/// Where the painted words `text` are, in any shape.
pub fn painted(output: &egui::FullOutput, text: &str) -> Option<Rect> {
    output.shapes.iter().find_map(|shape| match &shape.shape {
        egui::Shape::Text(words) if words.galley.job.text == text => {
            Some(words.galley.rect.translate(words.pos.to_vec2()))
        }
        _ => None,
    })
}
