//! The tooltip of a part: shown while the pointer rests on it, and while the keyboard is on it,
//! so that an explanation is never only for people with a mouse. A screen reader gets it as the
//! part's description either way. One shows at a time: the pointer's goes before the keyboard's.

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

/// Whether the pointer is on this part or, in this frame or the last, on any other with a hint.
fn pointer_has_one(response: &Response) -> bool {
    let (ctx, at) = (&response.ctx, Id::unique("veil-hint-pointed"));
    let now = ctx.cumulative_frame_nr();
    if response.hovered() {
        ctx.data_mut(|data| data.insert_temp(at, (response.id, now)));
        return true;
    }
    let last: Option<(Id, u64)> = ctx.data(|data| data.get_temp(at));
    let Some((part, frame)) = last else {
        return false;
    };
    if part == response.id {
        // The pointer has left it, so the keyboard's tooltip can come back.
        ctx.data_mut(|data| data.remove::<(Id, u64)>(at));
        ctx.request_repaint();
        return false;
    }
    now.checked_sub(frame).is_some_and(|age| age <= 1)
}

fn words(ui: &mut Ui, text: &str) {
    // As egui's own, or a tooltip whose words change would keep its narrowest width.
    ui.set_max_width(ui.spacing().tooltip_width);
    ui.label(text);
}
