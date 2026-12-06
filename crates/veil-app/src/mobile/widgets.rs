//! Phone controls. Touch targets stay 48 points while labels use the shared type scale.
use crate::{icons::Icon, theme, widgets::Tone};
use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Rect, Response, Role, Sense, Stroke, StrokeKind,
    WidgetInfo, pos2, vec2,
};

pub const TARGET: f32 = 48.0;
pub const PRIMARY: Color32 = Color32::from_rgb(0x62, 0x5C, 0xDB);
pub const SELECTED: Color32 = Color32::from_rgb(0x32, 0x2E, 0x53);
pub const ON_SELECTED: Color32 = Color32::from_rgb(0xDE, 0xDA, 0xFF);
/// Accent text on the dark page, for links and inline actions. Lighter than PRIMARY so it
/// reads as text at 13 to 16 points.
pub const LINK: Color32 = Color32::from_rgb(0x9C, 0x98, 0xFF);

pub fn font(ui: &egui::Ui, size: f32, bold: bool) -> FontId {
    let scale = egui::TextStyle::Body.resolve(ui.style()).size / 16.0;
    FontId::new(
        size * scale,
        if bold {
            FontFamily::Name("bold".into())
        } else {
            FontFamily::Proportional
        },
    )
}

pub fn label(
    ui: &mut egui::Ui,
    text: impl Into<String>,
    size: f32,
    bold: bool,
    color: Color32,
) -> Response {
    let raw = text.into();
    let widget =
        crate::i18n::rich_widget(ui, &raw, |rt| rt.font(font(ui, size, bold)).color(color));
    let mut label = egui::Label::new(widget);
    if crate::i18n::is_rtl() {
        label = label.selectable(false);
    }
    let resp = ui.add(label);
    if crate::i18n::is_rtl() {
        resp.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &raw));
    }
    resp
}

pub fn action(
    ui: &mut egui::Ui,
    icon: Option<Icon>,
    text: &str,
    tone: Tone,
    width: f32,
) -> Response {
    let rtl = crate::i18n::is_rtl();
    let width = width.min(ui.available_width()).max(1.0);
    let icon_space = if icon.is_some() { 28.0 } else { 0.0 };
    let action_font = font(ui, 14.0, true);
    let lines = crate::i18n::wrapped_logical_lines(
        ui,
        text,
        &action_font,
        (width - 32.0 - icon_space).max(1.0),
    );
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut job = crate::i18n::visual_layout_job(
        &line_refs,
        egui::TextFormat::simple(action_font, theme::TEXT),
    );
    job.halign = crate::i18n::text_align();
    let galley = ui.painter().layout_job(job);
    let height = TARGET.max(galley.size().y + 20.0);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let (fill, ink) = match tone {
        Tone::Primary => (
            if response.hovered() {
                theme::ACCENT
            } else {
                PRIMARY
            },
            Color32::WHITE,
        ),
        Tone::Danger => (theme::DANGER, Color32::WHITE),
        Tone::Quiet => (
            if response.hovered() {
                theme::RAISED_HOVER
            } else {
                theme::SURFACE
            },
            theme::TEXT,
        ),
    };
    let (fill, ink) = if ui.is_enabled() {
        (fill, ink)
    } else {
        (theme::SURFACE, theme::MUTED)
    };
    ui.painter().rect_filled(rect, 24, fill);
    if matches!(tone, Tone::Quiet) {
        ui.painter()
            .rect_stroke(rect, 24, Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
    }
    focus(ui, &response, rect, 24);
    let left = rect.center().x - (galley.size().x + icon_space) * 0.5;
    let text_x = if rtl && icon.is_some() {
        left
    } else {
        left + icon_space
    };
    if let Some(icon) = icon {
        let icon_x = if rtl {
            left + galley.size().x + 18.0
        } else {
            left + 10.0
        };
        icon.paint(ui.painter(), pos2(icon_x, rect.center().y), 20.0, ink);
    }
    ui.painter().galley_with_override_text_color(
        pos2(text_x, rect.center().y - galley.size().y * 0.5) - galley.rect.min.to_vec2(),
        galley,
        ink,
    );
    response
}

pub fn icon(ui: &mut egui::Ui, icon: Icon, text: &str, selected: bool) -> Response {
    glyph(ui, text, selected, |painter, rect, ink| {
        icon.paint(painter, rect.center(), 22.0, ink);
    })
}

pub fn back(ui: &mut egui::Ui) -> Response {
    let dir = if crate::i18n::is_rtl() { -1.0 } else { 1.0 };
    glyph(ui, crate::i18n::tr("Back"), false, |painter, rect, ink| {
        let c = rect.center();
        painter.line_segment(
            [c + vec2(7.0 * dir, 0.0), c - vec2(8.0 * dir, 0.0)],
            Stroke::new(2.0, ink),
        );
        painter.line_segment(
            [c - vec2(8.0 * dir, 0.0), c + vec2(-dir, -7.0)],
            Stroke::new(2.0, ink),
        );
        painter.line_segment(
            [c - vec2(8.0 * dir, 0.0), c + vec2(-dir, 7.0)],
            Stroke::new(2.0, ink),
        );
    })
}

/// An inline forward arrow, tinted like a link, for Join. Grey until it can be used.
pub fn go(ui: &mut egui::Ui) -> Response {
    let dir = if crate::i18n::is_rtl() { -1.0 } else { 1.0 };
    let join = crate::i18n::tr("Join");
    let (rect, response) = ui.allocate_exact_size(vec2(TARGET, TARGET), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), join));
    let ink = if ui.is_enabled() { LINK } else { theme::MUTED };
    if ui.is_enabled() && response.hovered() {
        ui.painter().rect_filled(rect, 24, theme::RAISED);
    }
    let c = rect.center();
    let stroke = Stroke::new(2.5, ink);
    ui.painter()
        .line_segment([c - vec2(8.0 * dir, 0.0), c + vec2(8.0 * dir, 0.0)], stroke);
    ui.painter().line_segment(
        [c + vec2(8.0 * dir, 0.0), c + vec2(1.0 * dir, -7.0)],
        stroke,
    );
    ui.painter()
        .line_segment([c + vec2(8.0 * dir, 0.0), c + vec2(1.0 * dir, 7.0)], stroke);
    focus(ui, &response, rect, 24);
    crate::i18n::hover_text(response, join)
}

