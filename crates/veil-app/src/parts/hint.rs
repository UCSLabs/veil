//! The tooltip of a part: shown while the pointer rests on it, and while the keyboard is on it,
//! so that an explanation is never only for people with a mouse. A screen reader gets it as the
//! part's description either way. One shows at a time: the pointer's goes before the keyboard's.
//!
//! The exception is a part that is off. Tab passes over it, so only the pointer and a screen
//! reader get its tooltip. Where the reason is not plain from the page, say it there too.

use std::collections::HashSet;

use eframe::egui::{Id, Order, Popup, Response, Tooltip, Ui};

/// Explains `response` with `text`. Use this in place of egui's `on_hover_text`, which only the
/// pointer can open.
pub fn on(response: Response, text: &str) -> Response {
    let response = response.on_hover_text(text);
    // A click gives no focus here, so only a keyboard brings this up. Behind an open menu the
    // button that opened it still has the focus, and its tooltip would cover the menu.
    let behind = Popup::is_any_open(&response.ctx) && response.layer_id.order != Order::Foreground;
    let pointed = pointer_has_one(&response);
    if response.has_focus() && !pointed && !behind {
        Tooltip::for_widget(&response).show(|ui| words(ui, text));
    }
    response
}

/// The parts with a hint that were drawn in a window's newest frame and in the one before it.
#[derive(Clone, Default)]
struct Hinted {
    frame: u64,
    now: HashSet<Id>,
    before: HashSet<Id>,
}

/// Whether the pointer is on this part or on any other with a hint. egui settles what the
/// pointer is on before anything is drawn, so the answer does not depend on the drawing order.
fn pointer_has_one(response: &Response) -> bool {
    let ctx = &response.ctx;
    let under = ctx.interaction_snapshot(|now| now.hovered.clone());
    let frame = ctx.cumulative_frame_nr();
    // Each window counts its own frames.
    let at = Id::unique("veil-hinted").with(ctx.viewport_id());
    ctx.data_mut(|data| {
        let parts = data.get_temp_mut_or_default::<Hinted>(at);
        if parts.frame != frame {
            let last = std::mem::take(&mut parts.now);
            let follows = parts.frame + 1 == frame;
            parts.before = if follows { last } else { HashSet::new() };
            parts.frame = frame;
        }
        if response.enabled() {
            parts.now.insert(response.id);
        }
        under
            .iter()
            .any(|id| parts.now.contains(id) || parts.before.contains(id))
    })
}

fn words(ui: &mut Ui, text: &str) {
    // As egui's own, or a tooltip whose words change would keep its narrowest width.
    ui.set_max_width(ui.spacing().tooltip_width);
    ui.label(text);
}
