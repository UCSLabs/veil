//! The tooltip of a part: shown while the pointer rests on it, and while the keyboard is on it,
//! so that an explanation is never only for people with a mouse. A screen reader gets it as the
//! part's description either way.
//!
//! The exception is a part that is off. Tab passes over it, so only the pointer and a screen
//! reader get its tooltip. Where the reason is not plain from the page, say it there too.

use eframe::egui::{Order, Popup, Response, Tooltip, Ui};

/// Explains `response` with `text`. Use this in place of egui's `on_hover_text`, which only the
/// pointer can open.
pub fn on(response: Response, text: &str) -> Response {
    let response = response.on_hover_text(text);
    // A click gives no focus here, so only a keyboard brings this up. Behind an open menu the
    // button that opened it still has the focus, and its tooltip would cover the menu.
    let behind = Popup::is_any_open(&response.ctx) && response.layer_id.order != Order::Foreground;
    if response.has_focus() && !response.hovered() && !behind {
        Tooltip::for_widget(&response).show(|ui| words(ui, text));
    }
    response
}

fn words(ui: &mut Ui, text: &str) {
    // As egui's own, or a tooltip whose words change would keep its narrowest width.
    ui.set_max_width(ui.spacing().tooltip_width);
    ui.label(text);
}