/// A quiet text button for a secondary choice. It keeps a 48 point touch height.
pub fn link(ui: &mut egui::Ui, icon: Option<Icon>, text: &str) -> Response {
    let rtl = crate::i18n::is_rtl();
    let galley = crate::i18n::visual_galley(ui.painter(), text, font(ui, 16.0, false), LINK);
    let icon_space = if icon.is_some() { 26.0 } else { 0.0 };
    let width = (galley.size().x + icon_space + 24.0).min(ui.available_width());
    let (rect, response) = ui.allocate_exact_size(vec2(width, TARGET), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let ink = if ui.is_enabled() { LINK } else { theme::MUTED };
    if response.hovered() {
        ui.painter().rect_filled(rect, 24, theme::RAISED);
    }
    focus(ui, &response, rect, 24);
    let left = rect.left() + 12.0;
    let text_x = if rtl && icon.is_some() {
        left
    } else {
        left + icon_space
    };
    if let Some(icon) = icon {
        let icon_x = if rtl {
            rect.right() - 12.0 - 9.0
        } else {
            left + 9.0
        };
        icon.paint(ui.painter(), pos2(icon_x, rect.center().y), 18.0, ink);
    }
    ui.painter().galley_with_override_text_color(
        pos2(text_x, rect.center().y - galley.size().y * 0.5) - galley.rect.min.to_vec2(),
        galley,
        ink,
    );
    response
}

pub fn more(ui: &mut egui::Ui) -> Response {
    glyph(
        ui,
        crate::i18n::tr("Call options"),
        false,
        |painter, rect, ink| {
            for y in [-6.0, 0.0, 6.0] {
                painter.circle_filled(rect.center() + vec2(0.0, y), 1.8, ink);
            }
        },
    )
}

fn glyph(
    ui: &mut egui::Ui,
    text: &str,
    selected: bool,
    paint: impl FnOnce(&egui::Painter, Rect, Color32),
) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(TARGET, TARGET), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, text));
    let ink = if !ui.is_enabled() {
        theme::MUTED
    } else if selected {
        ON_SELECTED
    } else {
        theme::TEXT
    };
    if selected || response.hovered() {
        ui.painter()
            .rect_filled(rect, 24, if selected { SELECTED } else { theme::RAISED });
    }
    focus(ui, &response, rect, 24);
    paint(ui.painter(), rect, ink);
    crate::i18n::hover_text(response, text)
}

pub fn badge(ui: &egui::Ui, response: &Response, count: usize) {
    if count == 0 {
        return;
    }
    let center = response.rect.right_top() + vec2(-7.0, 7.0);
    ui.painter().circle_filled(center, 9.0, PRIMARY);
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        if count > 99 {
            "99+".into()
        } else {
            count.to_string()
        },
        FontId::proportional(10.0),
        Color32::WHITE,
    );
}

