//! The thumbnails of the effects: what each background blur, built-in Filter and imported
//! LUT does, with its short name under it.
//!
//! Purpose: a LUT reads at a glance like the built-in filters. Its thumbnail is its tone ramp
//! (`luts::Ramp`): what it does to greys from shadow (bottom) to highlight (top), so split
//! toning, lifted blacks and black and white each look different.
//!
//! Invariants:
//! - Nothing here opens a pop-up (see `parts/menu.rs`).
//! - Each thumbnail reports its full name and whether it is chosen to screen readers. A LUT's
//!   favourite star (top, at the start) and remove button (top, at the end) are labelled
//!   buttons, reachable by keyboard; they show while the pointer is over the cell or one of
//!   them has focus, and a favourite's star always shows.
//! - Long names are cut to one line with an ellipsis; the full name is in the tooltip.
//! - The colours in here are pictures of a look, not the interface's, so they are not tokens.

use eframe::egui::{
    self, Color32, CornerRadius, Mesh, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, Ui, WidgetInfo, epaint::Vertex, pos2, vec2,
};
use veil_media::{Blur, Filter};

use crate::icons::Icon;
use crate::luts::Ramp;
use crate::media::LocalMedia;
use crate::parts::layout::{Lane, focus_ring};
use crate::parts::text::{self, Place};
use crate::theme::{
    self, LINE, MUTED, OVERLAY_LABEL, R_SM, RAISED, RAISED_HOVER, S1, S2, TEXT, Type,
};

/// How many thumbnails stand side by side, and how tall each is.
#[derive(Clone, Copy)]
pub struct Tiles {
    columns: usize,
    height: f32,
}

/// Three, for the background, large where there is room.
pub fn backgrounds(width: f32) -> Tiles {
    Tiles {
        columns: 3,
        height: if width > 3.0 * LOOK_W { 64.0 } else { 40.0 },
    }
}
/// For `count` looks: five to a row, which the built-in filters fill, and more where there is
/// room.
pub fn looks(width: f32, count: usize) -> Tiles {
    let fit = ((width + S2) / (LOOK_W + S2)).floor();
    Tiles {
        columns: (fit as usize).min(count).max(5),
        height: if width > 5.0 * LOOK_W { 64.0 } else { 40.0 },
    }
}
/// The least width of a look, once there is room for more than five.
const LOOK_W: f32 = 84.0;
/// The star and remove buttons in the top corners of the LUT in use.
const CORNER: f32 = 24.0;

/// What a thumbnail shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Paint {
    Blur(Blur),
    Filter(Filter),
    Ramp(Ramp),
    /// A LUT whose file no longer loads.
    Unreadable,
}

/// One cell of the grid.
pub struct Swatch {
    pub short: String,
    pub full: String,
    pub chosen: bool,
    pub paint: Paint,
    /// An imported LUT, which can be starred and removed here once it is in use.
    pub lut: bool,
    pub favourite: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Choose(usize),
    Remove(usize),
    /// Star or unstar.
    Favourite(usize),
}

/// The built-in Filters as swatches. None is chosen while a LUT is in use.
pub fn filters(media: &LocalMedia) -> Vec<Swatch> {
    let lut_on = media.lut().is_some();
    let current = media.filter();
    Filter::ALL
        .into_iter()
        .map(|filter| {
            let (short, full) = filter_label(filter);
            Swatch {
                short: short.into(),
                full: full.into(),
                chosen: !lut_on && filter == current,
                paint: Paint::Filter(filter),
                lut: false,
                favourite: false,
            }
        })
        .collect()
}

/// The thumbnails in rows of `tiles.columns`. Returns what was pressed, by index into `cells`.
pub fn grid(ui: &mut Ui, tiles: Tiles, cells: &[Swatch]) -> Option<Action> {
    grid_with(ui, tiles, cells, "")
}

/// [`grid`], with `more` to say in every tooltip.
pub fn grid_with(ui: &mut Ui, tiles: Tiles, cells: &[Swatch], more: &str) -> Option<Action> {
    let label = text::line(ui, "Ag", Type::Small, f32::INFINITY).size().y;
    let columns = tiles.columns as f32;
    let width = (ui.available_width() - S2 * (columns - 1.0)) / columns;
    let size = vec2(width, tiles.height + S1 + label);
    let mut action = None;
    for (row, line) in cells.chunks(tiles.columns).enumerate() {
        let whole = vec2(ui.available_width(), size.y);
        let (rect, _) = ui.allocate_exact_size(whole, Sense::hover());
        let mut lane = Lane::new(ui, rect, 0.0);
        for (column, cell) in line.iter().enumerate() {
            let area = lane.start(size.x);
            lane.start(S2);
            let index = row * tiles.columns + column;
            action = one(ui, area, tiles.height, index, cell, more).or(action);
        }
    }
    action
}

