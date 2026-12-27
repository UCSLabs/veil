//! One responsive, identity-keyed call canvas for desktop and Android.
//!
//! Invariants:
//! - A card keeps the shape of its picture, so an upright phone is a tall card. With nobody's
//!   camera on there is no shape to keep, and the cards are equal.
//! - Tiles are drawn at video rate: nothing here may measure text or read a device.
//! - Places are worked out from the left and turned round once for a right-to-left language.
use super::{
    call::{CallView, View},
    cover, share,
    share_sound::{self, Owner},
};
use crate::parts::layout::{Form, focus_ring, form, rtl};
use crate::theme::{self, S3};
use crate::{app::VeilApp, engine::screen_key, layout, model::Participant, widgets};
use eframe::egui::{self, Rect, TextureId, UiBuilder};

const WAITING: u64 = u64::MAX;
enum Content {
    Person(Participant),
    Screen(String, (TextureId, [usize; 2]), Owner),
    Waiting,
}
struct Cell {
    key: u64,
    aspect: f32,
    content: Content,
}

pub(crate) fn video(app: &VeilApp, person: &Participant) -> Option<(TextureId, [usize; 2])> {
    if !person.camera {
        return None;
    }
    if person.is_you {
        app.preview_video()
    } else {
        app.remote_video(person.id)
    }
}
fn ratio(video: Option<(TextureId, [usize; 2])>) -> f32 {
    video.map_or(layout::ASPECT, |(_, size)| {
        size[0] as f32 / size[1].max(1) as f32
    })
}

/// Returns the explanatory/invitation cell, if requested. No floating tile obscures a face.
pub(crate) fn show(
    view: &mut CallView,
    app: &VeilApp,
    ui: &mut egui::Ui,
    area: Rect,
    waiting: bool,
) -> Option<Rect> {
    let mut cells = Vec::new();
    if waiting {
        cells.push(Cell {
            key: WAITING,
            aspect: 1.25,
            content: Content::Waiting,
        });
    }
    for person in &view.call.participants {
        let screen = if person.is_you {
            app.share_video()
        } else if view.sharers.contains(&person.id) {
            app.remote_video(screen_key(person.id))
        } else {
            None
        };
        if let Some(screen) = screen {
            cells.push(Cell {
                key: (1u64 << 32) | u64::from(person.id),
                aspect: ratio(Some(screen)),
                content: Content::Screen(
                    if person.is_you {
                        crate::i18n::tr("You are sharing").into()
                    } else {
                        crate::i18n::trf("{name} is sharing", &[("name", &person.name)])
                    },
                    screen,
                    if person.is_you {
                        Owner::You
                    } else {
                        Owner::Them {
                            id: person.id,
                            sounding: view.sounding.contains(&person.id),
                        }
                    },
                ),
            });
        }
    }
    let shares = cells.len() > usize::from(waiting);
    view.update_focus();
    let focus = view.view == View::Focus;
    let featured = if waiting || shares {
        0
    } else {
        let focused = view.focus.filter(|_| focus).map(|f| f.id);
        view.call
            .participants
            .iter()
            .position(|p| focused.map_or(!p.is_you, |id| p.id == id))
            .unwrap_or(0)
    };
    let mut pictures = false;
    for person in &view.call.participants {
        let picture = video(app, person);
        pictures |= picture.is_some();
        cells.push(Cell {
            key: u64::from(person.id),
            aspect: ratio(picture),
            content: Content::Person(person.clone()),
        });
    }
    let aspects: Vec<_> = cells.iter().map(|cell| cell.aspect).collect();
    // Group: justified rows, so each card fills a cell of its own shape and no space is
    // wasted. Focus: the speaker on stage beside a strip. Screen shares keep the mosaic.
    // In Focus the strip's tiles crop to fill, framed on each face; the stage keeps its card.
    let strip = (focus && !waiting && !shares)
        .then(|| cells.get(featured).map(|c| c.key))
        .flatten();
    let mut rects = if waiting || shares {
        layout::bento(&aspects, featured, area, S3)
    } else if focus {
        layout::focus(&aspects, featured, area, S3)
    } else if !pictures {
        // Wide cards on a wide screen (VEIL-07), upright ones on an upright phone.
        let (tallest, fill_last) = match form(ui.ctx()) {
            Form::Desktop => (3.0 / 4.0, false),
            Form::Phone => (4.0 / 3.0, true),
        };
        layout::even(cells.len(), area, S3, tallest, fill_last)
    } else {
        layout::justified(&aspects, area, S3)
            .unwrap_or_else(|| layout::bento(&aspects, featured, area, S3))
    };
    if rtl() {
        layout::mirror(&mut rects, area);
    }
    let targets: Vec<_> = cells
        .iter()
        .zip(rects)
        .map(|(cell, rect)| (cell.key, rect))
        .collect();
    // Request final widths once, rather than changing subscriptions on every animation frame.
    let scale = ui.ctx().pixels_per_point();
    view.watch_tiles(
        cells
            .iter()
            .zip(&targets)
            .filter_map(|(cell, (_, rect))| match &cell.content {
                Content::Person(person) if !person.is_you => {
                    Some((person.id, rect.width() * scale))
                }
                _ => None,
            })
            .collect(),
    );
    let duration = if ui.style().animation_time <= 0.0 {
        0.0
    } else {
        0.24
    };
    let frame = view
        .tile_motion
        .frame(&targets, ui.input(|input| input.time), duration);
    if frame.moving {
        ui.ctx().request_repaint();
    }
    let mut waiting_area = None;
    let mut pick = None;
    let playback = app.media.playback();
    for placement in frame.cells {
        let Some(cell) = cells.iter().find(|cell| cell.key == placement.key) else {
            continue;
        };
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("bento-cell", placement.key))
                .max_rect(placement.rect),
        );
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        child.set_opacity(placement.opacity);
        match &cell.content {
            Content::Waiting => {
                child
                    .painter()
                    .rect_filled(placement.rect, widgets::CARD_RADIUS, theme::TILE);
                waiting_area = Some(placement.rect);
            }
            Content::Screen(label, source, owner) => {
                share::stage(&child, placement.rect, *source, label);
                share_sound::overlay(&mut child, placement.rect, app, *owner);
            }
            Content::Person(person) => {
                // Every tile fills its cell, cropped around the face where the cell's shape
                // differs from the picture. Group's cells already match their pictures.
                let small = strip.is_some_and(|key| key != cell.key);
                let look = cover::Look {
                    name: (!small || placement.rect.height() > 90.0).then_some(egui::Align::Max),
                    floating: false,
                };
                cover::tile(&child, app, placement.rect, person, look);
                let tile = child.interact(
                    placement.rect,
                    egui::Id::unique(("person-menu", placement.key)),
                    egui::Sense::click(),
                );
                cover::describe(&tile, person);
                focus_ring(&child, &tile, placement.rect, widgets::CARD_RADIUS);
                if let Some(chosen) =
                    super::person_menu::attach(&tile, &view.call, &playback, person)
                {
                    pick = Some(chosen);
                }
            }
        }
    }
    if let Some(chosen) = pick {
        super::person_menu::apply(view, chosen);
    }
    waiting_area
}