pub fn call_control(
    ui: &mut egui::Ui,
    icon: Icon,
    text: &str,
    off: bool,
    danger: bool,
) -> Response {
    let width = ui.available_width();
    let text_font = font(ui, 12.0, false);
    let lines = crate::i18n::wrapped_logical_lines(ui, text, &text_font, width.max(1.0));
    let line_refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let mut job = crate::i18n::visual_layout_job(
        &line_refs,
        egui::TextFormat::simple(text_font, theme::TEXT),
    );
    job.halign = egui::Align::Center;
    let text_galley = ui.painter().layout_job(job);
    let height = TARGET + 6.0 + text_galley.size().y;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let circle = Rect::from_center_size(
        pos2(rect.center().x, rect.top() + TARGET * 0.5),
        vec2(TARGET, TARGET),
    );
    let fill = if danger || off {
        theme::DANGER
    } else if response.hovered() {
        theme::RAISED_HOVER
    } else {
        theme::RAISED
    };
    let ink = if ui.is_enabled() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    ui.painter().circle_filled(circle.center(), 24.0, fill);
    if off {
        icon.paint_off(ui.painter(), circle.center(), 22.0, ink, fill);
    } else {
        icon.paint(ui.painter(), circle.center(), 22.0, ink);
    }
    focus(ui, &response, circle, 24);
    ui.painter().galley_with_override_text_color(
        pos2(rect.center().x, circle.bottom() + 6.0),
        text_galley,
        ink,
    );
    response
}

/// A filled status pill: icon, short label and a small down chevron, so it reads as a
/// control that opens a menu. The touch target stays 48 points tall.
pub fn chip(ui: &mut egui::Ui, icon: Icon, text: &str, hint: &str) -> Response {
    let rtl = crate::i18n::is_rtl();
    let galley = crate::i18n::visual_galley(ui.painter(), text, font(ui, 14.0, true), theme::TEXT);
    let width = 16.0 + 20.0 + 8.0 + galley.size().x + 8.0 + 10.0 + 16.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, TARGET), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let pill = Rect::from_center_size(rect.center(), vec2(width, 36.0));
    let fill = if response.hovered() {
        theme::RAISED_HOVER
    } else {
        theme::SURFACE
    };
    ui.painter().rect_filled(pill, 18, fill);
    focus(ui, &response, pill, 18);
    let y = pill.center().y;
    let (icon_x, text_x, chev_x) = if rtl {
        let chev_x = pill.left() + 21.0;
        let icon_x = pill.right() - 26.0;
        let text_x = pill.left() + 34.0;
        (icon_x, text_x, chev_x)
    } else {
        let icon_x = pill.left() + 26.0;
        let text_x = pill.left() + 44.0;
        let chev_x = pill.right() - 21.0;
        (icon_x, text_x, chev_x)
    };
    icon.paint(ui.painter(), pos2(icon_x, y), 18.0, LINK);
    let text_height = galley.size().y;
    ui.painter().galley_with_override_text_color(
        pos2(text_x, y - text_height * 0.5),
        galley,
        theme::TEXT,
    );
    let c = pos2(chev_x, y);
    let stroke = Stroke::new(1.5, theme::MUTED);
    ui.painter()
        .line_segment([c + vec2(-4.0, -2.0), c + vec2(0.0, 2.0)], stroke);
    ui.painter()
        .line_segment([c + vec2(0.0, 2.0), c + vec2(4.0, -2.0)], stroke);
    crate::i18n::hover_text(response, hint)
}

/// Width of a phone pop-up menu. Menus hug their content rather than spanning the screen.
pub const MENU_WIDTH: f32 = 248.0;

/// A compact pop-up menu under `anchor`, [`MENU_WIDTH`] wide. It closes on a tap outside;
/// a row that acts calls `ui.close()` itself, so a row can switch the menu to a second
/// page of choices without closing it.
pub fn menu<R>(anchor: &Response, add: impl FnOnce(&mut egui::Ui) -> R) -> Option<R> {
    egui::Popup::menu(anchor)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(MENU_WIDTH)
        .show(|ui| {
            ui.set_width(MENU_WIDTH);
            ui.spacing_mut().item_spacing.y = 0.0;
            add(ui)
        })
        .map(|inner| inner.inner)
}