fn one(
    ui: &mut Ui,
    area: Rect,
    height: f32,
    i: usize,
    cell: &Swatch,
    more: &str,
) -> Option<Action> {
    let id = ui.scope_id().with(("swatch", i));
    let response = ui.interact(area, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, cell.chosen, &cell.full));
    let tip = if more.is_empty() {
        cell.full.clone()
    } else {
        format!("{}\n{more}", cell.full)
    };
    let response = response.on_hover_text(&tip);
    let over = ui.rect_contains_pointer(area);
    let thumb = Rect::from_min_size(area.min, vec2(area.width(), height));
    let painter = ui.painter();
    match cell.paint {
        Paint::Blur(blur) => blur_thumb(ui, thumb, blur),
        Paint::Filter(filter) => filter_thumb(painter, thumb, filter),
        Paint::Ramp(ramp) => {
            painter.add(Shape::mesh(ramp_mesh(thumb, &ramp)));
        }
        Paint::Unreadable => {
            painter.rect_filled(thumb, R_SM, RAISED);
            let unknown = text::line(ui, "?", Type::Button, thumb.width());
            text::paint(ui, thumb, unknown, Place::Middle, MUTED);
        }
    }
    if cell.chosen {
        let ring = Stroke::new(2.0, theme::LINK);
        painter.rect_stroke(thumb, R_SM, ring, StrokeKind::Inside);
    } else if over {
        let ring = Stroke::new(1.0, MUTED);
        painter.rect_stroke(thumb, R_SM, ring, StrokeKind::Inside);
    }
    focus_ring(ui, &response, thumb, R_SM);
    let under = Rect::from_min_max(pos2(area.left(), thumb.bottom() + S1), area.max);
    let name = text::line(ui, &cell.short, Type::Small, area.width());
    let colour = if cell.chosen { TEXT } else { MUTED };
    text::paint(ui, under, name, Place::Middle, colour);
    let action = (response.clicked() && !cell.chosen).then_some(Action::Choose(i));
    // Only on the LUT in use, so a click meant to choose one cannot remove it. One that no longer
    // loads can never be in use, so it keeps its buttons.
    if cell.lut && (cell.chosen || cell.paint == Paint::Unreadable) {
        return corners(ui, thumb, id, i, cell).or(action);
    }
    if cell.favourite {
        let top = Rect::from_min_size(thumb.min, vec2(thumb.width(), CORNER));
        star_mark(ui, Lane::new(ui, top, 0.0).start(CORNER), true);
    }
    action
}

/// A LUT's star and remove button, in the top corners of its thumbnail. The second click of a
/// double click on the thumbnail does not count, as the first is what put them there.
fn corners(ui: &mut Ui, thumb: Rect, id: egui::Id, i: usize, cell: &Swatch) -> Option<Action> {
    let top = Rect::from_min_size(thumb.min, vec2(thumb.width(), CORNER));
    let mut lane = Lane::new(ui, top, 0.0);
    let (star_at, cross_at) = (lane.start(CORNER), lane.end(CORNER));
    let label = if cell.favourite {
        format!("Unstar {name}", name = cell.full)
    } else {
        format!("Star {name}", name = cell.full)
    };
    let hint = if cell.favourite {
        "Remove from favourites"
    } else {
        "Add to favourites: favourites come first"
    };
    let mut action = None;
    let button = corner_button(ui, star_at, id.with("star"), &label, hint);
    star_mark(ui, star_at, cell.favourite);
    if button.clicked() && !button.double_clicked() {
        action = Some(Action::Favourite(i));
    }
    let name = format!("Remove {name}", name = cell.full);
    let remove = corner_button(ui, cross_at, id.with("remove"), &name, &name);
    backed(ui, cross_at);
    Icon::Close.paint(ui.painter(), cross_at.center(), 10.0, TEXT);
    if remove.clicked() && !remove.double_clicked() {
        action = Some(Action::Remove(i));
    }
    action
}

