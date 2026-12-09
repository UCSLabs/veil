//! An explicit, frozen preview before a report goes to the clipboard. Opening or refreshing
//! reads local evidence only; it does not test connectivity, read logs or upload anything.

use super::{Capture, Include, Snapshot, State, Step};
use crate::icons::Icon;
use crate::screens::dialog::{Choice, pair};
use crate::theme;
use crate::widgets::{Tone, toggle_row};
use eframe::egui::{self, Align, Layout, RichText};

#[derive(Default)]
pub struct Review {
    #[cfg(feature = "dev-ui")]
    pub previewing: bool,
    pub call: Option<Snapshot>,
    pub check: Option<Snapshot>,
    pub open: bool,
    selected_check: bool,
    frozen: Option<Snapshot>,
    include: Include,
    preview: String,
    copied: bool,
}

impl Review {
    pub fn open(&mut self) {
        self.open = true;
        self.selected_check = self.call.is_none();
        self.include = Include::default();
        self.capture();
    }
    pub fn open_check(&mut self) {
        self.open();
        self.selected_check = true;
        self.capture();
    }
    fn capture(&mut self) {
        self.frozen = if self.selected_check {
            self.check.clone()
        } else {
            self.call.clone()
        };
        self.rebuild();
    }
    fn rebuild(&mut self) {
        self.preview = self
            .frozen
            .as_ref()
            .map(|s| s.export(self.include))
            .unwrap_or_default();
        self.copied = false;
    }
    fn copy_preview(&mut self, ctx: &egui::Context) {
        crate::mobile::copy(ctx, &self.preview);
        self.copied = true;
    }
    pub fn ui(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let available = ctx.content_rect().size();
        let title = crate::i18n::tr("Connection report");
        if cfg!(target_os = "android") {
            // The phone's bottom sheet, tall and scrolling, instead of a desktop window.
            self.open = crate::mobile::sheet::show(ctx, "diagnostic-review", title, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(available.y * 0.75)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.with_layout(egui::Layout::top_down(crate::i18n::text_align()), |ui| {
                            self.content(ui)
                        });
                    });
            });
            return;
        }
        let width = crate::screens::dialog::width(available.x, WIDTH);
        self.open = crate::screens::dialog::show(ctx, "diagnostic-review", title, width, |ui| {
            self.content(ui);
        });
    }
    /// The source switch and a heading, then two columns on a wide window (the evidence on
    /// the leading side, what to share on the trailing side) or one column on a narrow one. Detail lives in
    /// tooltips.
    pub(super) fn content(&mut self, ui: &mut egui::Ui) {
        ui.with_layout(Layout::top_down(crate::i18n::text_align()), |ui| {
            self.column(ui)
        });
    }
    fn column(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = theme::GAP;
        let width = ui.available_width();
        #[cfg(feature = "dev-ui")]
        if self.previewing {
            crate::i18n::ui_label(
                ui,
                crate::i18n::tr("UI preview · synthetic evidence"),
                |rt| rt.color(theme::WARN),
            );
        }
        if self.call.is_some() && self.check.is_some() {
            self.source(ui, width.min(SOURCE_WIDTH));
        }
        let Some(snapshot) = self.frozen.as_ref() else {
            ui.add_space(12.0);
            crate::i18n::hover_text(
                crate::i18n::ui_label(ui, crate::i18n::tr("Nothing recorded yet"), |rt| {
                    rt.font(theme::bold(17.0))
                }),
                crate::i18n::tr(SENDS_NOTHING),
            );
            crate::i18n::ui_label(
                ui,
                crate::i18n::tr("Start a call or test your connection."),
                |rt| rt.color(theme::MUTED),
            );
            return;
        };
        header(ui, snapshot);
        if width >= TWO_COLUMNS {
            let gutter = theme::GAP * 2.0;
            let left = ((width - gutter) * 0.45).floor();
            let right = width - gutter - left;
            crate::i18n::row(ui, Align::Min, |ui| {
                ui.spacing_mut().item_spacing.x = gutter;
                ui.vertical(|ui| {
                    ui.set_width(left);
                    if let Some(snapshot) = self.frozen.as_ref() {
                        evidence(ui, snapshot, left);
                    }
                });
                ui.vertical(|ui| {
                    ui.set_width(right);
                    self.share(ui, right, TALL_PREVIEW);
                });
            });
        } else {
            evidence(ui, snapshot, width);
            self.share(ui, width, SHORT_PREVIEW);
        }
    }
    /// What to include, the exact text, and the actions.
    fn share(&mut self, ui: &mut egui::Ui, width: f32, preview_height: f32) {
        crate::i18n::hover_text(
            crate::i18n::ui_label(ui, crate::i18n::tr("Include"), |rt| {
                rt.font(theme::bold(15.0))
            }),
            crate::i18n::tr(
                "Both start off. Raw logs, names, chat, invitations and private keys are never included.",
            ),
        );
        let mut changed = crate::i18n::hover_text(
            toggle_row(
                ui,
                &mut self.include.addresses,
                crate::i18n::tr("IP addresses and ports"),
                "",
            ),
            crate::i18n::tr("The candidate addresses and ports this device tried."),
        )
        .changed();
        changed |= crate::i18n::hover_text(
            toggle_row(
                ui,
                &mut self.include.device_keys,
                crate::i18n::tr("Device public keys"),
                "",
            ),
            crate::i18n::tr("Public keys identify devices. They cannot be used to sign in."),
        )
        .changed();
        if changed {
            self.rebuild();
        }
        let rows = (preview_height / 16.0).floor() as usize;
        egui::Frame::new()
            .fill(theme::PAGE)
            .corner_radius(egui::CornerRadius::same(theme::RADIUS))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.set_width(width - 16.0);
                egui::ScrollArea::vertical()
                    .id_salt("report-preview")
                    .max_height(preview_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut shown = self.preview.as_str();
                        let mut layouter = preview_layouter;
                        crate::i18n::hover_text(ui.add(
                            egui::TextEdit::multiline(&mut shown)
                                .font(egui::TextStyle::Monospace)
                                .frame(egui::Frame::NONE)
                                .desired_width(ui.available_width())
                                .desired_rows(rows)
                                .layouter(&mut layouter),
                        ), crate::i18n::tr(
                                "Exactly what Copy puts on the clipboard. A snapshot: it does not retest the network.",
                            ),);
                    });
            });
        let copy_label = if self.copied {
            crate::i18n::tr("Copied")
        } else {
            crate::i18n::tr("Copy report")
        };
        let (refresh, copy) = pair(
            ui,
            width,
            Choice::new(Some(Icon::Refresh), crate::i18n::tr("Refresh"), Tone::Quiet).hint(
                crate::i18n::tr("Take a new snapshot of what this device recorded."),
            ),
            Choice::new(Some(Icon::Copy), copy_label, Tone::Primary)
                .hint(crate::i18n::tr("Copies the text above, nothing more.")),
        );
        if refresh.clicked() {
            self.capture();
        }
        if copy.clicked() {
            self.copy_preview(ui.ctx());
        }
    }
    /// Two equal buttons to choose between the call's report and the connection check's.
    fn source(&mut self, ui: &mut egui::Ui, width: f32) {
        let tone = |on: bool| if on { Tone::Primary } else { Tone::Quiet };
        let (call, check) = pair(
            ui,
            width,
            Choice::new(None, crate::i18n::tr("Call"), tone(!self.selected_check))
                .hint(crate::i18n::tr("The last or current call.")),
            Choice::new(None, crate::i18n::tr("Check"), tone(self.selected_check)).hint(
                crate::i18n::tr("The last Test these settings in Connection."),
            ),
        );
        let wanted = if call.clicked() {
            Some(false)
        } else if check.clicked() {
            Some(true)
        } else {
            None
        };
        if let Some(wanted) = wanted
            && wanted != self.selected_check
        {
            self.selected_check = wanted;
            self.include = Include::default();
            self.capture();
        }
    }
}

