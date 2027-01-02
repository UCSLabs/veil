//! A local QR of the complete signed invitation. No shortening or internet fetch required.
//! The dialog is the desktop's. The phone draws the same [`code`] in its Invite sheet
//! (`mobile/invite.rs`).
//!
//! Invariants:
//! - A code is kept only while it is on screen: egui drops it on the first frame that does not
//!   draw it.
//! - It is black on white in every theme, with its quiet zone, because cameras need that. These
//!   are the only colours a screen writes itself.

use std::sync::Arc;

use eframe::egui::cache::{ComputerMut, FrameCache};
use eframe::egui::{self, Color32, Rect, Role, Sense, Ui, WidgetInfo, pos2, vec2};
use qrcodegen::{QrCode, QrCodeEcc};

use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::parts::{overlay, text};
use crate::theme::{MUTED, R_MD, S3, Type};

struct Code {
    size: i32,
    modules: Vec<bool>,
}

const TOO_LONG: &str = "This invitation is too long for a QR code. Copy the full link instead.";

impl Code {
    fn encode(text: &str) -> Result<Self, &'static str> {
        if text.is_empty() {
            return Err("The full invitation is not ready yet.");
        }
        if text.len() > veil_security::invite::MAX_LINK_LEN {
            return Err(TOO_LONG);
        }
        let qr = QrCode::encode_text(text, QrCodeEcc::Low).map_err(|_| TOO_LONG)?;
        let size = qr.size();
        let modules = (0..size)
            .flat_map(|y| (0..size).map(move |x| (x, y)))
            .map(|(x, y)| qr.get_module(x, y))
            .collect();
        Ok(Self { size, modules })
    }
}

type Encoded = Result<Arc<Code>, &'static str>;

#[derive(Default)]
struct Encoder;

impl ComputerMut<&str, Encoded> for Encoder {
    fn compute(&mut self, text: &str) -> Encoded {
        Code::encode(text).map(Arc::new)
    }
}

fn open_id() -> egui::Id {
    egui::Id::unique("full-invite-qr-open")
}

/// Closes the dialog. The code itself goes with it.
pub fn clear(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<bool>(open_id()));
}

pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(open_id(), true));
}

/// The white edge a camera needs round a code, in modules.
const QUIET: i32 = 4;
const DIALOG: f32 = 400.0;
/// The QR's widest side in the dialog.
const SIDE: f32 = 360.0;
/// What the dialog needs besides the code: its margins, its title, the line and the button.
const AROUND: f32 = 280.0;
const TOO_SMALL: &str = "There is no room for the code here. Make the window larger.";
const SCAN_HINT: &str = "Holds the whole invitation, so no server is needed to read it. \
                         Scan it with a phone, then paste the text into Veil.";
const COPY_HINT: &str = "Anyone who sees this code can ask to join. You still decide who gets in.";

/// The dialog with the code of `text`, while it is open. True when its copy button was pressed;
/// there is none until there is a link to copy.
pub fn show(ui: &Ui, text: &str) -> bool {
    let ctx = ui.ctx();
    if !ctx.data(|data| data.get_temp(open_id()).unwrap_or(false)) {
        return false;
    }
    let mut copied = false;
    let stays = overlay::overlay(ui, "invite-qr", "Invite", "Close (Esc)", DIALOG, |ui| {
        // The code gives up its room first, so the button below is in view without scrolling.
        let room = ctx.content_rect().height() - AROUND;
        code(ui, text, room.min(SIDE));
        if text.is_empty() {
            return;
        }
        copied = Button::secondary("Copy full link")
            .icon(Icon::Copy)
            .hint(COPY_HINT)
            .size(Size::Panel)
            .wide()
            .show(ui)
            .clicked();
    });
    if !stays {
        clear(ctx);
    }
    copied
}

/// The code of `text` on a white card at most `side` wide with how to use it below, or why
/// there is none. A code with less than one device pixel for each module cannot be read, so it is
/// not drawn.
pub fn code(ui: &mut Ui, text: &str, side: f32) {
    let encoded = ui.memory_mut(|memory| {
        let cache = memory.caches.cache::<FrameCache<Encoded, Encoder>>();
        cache.get(text).clone()
    });
    let code = match encoded {
        Ok(code) => code,
        Err(problem) => {
            text::centred(ui, problem, Type::Body, MUTED);
            return;
        }
    };
    // Whole device pixels keep the edges sharp, and the card is only as large as they make it.
    let scale = ui.ctx().pixels_per_point();
    let cells = (code.size + 2 * QUIET) as f32;
    let room = side.min(ui.available_width());
    let unit = (room * scale / cells).floor() / scale;
    if unit <= 0.0 {
        text::centred(ui, TOO_SMALL, Type::Body, MUTED);
        return;
    }
    let side = cells * unit;
    let (row, response) = ui.allocate_exact_size(vec2(ui.available_width(), side), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Image, true, "QR code"));
    let card = Rect::from_center_size(row.center(), vec2(side, side));
    ui.painter().rect_filled(card, R_MD, Color32::WHITE);
    paint(ui, &code, card, unit);
    response.on_hover_text(SCAN_HINT);
    ui.add_space(S3 / 2.0);
    let scan = "Scan with a phone, then paste into Veil.";
    text::centred(ui, scan, Type::Secondary, MUTED);
}

/// Paints `code` in black modules `unit` wide in the middle of `area`, from a whole device pixel.
fn paint(ui: &Ui, code: &Code, area: Rect, unit: f32) {
    let scale = ui.ctx().pixels_per_point();
    let side = code.size as f32 * unit;
    let origin = area.center() - vec2(side, side) * 0.5;
    let origin = pos2(
        (origin.x * scale).round() / scale,
        (origin.y * scale).round() / scale,
    );
    let painter = ui.painter();
    for y in 0..code.size {
        for x in 0..code.size {
            if code
                .modules
                .get((y * code.size + x) as usize)
                .copied()
                .unwrap_or(false)
            {
                let at = origin + vec2(x as f32 * unit, y as f32 * unit);
                painter.rect_filled(
                    egui::Rect::from_min_size(at, vec2(unit, unit)),
                    0.0,
                    Color32::BLACK,
                );
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    #[test]
    fn full_invitation_limit_fits_and_has_finder_patterns() {
        let text = "v".repeat(veil_security::invite::MAX_LINK_LEN);
        let code = Code::encode(&text).unwrap();
        assert_eq!(code.modules.len(), (code.size * code.size) as usize);
        assert!(code.modules[0]);
        assert!(code.modules[6]);
        assert!(!code.modules[code.size as usize + 1]);
        assert!(Code::encode("").is_err());
        assert!(Code::encode(&(text + "v")).is_err());
    }
}