/// The star in a corner, filled for a favourite.
fn star_mark(ui: &Ui, at: Rect, favourite: bool) {
    let colour = if favourite { theme::WARN } else { TEXT };
    backed(ui, at);
    star(ui.painter(), at.center(), 6.0, colour, favourite);
}

/// A dark disc behind a corner's mark, so it can be seen on any look.
fn backed(ui: &Ui, at: Rect) {
    ui.painter().circle_filled(at.center(), 9.0, OVERLAY_LABEL);
}

/// A small labelled button over a cell's corner; the caller paints it.
fn corner_button(ui: &mut Ui, rect: Rect, id: egui::Id, label: &str, hint: &str) -> Response {
    let response = ui.interact(rect, id, Sense::click()).on_hover_text(hint);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            4,
            Stroke::new(1.5, theme::LINK),
            egui::StrokeKind::Inside,
        );
    }
    response
}

/// A five-pointed star of outer radius `r`, filled or outlined.
fn star(painter: &egui::Painter, c: Pos2, r: f32, colour: Color32, filled: bool) {
    let points = star_points(c, r);
    if filled {
        // Star-shaped about its centre, so a fan from the centre fills it.
        let mut mesh = Mesh::default();
        mesh.colored_vertex(c, colour);
        for p in &points {
            mesh.colored_vertex(*p, colour);
        }
        let n = points.len() as u32;
        for i in 0..n {
            mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
        }
        painter.add(Shape::mesh(mesh));
    } else {
        painter.add(Shape::closed_line(points, Stroke::new(1.2, colour)));
    }
}