/// The column the desktop dialog asks for; the dialog narrows it to fit the window.
const WIDTH: f32 = 760.0;
/// From this column width the report splits into evidence and sharing columns.
const TWO_COLUMNS: f32 = 600.0;
/// The Call and Check switch never stretches wider than this.
const SOURCE_WIDTH: f32 = 320.0;
/// The report text's height beside the evidence, and on its own in one column.
const TALL_PREVIEW: f32 = 300.0;
const SHORT_PREVIEW: f32 = 180.0;
const SENDS_NOTHING: &str = "Recorded on this device. Opening this report sends nothing.";

fn heading(snapshot: &Snapshot) -> &'static str {
    let report = &snapshot.report;
    if report.ended {
        crate::i18n::tr("Call ended")
    } else if report.reconnecting {
        crate::i18n::tr("Reconnecting to the host")
    } else if report.started {
        crate::i18n::tr("Call in progress")
    } else {
        crate::i18n::tr("Connection check")
    }
}

fn scope_label(snapshot: &Snapshot) -> &'static str {
    let scope = snapshot.report.scope;
    if scope.local_only {
        crate::i18n::tr("Local only")
    } else if scope.relay_only {
        crate::i18n::tr("Hide my address · relay only")
    } else {
        crate::i18n::tr("Internet and local calls")
    }
}