/// One plain row in a [`menu`]: icon and label on the left, a soft fill on press. No
/// outline, so a menu reads as one list rather than a stack of buttons. A selected or
/// switched-on row shows a check mark on the right, never a coloured block.
pub fn menu_item(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, selected: bool) -> Response {
    let (rect, response) = menu_row(ui, icon, text, selected);
    if selected {
        let cx = if crate::i18n::is_rtl() {
            rect.left() + 22.0
        } else {
            rect.right() - 22.0
        };
        let c = pos2(cx, rect.center().y);
        let stroke = Stroke::new(2.0, ON_SELECTED);
        ui.painter()
            .line_segment([c + vec2(-6.0, 0.0), c + vec2(-2.0, 4.0)], stroke);
        ui.painter()
            .line_segment([c + vec2(-2.0, 4.0), c + vec2(6.0, -5.0)], stroke);
    }
    response
}

/// A [`menu`] row that opens more choices: label on the start, the current `value` muted
/// on the end with a small chevron.
pub fn menu_value(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, value: &str) -> Response {
    let rtl = crate::i18n::is_rtl();
    let (rect, response) = menu_row(ui, icon, text, false);
    let (chev_x, val_x, val_align, dir) = if rtl {
        (
            rect.left() + 18.0,
            rect.left() + 32.0,
            Align2::LEFT_CENTER,
            -1.0,
        )
    } else {
        (
            rect.right() - 18.0,
            rect.right() - 32.0,
            Align2::RIGHT_CENTER,
            1.0,
        )
    };
    let c = pos2(chev_x, rect.center().y);
    let stroke = Stroke::new(1.5, theme::MUTED);
    ui.painter().line_segment(
        [c + vec2(-2.0 * dir, -4.0), c + vec2(2.0 * dir, 0.0)],
        stroke,
    );
    ui.painter().line_segment(
        [c + vec2(2.0 * dir, 0.0), c + vec2(-2.0 * dir, 4.0)],
        stroke,
    );
    crate::i18n::paint_visual_text(
        ui.painter(),
        pos2(val_x, rect.center().y),
        val_align,
        value,
        font(ui, 16.0, false),
        theme::MUTED,
    );
    response
}

/// The first row of a second menu page: a back chevron and the page title.
pub fn menu_back(ui: &mut egui::Ui, title: &str) -> Response {
    let rtl = crate::i18n::is_rtl();
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(Role::MenuItem, ui.is_enabled(), crate::i18n::tr("Back"))
    });
    if response.hovered() {
        ui.painter().rect_filled(rect, 12, theme::RAISED);
    }
    focus(ui, &response, rect, 12);
    let (cx, text_x, align, dir) = if rtl {
        (
            rect.right() - 22.0,
            rect.right() - 44.0,
            Align2::RIGHT_CENTER,
            -1.0,
        )
    } else {
        (
            rect.left() + 22.0,
            rect.left() + 44.0,
            Align2::LEFT_CENTER,
            1.0,
        )
    };
    let c = pos2(cx, rect.center().y);
    let stroke = Stroke::new(1.5, theme::MUTED);
    ui.painter().line_segment(
        [c + vec2(2.0 * dir, -5.0), c + vec2(-3.0 * dir, 0.0)],
        stroke,
    );
    ui.painter().line_segment(
        [c + vec2(-3.0 * dir, 0.0), c + vec2(2.0 * dir, 5.0)],
        stroke,
    );
    crate::i18n::paint_visual_text(
        ui.painter(),
        pos2(text_x, rect.center().y),
        align,
        title,
        font(ui, 16.0, true),
        theme::TEXT,
    );
    response
}

/// The shared body of a menu row: hover fill, focus ring, icon and label.
fn menu_row(ui: &mut egui::Ui, icon: Option<Icon>, text: &str, selected: bool) -> (Rect, Response) {
    let rtl = crate::i18n::is_rtl();
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), TARGET), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::MenuItem, ui.is_enabled(), selected, text));
    if response.hovered() {
        ui.painter().rect_filled(rect, 12, theme::RAISED);
    }
    focus(ui, &response, rect, 12);
    let (text_x, align) = if rtl {
        let mut right = rect.right() - 12.0;
        if let Some(icon) = icon {
            icon.paint(
                ui.painter(),
                pos2(right - 10.0, rect.center().y),
                20.0,
                theme::TEXT,
            );
            right -= 32.0;
        }
        (right, Align2::RIGHT_CENTER)
    } else {
        let mut left = rect.left() + 12.0;
        if let Some(icon) = icon {
            icon.paint(
                ui.painter(),
                pos2(left + 10.0, rect.center().y),
                20.0,
                theme::TEXT,
            );
            left += 32.0;
        }
        (left, Align2::LEFT_CENTER)
    };
    crate::i18n::paint_visual_text(
        ui.painter(),
        pos2(text_x, rect.center().y),
        align,
        text,
        font(ui, 16.0, false),
        theme::TEXT,
    );
    (rect, response)
}