/// Ten points round a star, outer and inner in turn, the first at the top.
fn star_points(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..10)
        .map(|k| {
            let radius = if k % 2 == 0 { r } else { r * 0.45 };
            let a = -std::f32::consts::FRAC_PI_2 + k as f32 * std::f32::consts::PI / 5.0;
            c + vec2(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// A short name for the swatch and the full one for tooltips and screen readers.
fn filter_label(filter: Filter) -> (&'static str, &'static str) {
    let (short, full) = match filter {
        Filter::None => ("None", "No filter"),
        Filter::Warm => ("Warm", "Warm"),
        Filter::Cool => ("Cool", "Cool"),
        Filter::BlackWhite => ("B&W", "Black & white"),
        Filter::Bright => ("Bright", "Bright"),
    };
    (short, full)
}

/// A head and shoulders before a background that blur softens: nothing, some or most of it.
fn blur_thumb(ui: &Ui, thumb: Rect, blur: Blur) {
    let painter = ui.painter().with_clip_rect(thumb.intersect(ui.clip_rect()));
    painter.rect_filled(thumb, R_SM, RAISED);
    // A window and a lamp: sharp, then as wider and fainter rings.
    let rings: u8 = match blur {
        Blur::Off => 1,
        Blur::Light => 4,
        Blur::Strong => 9,
    };
    let spread = f32::from(rings - 1);
    for (x, radius) in [(0.2, 7.0), (0.82, 10.0)] {
        let at = pos2(
            thumb.left() + thumb.width() * x,
            thumb.top() + thumb.height() * 0.32,
        );
        for ring in 0..rings {
            let colour = RAISED_HOVER.gamma_multiply(1.0 / f32::from(rings).sqrt());
            painter.circle_filled(at, radius + spread * 1.4 - f32::from(ring) * 1.4, colour);
        }
    }
    let middle = thumb.center_bottom();
    let head = pos2(middle.x, thumb.top() + thumb.height() * 0.46);
    painter.circle_filled(head, thumb.height() * 0.17, MUTED);
    let shoulders = pos2(middle.x, middle.y + thumb.height() * 0.16);
    painter.circle_filled(shoulders, thumb.height() * 0.42, MUTED);
}

/// A small picture of what a built-in filter does to colour.
fn filter_thumb(painter: &egui::Painter, thumb: Rect, filter: Filter) {
    let flat = |colour| {
        painter.rect_filled(thumb, R_SM, colour);
    };
    match filter {
        Filter::None => {
            flat(RAISED);
            painter.rect_stroke(thumb, R_SM, Stroke::new(1.0, LINE), StrokeKind::Inside);
            let (c, d) = (thumb.center(), 8.0);
            painter.line_segment(
                [pos2(c.x - d, c.y + d), pos2(c.x + d, c.y - d)],
                Stroke::new(1.5, MUTED),
            );
        }
        Filter::BlackWhite => {
            flat(Color32::from_gray(200));
            let left = Rect::from_min_max(thumb.min, pos2(thumb.center().x, thumb.max.y));
            let corners = CornerRadius {
                nw: R_SM,
                sw: R_SM,
                ne: 0,
                se: 0,
            };
            painter.rect_filled(left, corners, Color32::from_gray(40));
        }
        Filter::Warm => flat(Color32::from_rgb(0xE8, 0x9A, 0x52)),
        Filter::Cool => flat(Color32::from_rgb(0x57, 0x9C, 0xE6)),
        Filter::Bright => flat(Color32::from_rgb(0xF5, 0xE6, 0xB4)),
    }
}

/// Slices from the top of a ramp's thumbnail to its bottom.
const SLICES: u32 = 32;

/// A rounded rectangle in slices, each coloured by its height in the ramp: shadows at the
/// bottom, highlights at the top.
fn ramp_mesh(thumb: Rect, ramp: &Ramp) -> Mesh {
    let radius = f32::from(R_SM).min(thumb.height() / 2.0);
    let mut mesh = Mesh::default();
    for slice in 0..=SLICES {
        let share = slice as f32 / SLICES as f32;
        let y = thumb.top() + thumb.height() * share;
        // How far into a rounded corner this slice is, and so how much narrower.
        let into = (radius - (y - thumb.top()).min(thumb.bottom() - y)).max(0.0);
        let inset = radius - (radius * radius - into * into).max(0.0).sqrt();
        for x in [thumb.left() + inset, thumb.right() - inset] {
            mesh.vertices.push(Vertex {
                pos: pos2(x, y),
                uv: egui::epaint::WHITE_UV,
                color: ramp_colour(ramp, 1.0 - share),
            });
        }
        if slice < SLICES {
            let at = slice * 2;
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at + 1, at + 2, at + 3);
        }
    }
    mesh
}

/// The ramp's colour at height `t`: 0 is its first (darkest) entry, 1 its last.
fn ramp_colour(ramp: &Ramp, t: f32) -> Color32 {
    let last = (ramp.len() - 1) as f32;
    let x = t.clamp(0.0, 1.0) * last;
    let i = (x.floor() as usize).min(ramp.len() - 2);
    let f = x - i as f32;
    let [r, g, b]: [u8; 3] = std::array::from_fn(|k| {
        ((ramp[i][k] + (ramp[i + 1][k] - ramp[i][k]) * f) * 255.0).round() as u8
    });
    Color32::from_rgb(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREYS: Ramp = [[0.1; 3], [0.3; 3], [0.5; 3], [0.7; 3], [0.9; 3]];

    #[test]
    fn the_ramp_runs_from_shadow_to_highlight() {
        assert_eq!(ramp_colour(&GREYS, 0.0), Color32::from_gray(26));
        assert_eq!(ramp_colour(&GREYS, 0.5), Color32::from_gray(128));
        assert_eq!(ramp_colour(&GREYS, 1.0), Color32::from_gray(230));
        assert_eq!(ramp_colour(&GREYS, 2.0), Color32::from_gray(230), "clamped");
    }

    #[test]
    fn a_swatch_is_dark_at_the_bottom_and_light_at_the_top() {
        let thumb = Rect::from_min_size(pos2(50.0, 50.0), vec2(60.0, 46.0));
        let mesh = ramp_mesh(thumb, &GREYS);
        let colour = |i: usize| mesh.vertices[i].color;
        assert_eq!(colour(0), Color32::from_gray(230));
        assert_eq!(colour(mesh.vertices.len() - 1), Color32::from_gray(26));
        assert_eq!(mesh.indices.len(), SLICES as usize * 6);
        assert!(
            mesh.vertices
                .iter()
                .all(|v| thumb.expand(1e-3).contains(v.pos))
        );
    }

    #[test]
    fn a_star_has_five_points_with_the_first_at_the_top() {
        let c = pos2(0.0, 0.0);
        let points = star_points(c, 6.0);
        assert_eq!(points.len(), 10);
        assert!((points[0] - pos2(0.0, -6.0)).length() < 1e-4);
        assert!(points.iter().all(|p| (*p - c).length() <= 6.0 + 1e-4));
    }
}