fn state_colour(state: State) -> egui::Color32 {
    match state {
        State::Passed => theme::SPEAKING,
        State::Failed(_) => theme::WARN,
        _ => theme::MUTED,
    }
}

/// What arrived recently from one participant, in three words or fewer.
fn peer_media(audio: bool, video: bool) -> &'static str {
    match (audio, video) {
        (true, true) => crate::i18n::tr("audio and video"),
        (true, false) => crate::i18n::tr("audio only"),
        (false, true) => crate::i18n::tr("video only"),
        (false, false) => crate::i18n::tr("nothing yet"),
    }
}

/// The heading, then the call's scope and any problem on one muted line.
fn header(ui: &mut egui::Ui, snapshot: &Snapshot) {
    ui.spacing_mut().item_spacing.y = 2.0;
    crate::i18n::hover_text(
        crate::i18n::ui_label(ui, heading(snapshot), |rt| rt.font(theme::bold(20.0))),
        crate::i18n::tr(SENDS_NOTHING),
    );
    let scope = scope_label(snapshot);
    if !crate::i18n::is_rtl() {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(scope).color(theme::MUTED));
            if let Some(problem) = snapshot.problem() {
                ui.label(RichText::new("·").color(theme::MUTED));
                ui.label(RichText::new(crate::i18n::tr(problem.label())).color(theme::WARN))
                    .on_hover_text(crate::i18n::tr(problem.action()));
            }
        });
    } else if let Some(problem) = snapshot.problem() {
        let problem_text = crate::i18n::tr(problem.label());
        let font = egui::TextStyle::Body.resolve(ui.style());
        let measure = |text: &str| {
            crate::i18n::visual_galley(ui.painter(), text, font.clone(), theme::TEXT)
                .size()
                .x
        };
        let avail = ui.available_width();
        let scope_w = measure(scope);
        let problem_w = measure(problem_text);
        if scope_w <= avail && problem_w <= avail {
            crate::i18n::wrapped_row(ui, Align::Center, |ui| {
                crate::i18n::ui_nowrap_label(ui, scope, |rt| rt.color(theme::MUTED));
                ui.label(RichText::new("·").color(theme::MUTED));
                crate::i18n::hover_text(
                    crate::i18n::ui_nowrap_label(ui, problem_text, |rt| rt.color(theme::WARN)),
                    crate::i18n::tr(problem.action()),
                );
            });
        } else {
            crate::i18n::ui_label(ui, scope, |rt| rt.color(theme::MUTED));
            crate::i18n::hover_text(
                crate::i18n::ui_label(ui, problem_text, |rt| rt.color(theme::WARN)),
                crate::i18n::tr(problem.action()),
            );
        }
    } else {
        crate::i18n::ui_label(ui, scope, |rt| rt.color(theme::MUTED));
    }
    ui.spacing_mut().item_spacing.y = theme::GAP;
}