/// A soft ring around a [`call_control`] circle that brightens with the microphone level,
/// 0 to 1. Silence draws nothing, so the control stays calm until you speak.
pub fn level_ring(ui: &egui::Ui, control: &Response, level: f32) {
    let level = level.clamp(0.0, 1.0);
    if level < 0.02 {
        return;
    }
    let center = pos2(control.rect.center().x, control.rect.top() + TARGET * 0.5);
    ui.painter().circle_stroke(
        center,
        TARGET * 0.5 + 3.0,
        Stroke::new(
            2.0 + level,
            theme::SPEAKING.gamma_multiply(0.35 + 0.65 * level),
        ),
    );
}

pub fn switch(ui: &mut egui::Ui, value: &mut bool, title: &str, detail: &str) -> Response {
    let rtl = crate::i18n::is_rtl();
    let width = ui.available_width();
    let text_width = (width - 72.0).max(1.0);
    let title_logical = title.to_owned();
    let title_font = font(ui, 16.0, false);
    let detail_font = font(ui, 13.0, false);
    let title_lines =
        crate::i18n::wrapped_logical_lines(ui, &title_logical, &title_font, text_width);
    let detail_lines = crate::i18n::wrapped_logical_lines(ui, detail, &detail_font, text_width);
    let title_refs: Vec<&str> = title_lines.iter().map(String::as_str).collect();
    let detail_refs: Vec<&str> = detail_lines.iter().map(String::as_str).collect();
    let mut title_job = crate::i18n::visual_layout_job(
        &title_refs,
        egui::TextFormat::simple(title_font, theme::TEXT),
    );
    title_job.halign = crate::i18n::text_align();
    let mut detail_job = crate::i18n::visual_layout_job(
        &detail_refs,
        egui::TextFormat::simple(detail_font, theme::MUTED),
    );
    detail_job.halign = crate::i18n::text_align();
    let title = ui.painter().layout_job(title_job);
    let detail_galley = ui.painter().layout_job(detail_job);
    let gap = if detail.is_empty() { 0.0 } else { 4.0 };
    let height = TARGET.max(title.size().y + detail_galley.size().y + gap + 20.0);
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }
    response.widget_info(|| {
        WidgetInfo::selected(Role::Switch, ui.is_enabled(), *value, &title_logical)
    });
    let color = if ui.is_enabled() {
        theme::TEXT
    } else {
        theme::MUTED
    };
    let top = rect.center().y - (title.size().y + detail_galley.size().y + gap) * 0.5;
    let detail_y = top + title.size().y + gap;
    let title_x = if rtl {
        rect.right() - title.size().x
    } else {
        rect.left()
    };
    let detail_x = if rtl {
        rect.right() - detail_galley.size().x
    } else {
        rect.left()
    };
    ui.painter().galley_with_override_text_color(
        pos2(title_x, top) - title.rect.min.to_vec2(),
        title,
        color,
    );
    if !detail.is_empty() {
        ui.painter().galley(
            pos2(detail_x, detail_y) - detail_galley.rect.min.to_vec2(),
            detail_galley,
            theme::MUTED,
        );
    }
    let track = Rect::from_center_size(
        pos2(
            if rtl {
                rect.left() + 26.0
            } else {
                rect.right() - 26.0
            },
            rect.center().y,
        ),
        vec2(52.0, 30.0),
    );
    ui.painter().rect_filled(
        track,
        15,
        if *value && ui.is_enabled() {
            PRIMARY
        } else {
            theme::RAISED
        },
    );
    ui.painter().rect_stroke(
        track,
        15,
        Stroke::new(1.0, if *value { PRIMARY } else { theme::MUTED }),
        StrokeKind::Inside,
    );
    let knob_on = if rtl {
        track.left() + 15.0
    } else {
        track.right() - 15.0
    };
    let knob_off = if rtl {
        track.right() - 15.0
    } else {
        track.left() + 15.0
    };
    ui.painter().circle_filled(
        pos2(if *value { knob_on } else { knob_off }, track.center().y),
        if *value { 11.0 } else { 8.0 },
        color,
    );
    focus(ui, &response, rect, 8);
    response
}

fn focus(ui: &egui::Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(2.0),
            radius,
            Stroke::new(2.0, theme::TEXT),
            StrokeKind::Outside,
        );
    }
}