/// The connection steps and the media seen, as two titled panels `width` wide.
fn evidence(ui: &mut egui::Ui, snapshot: &Snapshot, width: f32) {
    crate::i18n::hover_text(
        section(ui, width, crate::i18n::tr("Connection"), |ui| {
            for step in Step::ALL {
                let state = snapshot.report.steps[step as usize];
                row(
                    ui,
                    crate::i18n::tr(step.label()),
                    crate::i18n::tr(state.label()),
                    state_colour(state),
                );
            }
        }),
        crate::i18n::tr(
            "A helper answering does not prove hosting permission, admission or media delivery.",
        ),
    );
    crate::i18n::hover_text(
        section(ui, width, crate::i18n::tr(snapshot.media_label()), |ui| {
            for peer in snapshot.peers.iter().take(super::MAX_PEERS) {
                let route = crate::i18n::tr(peer.route.label());
                let who = crate::i18n::trf(
                    "Participant {id} · {route}",
                    &[("id", &peer.id.to_string()), ("route", route)],
                );
                let media = peer_media(peer.audio_recent, peer.video_recent);
                row(ui, &who, media, theme::MUTED);
            }
            row(
                ui,
                crate::i18n::tr("Camera"),
                capture_label(snapshot.camera),
                theme::MUTED,
            );
            row(
                ui,
                crate::i18n::tr("Microphone"),
                capture_label(snapshot.microphone),
                theme::MUTED,
            );
        }),
        crate::i18n::tr(snapshot.media_action()),
    );
}

const ROW_FONT: f32 = 13.5;

/// A name at the leading edge and its value at the trailing edge. When both do not fit on one line
/// they become one wrapping line, so a row never pushes past its panel.
fn row(ui: &mut egui::Ui, name: &str, value: &str, colour: egui::Color32) {
    let font = egui::FontId::proportional(ROW_FONT);
    let measure = |text: &str| {
        crate::i18n::visual_galley(ui.painter(), text, font.clone(), theme::TEXT)
            .size()
            .x
    };
    if measure(name) + measure(value) + 16.0 <= ui.available_width() {
        crate::i18n::row(ui, Align::Center, |ui| {
            crate::i18n::ui_label(ui, name, |rt| rt.font(font.clone()).color(theme::TEXT));
            crate::i18n::end_row(ui, Align::Center, |ui| {
                crate::i18n::ui_label(ui, value, |rt| rt.font(font.clone()).color(colour));
            });
        });
    } else if crate::i18n::is_rtl() {
        crate::i18n::ui_colored_spans(
            ui,
            &[(name, theme::TEXT), (" · ", theme::MUTED), (value, colour)],
            font,
        );
    } else {
        ui.label(pair_text(name, value, colour));
    }
}

/// `name · value` on one left-aligned, wrapping line, the value in `colour`.
fn pair_text(name: &str, value: &str, colour: egui::Color32) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::proportional(ROW_FONT);
    job.append(
        name,
        0.0,
        egui::TextFormat::simple(font.clone(), theme::TEXT),
    );
    job.append(
        " · ",
        0.0,
        egui::TextFormat::simple(font.clone(), theme::MUTED),
    );
    job.append(value, 0.0, egui::TextFormat::simple(font, colour));
    job
}

/// A quiet rounded panel `width` wide with a bold title over its rows. Its response carries
/// the tooltip.
fn section(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    add: impl FnOnce(&mut egui::Ui),
) -> egui::Response {
    egui::Frame::new()
        .fill(theme::PAGE)
        .corner_radius(egui::CornerRadius::same(theme::RADIUS))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.with_layout(Layout::top_down(crate::i18n::text_align()), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                crate::i18n::ui_label(ui, title, |rt| rt.font(theme::bold(15.0)));
                add(ui);
            });
        })
        .response
}

/// Lays out the read-only report preview. epaint 0.37 can leave a row up to one glyph past the
/// wrap width when a word longer than the row (a device key) follows a space break, which
/// widened the window on phones depending on the key's characters. Reserving one monospace
/// glyph of wrap width keeps every row inside the box.
fn preview_layouter(
    ui: &egui::Ui,
    text: &dyn egui::TextBuffer,
    wrap_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let font = egui::TextStyle::Monospace.resolve(ui.style());
    let glyph = ui.fonts_mut(|fonts| fonts.glyph_width(&font, 'W'));
    let job = egui::text::LayoutJob::simple(
        text.as_str().to_owned(),
        font,
        ui.visuals().text_color(),
        (wrap_width - glyph).max(glyph),
    );
    ui.fonts_mut(|fonts| fonts.layout_job(job))
}

fn capture_label(state: Capture) -> &'static str {
    match state {
        Capture::Off => crate::i18n::tr("off"),
        Capture::Starting => crate::i18n::tr("waiting for frames"),
        Capture::Active => crate::i18n::tr("frames observed"),
        Capture::PermissionDenied => crate::i18n::tr("permission not granted"),
        Capture::Unavailable => crate::i18n::tr("unavailable"),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn review_is_frozen_and_reopening_resets_sensitive_choices() {
        let mut review = Review {
            call: Some(super::super::tests::example()),
            ..Default::default()
        };
        review.open();
        let shown = review.preview.clone();
        review.call.as_mut().expect("call").report.reconnecting = true;
        assert_eq!(
            review.preview, shown,
            "engine updates cannot alter the reviewed copy"
        );
        review.capture();
        assert_ne!(review.preview, shown);
        review.include = Include {
            addresses: true,
            device_keys: true,
        };
        review.rebuild();
        assert!(review.preview.contains("192.0.2.7"));
        review.open();
        assert_eq!(review.include, Include::default());
        assert!(!review.preview.contains("192.0.2.7"));
    }

    #[test]
    fn copied_text_is_exactly_the_frozen_preview() {
        let mut review = Review {
            call: Some(super::super::tests::example()),
            ..Default::default()
        };
        review.open();
        let expected = review.preview.clone();
        review.call = None;
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            review.copy_preview(ui.ctx())
        });
        assert!(output.platform_output.commands.iter().any(
            |command| matches!(command, egui::OutputCommand::CopyText(text) if text == &expected)
        ));
        assert!(review.copied);
        output.textures_delta.clear();
    }

    #[test]
    fn report_content_fits_phone_and_desktop_widths() {
        let ctx = egui::Context::default();
        theme::load_fonts(&ctx).expect("system fonts");
        theme::apply(&ctx);
        for width in [264.0, 320.0, 540.0, 600.0, 760.0] {
            let mut review = Review {
                call: Some(super::super::tests::example()),
                ..Default::default()
            };
            review.open();
            review.include = Include {
                addresses: true,
                device_keys: true,
            };
            review.rebuild();
            for _ in 0..3 {
                let mut used = 0.0;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width + 32.0, 2400.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                            egui::Rect::from_min_size(
                                egui::pos2(8.0, 8.0),
                                egui::vec2(width, 2300.0),
                            ),
                        ));
                        review.content(&mut child);
                        used = child.min_rect().width();
                    },
                );
                output.textures_delta.clear();
                assert!(used <= width + 1.0, "report expanded {used} beyond {width}");
            }
        }
    }

    /// Device keys are random, and some keys used to wrap one glyph past the phone width.
    #[test]
    fn report_fits_a_phone_for_any_device_key() {
        let ctx = egui::Context::default();
        theme::load_fonts(&ctx).expect("system fonts");
        theme::apply(&ctx);
        let width = 264.0;
        for _ in 0..100 {
            let snapshot = super::super::tests::example();
            let key = veil_net::node_addr::key_text(&snapshot.own_device.expect("device"));
            let mut review = Review {
                call: Some(snapshot),
                ..Default::default()
            };
            review.open();
            review.include = Include {
                addresses: true,
                device_keys: true,
            };
            review.rebuild();
            let mut used = 0.0;
            for _ in 0..3 {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(width + 32.0, 2400.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                            egui::Rect::from_min_size(
                                egui::pos2(8.0, 8.0),
                                egui::vec2(width, 2300.0),
                            ),
                        ));
                        review.content(&mut child);
                        used = child.min_rect().width();
                    },
                );
                output.textures_delta.clear();
            }
            assert!(
                used <= width + 1.0,
                "key {key} expanded the report to {used}"
            );
        }
    }
}
