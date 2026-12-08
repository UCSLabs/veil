//! Additional unit and headless UI tests for locale precedence, truncation, galleys, and tooltips.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use eframe::egui;

use super::*;

#[test]
fn system_language_respects_gettext_precedence_and_os_fallback() {
    let get = |pairs: &[(&str, &str)]| {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    };

    // `LANGUAGE` overrides `LANG`/`LC_ALL` when the locale is not `C`/`POSIX`.
    assert_eq!(
        locale::system_language_from(
            get(&[("LANG", "en_US.UTF-8"), ("LANGUAGE", "fr:he")]),
            Vec::new
        ),
        Lang::He
    );
    // `LC_ALL=C` or `LANG=C` suppresses `LANGUAGE` per gettext semantics.
    assert_eq!(
        locale::system_language_from(get(&[("LC_ALL", "C"), ("LANGUAGE", "he")]), || vec![
            String::from("he-IL")
        ]),
        Lang::En
    );
    assert_eq!(
        locale::system_language_from(get(&[("LANG", "POSIX"), ("LANGUAGE", "he")]), || vec![
            String::from("he-IL")
        ]),
        Lang::En
    );
    assert_eq!(
        locale::system_language_from(
            get(&[("LC_MESSAGES", "C.UTF-8"), ("LANGUAGE", "he")]),
            || vec![String::from("he-IL")]
        ),
        Lang::En
    );
    // Explicit `LANGUAGE` entries stop at `C`/`POSIX` and fall back to English when exhausted.
    assert_eq!(
        locale::system_language_from(
            get(&[("LANG", "he_IL.UTF-8"), ("LANGUAGE", "C:he")]),
            Vec::new
        ),
        Lang::En
    );
    assert_eq!(
        locale::system_language_from(
            get(&[("LANG", "he_IL.UTF-8"), ("LANGUAGE", "POSIX:he")]),
            Vec::new
        ),
        Lang::En
    );
    assert_eq!(
        locale::system_language_from(
            get(&[("LANG", "he_IL.UTF-8"), ("LANGUAGE", "he:C")]),
            Vec::new
        ),
        Lang::He
    );
    assert_eq!(
        locale::system_language_from(
            get(&[("LANG", "he_IL.UTF-8"), ("LANGUAGE", "fr")]),
            || vec![String::from("he-IL")]
        ),
        Lang::En
    );
    // Windows / macOS OS preferred language tags are used when POSIX env vars are absent.
    assert_eq!(
        locale::system_language_from(get(&[]), || vec![String::from("he-IL")]),
        Lang::He
    );
    // Unsupported POSIX locale (when `LANGUAGE` is unset) falls through to OS preferred languages.
    assert_eq!(
        locale::system_language_from(get(&[("LANG", "de_DE.UTF-8")]), || vec![String::from(
            "he-IL"
        )]),
        Lang::He
    );
    assert_eq!(
        locale::system_language_from(get(&[]), || vec![
            String::from("en-US"),
            String::from("he-IL")
        ]),
        Lang::En
    );
}

#[test]
fn single_line_visual_galley_starts_at_left_origin_and_truncates_from_logical_end() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut min_x = f32::NAN;
    let mut truncated_visual = String::new();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480.0, 120.0),
            )),
            ..Default::default()
        },
        |ui| {
            let font = egui::FontId::proportional(14.0);
            let single = visual_galley(ui.painter(), "דנה כהן", font.clone(), egui::Color32::WHITE);
            min_x = single.rect.min.x;

            let trunc = truncated_galley(
                ui.painter(),
                "דנה כהן אברהמי לוינסון",
                font.clone(),
                egui::Color32::WHITE,
                70.0,
            );
            let was_elided = trunc.elided;
            if let Some(row) = trunc.galley.rows.first() {
                let mut glyphs: Vec<_> = row.glyphs.iter().filter(|g| g.size().x > 0.0).collect();
                glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
                truncated_visual = glyphs.iter().map(|g| g.chr).collect();
            }
            let fit = truncated_galley(ui.painter(), "דנה כהן", font, egui::Color32::WHITE, 200.0);
            let fit_elided = fit.elided;
            assert!(was_elided, "shortened RTL galley must set elided = true");
            assert!(!fit_elided, "fitting RTL galley must set elided = false");
        },
    );
    output.textures_delta.clear();

    assert_eq!(min_x, 0.0, "single-line visual_galley must keep min.x == 0");
    assert!(
        truncated_visual.starts_with('…') && truncated_visual.contains("הנד"),
        "expected logical start 'דנה' retained with ellipsis at visual left, got {truncated_visual:?}"
    );
    set_current(Lang::En);
}

#[test]
fn hover_text_attaches_logical_accesskit_description() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);
    ctx.enable_accesskit();

    let logical_tip = "שרת הניווט אינו מגיב כרגע.";
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480.0, 120.0),
            )),
            ..Default::default()
        },
        |ui| {
            let btn = ui.button("בדיקה");
            set_button_name(ui, &btn, false, "בדיקה");
            let _ = hover_text(btn, logical_tip);
        },
    );
    output.textures_delta.clear();

    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let has_logical_desc = update
        .nodes
        .iter()
        .any(|(_, node)| node.description() == Some(logical_tip));
    assert!(
        has_logical_desc,
        "expected logical Hebrew tooltip description in AccessKit"
    );
    set_current(Lang::En);
}

#[test]
fn visual_sections_preserve_percent_currency_and_arabic_indic_digits() {
    let pct = bidi::visual_sections("עוצמת שמע: 75%");
    assert_eq!(
        pct.first().map(String::as_str),
        Some("75% :"),
        "expected 75% intact at visual left in visual_sections, got {pct:?}"
    );
    let usd = bidi::visual_sections("מחיר: $50");
    assert_eq!(
        usd.first().map(String::as_str),
        Some("$50 :"),
        "expected $50 intact at visual left in visual_sections, got {usd:?}"
    );
    assert!(!bidi::contains_rtl("٠١٢٣"));
    let arabic_digits = bidi::visual_sections("שלום ٠١٢٣");
    assert_eq!(
        arabic_digits.first().map(String::as_str),
        Some("٠١٢٣ "),
        "expected Arabic-Indic digits preserved LTR, got {arabic_digits:?}"
    );
}

#[test]
fn row_container_does_not_expand_to_full_panel_height() {
    let _guard = lock_lang_for_test();
    for lang in [Lang::En, Lang::He] {
        set_current(lang);
        let ctx = egui::Context::default();
        let _ = crate::theme::load_fonts(&ctx);
        crate::theme::apply(&ctx);
        let mut next_y = f32::NAN;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(480.0, 800.0),
                )),
                ..Default::default()
            },
            |ui| {
                egui::Panel::right("test_panel")
                    .exact_size(340.0)
                    .show(ui, |ui| {
                        row(ui, egui::Align::Center, |ui| {
                            ui_plain_label(ui, tr("People"));
                            end_row(ui, egui::Align::Center, |ui| {
                                let _ = ui.button("X");
                            });
                        });
                        next_y = ui_plain_label(ui, tr("Invite")).rect.top();
                    });
            },
        );
        output.textures_delta.clear();
        assert!(
            next_y < 80.0,
            "row in {lang:?} must not consume full panel height (next widget y={next_y})"
        );
    }
    set_current(Lang::En);
}

#[test]
fn oversized_tokens_wrap_and_ltr_rich_label_respects_centering() {
    let _guard = lock_lang_for_test();
    set_current(Lang::En);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut wrapped = Vec::new();
    let mut center_x = f32::NAN;
    let mut hebrew_glyphs_in_ltr = false;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| {
            let font = egui::FontId::proportional(14.0);
            wrapped = wrapped_logical_lines(
                ui,
                "https://example.invalid/very/long/unbroken/path/segment/here",
                &font,
                90.0,
            );
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                let resp = rich_label(ui, "Centered", font.clone(), egui::Color32::WHITE);
                center_x = resp.rect.center().x;
            });
            hebrew_glyphs_in_ltr = "עברית"
                .chars()
                .all(|ch| ui.fonts_mut(|f| f.has_glyph(&font, ch)));
        },
    );
    output.textures_delta.clear();

    assert!(
        wrapped.len() >= 2,
        "expected oversized token to split across lines: {wrapped:?}"
    );
    assert!(
        (center_x - 200.0).abs() < 40.0,
        "expected centered rich_label near x=200, got {center_x}"
    );
    if crate::theme::build_fonts().is_ok_and(|(defs, _)| defs.font_data.contains_key("hebrew")) {
        assert!(
            hebrew_glyphs_in_ltr,
            "expected Hebrew glyphs available in LTR for the language selector"
        );
    }
}

#[test]
fn nowrap_grid_label_keeps_multiword_cell_on_one_line() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut cell_h = f32::NAN;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| {
            egui::Grid::new("stats_grid_test").show(ui, |ui| {
                let resp = ui_nowrap_label(ui, "Alice Bob", |rt| rt.monospace().size(11.5));
                cell_h = resp.rect.height();
                ui.end_row();
            });
        },
    );
    output.textures_delta.clear();
    assert!(
        cell_h < 22.0,
        "expected single-line cell height, got {cell_h}"
    );
    set_current(Lang::En);
}

#[test]
fn mobile_label_and_wrapped_row_wrap_before_visual_order() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut mobile_h = 0.0_f32;
    let mut wrapped_h = 0.0_f32;
    let mut wide_h = 0.0_f32;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(260.0, 400.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui.allocate_ui(egui::vec2(170.0, 200.0), |ui| {
                let resp = crate::mobile::widgets::label(
                    ui,
                    "מישהו ממתין בחדר ההמתנה לפני האישור",
                    14.0,
                    false,
                    egui::Color32::WHITE,
                );
                mobile_h = resp.rect.height();
            });
            ui.allocate_ui(egui::vec2(170.0, 120.0), |ui| {
                let resp = wrapped_row(ui, egui::Align::Center, |ui| {
                    ui_nowrap_label(ui, "הסתרת הכתובת שלי", |rt| rt);
                    ui_nowrap_label(ui, "הגישה לרשת נדחתה", |rt| rt);
                });
                wrapped_h = resp.response.rect.height();
            });
            ui.allocate_ui(egui::vec2(600.0, 120.0), |ui| {
                let resp = wrapped_row(ui, egui::Align::Center, |ui| {
                    ui_nowrap_label(ui, "הסתרת הכתובת", |rt| rt);
                    ui_nowrap_label(ui, "תקלה", |rt| rt);
                });
                wide_h = resp.response.rect.height();
            });
        },
    );
    output.textures_delta.clear();
    assert!(
        mobile_h > 25.0,
        "expected wrapped mobile label height > 25, got {mobile_h}"
    );
    assert!(
        wrapped_h > wide_h + 6.0,
        "expected wrapped_row to wrap onto 2 lines when narrow ({wrapped_h} vs {wide_h})"
    );
    set_current(Lang::En);
}

#[test]
#[allow(clippy::expect_used)]
fn rich_label_respects_disabled_state_and_ui_label_allows_ltr_selection_in_hebrew() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);
    ctx.enable_accesskit();

    let mut latin_selectable = false;
    let mut hebrew_selectable = true;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480.0, 240.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui.add_enabled_ui(false, |ui| {
                let _ = label(ui, "שלום");
            });
            latin_selectable = ui_plain_label(ui, "VEIL-1234")
                .sense
                .intersects(egui::Sense::drag());
            hebrew_selectable = ui_plain_label(ui, "בדיקה")
                .sense
                .intersects(egui::Sense::drag());
            ui_colored_spans(
                ui,
                &[
                    ("חיבור", crate::theme::TEXT),
                    (" · ", crate::theme::MUTED),
                    ("ממתין", crate::theme::WARN),
                ],
                egui::FontId::proportional(13.5),
            );
        },
    );
    output.textures_delta.clear();
    assert!(
        latin_selectable,
        "plain ASCII label should stay selectable in Hebrew mode"
    );
    assert!(
        !hebrew_selectable,
        "visually reordered Hebrew label should disable selection"
    );
    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let disabled_label = update
        .nodes
        .iter()
        .find(|(_, node)| node.label().or_else(|| node.value()) == Some("שלום"))
        .map(|(_, node)| node.is_disabled());
    assert_eq!(disabled_label, Some(true));
    let has_pair_label = update
        .nodes
        .iter()
        .any(|(_, node)| node.label().or_else(|| node.value()) == Some("חיבור · ממתין"));
    assert!(
        has_pair_label,
        "expected logical AccessKit label for ui_colored_spans"
    );
    set_current(Lang::En);
}

#[test]
fn wrapped_ascii_label_in_hebrew_mode_copies_logical_text_without_line_break() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut label_rect = egui::Rect::NOTHING;
    let mut wrapped_rows = 0usize;
    let frame = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(64.0, 120.0),
        )),
        ..Default::default()
    };
    let mut first = ctx.run_ui(frame.clone(), |ui| {
        ui.set_max_width(42.0);
        label_rect = ui_plain_label(ui, "VEIL-1234").rect;
    });
    for shape in &first.shapes {
        if let egui::epaint::ClippedShape {
            shape: egui::epaint::Shape::Text(text),
            ..
        } = shape
            && text.galley.text() == "VEIL-1234"
        {
            wrapped_rows = text.galley.rows.len();
        }
    }
    first.textures_delta.clear();
    assert!(
        wrapped_rows > 1,
        "expected narrow ASCII label to wrap across multiple rows, got {wrapped_rows}"
    );

    let drag_start = egui::pos2(label_rect.left() + 1.0, label_rect.top() + 4.0);
    let drag_end = egui::pos2(label_rect.right() - 1.0, label_rect.bottom() - 4.0);
    let mut select = ctx.run_ui(
        egui::RawInput {
            screen_rect: frame.screen_rect,
            events: vec![
                egui::Event::PointerMoved(drag_start),
                egui::Event::PointerButton {
                    pos: drag_start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerMoved(drag_end),
                egui::Event::PointerButton {
                    pos: drag_end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Copy,
            ],
            ..Default::default()
        },
        |ui| {
            ui.set_max_width(42.0);
            let _ = ui_plain_label(ui, "VEIL-1234");
        },
    );
    select.textures_delta.clear();
    let copied = select.platform_output.commands.iter().find_map(|cmd| {
        if let egui::OutputCommand::CopyText(text) = cmd {
            Some(text.as_str())
        } else {
            None
        }
    });
    assert_eq!(
        copied,
        Some("VEIL-1234"),
        "copying wrapped ASCII label in Hebrew mode must return logical text without inserted newlines"
    );
    set_current(Lang::En);
}

#[test]
fn ui_colored_spans_preserves_span_colors_wrapped_and_unwrapped() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let spans = [
        ("חיבור", crate::theme::TEXT),
        (" · ", crate::theme::MUTED),
        ("ממתין", crate::theme::WARN),
    ];

    for (width, min_rows) in [(480.0, 1usize), (28.0, 4usize)] {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width + 16.0, 240.0),
                )),
                ..Default::default()
            },
            |ui| {
                ui.set_max_width(width);
                ui_colored_spans(ui, &spans, egui::FontId::proportional(13.5));
            },
        );
        output.textures_delta.clear();
        let text_shape = output
            .shapes
            .iter()
            .find_map(|cs| match &cs.shape {
                egui::epaint::Shape::Text(ts) => Some(ts),
                _ => None,
            })
            .expect("rendered text shape for ui_colored_spans");
        assert!(
            text_shape.galley.rows.len() >= min_rows,
            "expected >= {min_rows} rows at width {width}, got {}",
            text_shape.galley.rows.len()
        );
        if min_rows == 1 {
            assert_eq!(text_shape.galley.rows.len(), 1);
        }
        let job = &text_shape.galley.job;
        let colored: Vec<(&str, egui::Color32)> = job
            .sections
            .iter()
            .filter_map(|sec| {
                let s = &job.text[sec.byte_range.start.0..sec.byte_range.end.0];
                (s != "\n").then_some((s, sec.format.color))
            })
            .collect();
        if min_rows > 1 {
            let reassembled_text: String = colored
                .iter()
                .filter(|(_, c)| *c == crate::theme::TEXT)
                .map(|(s, _)| *s)
                .collect();
            let reassembled_warn: String = colored
                .iter()
                .filter(|(_, c)| *c == crate::theme::WARN)
                .map(|(s, _)| *s)
                .collect();
            assert!(
                colored
                    .iter()
                    .filter(|(_, c)| *c == crate::theme::TEXT)
                    .count()
                    >= 2,
                "expected first span to wrap across >= 2 coloured chunks at width {width}: {colored:?}"
            );
            assert!(
                !reassembled_text.is_empty() && !reassembled_warn.is_empty(),
                "expected non-empty reassembled coloured chunks: {colored:?}"
            );
        } else {
            assert!(
                colored
                    .iter()
                    .any(|(s, c)| s.contains("חיבור") && *c == crate::theme::TEXT),
                "expected TEXT color on חיבור in {colored:?}"
            );
            assert!(
                colored
                    .iter()
                    .any(|(s, c)| s.contains("ממתין") && *c == crate::theme::WARN),
                "expected WARN color on ממתין in {colored:?}"
            );
        }
        assert!(
            colored
                .iter()
                .any(|(s, c)| s.contains('·') && *c == crate::theme::MUTED),
            "expected MUTED color on · in {colored:?}"
        );
    }
    set_current(Lang::En);
}

#[test]
#[allow(clippy::expect_used)]
fn set_link_name_preserves_link_role_in_rtl() {
    let _guard = lock_lang_for_test();
    let _lang = LangGuard::set(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);
    ctx.enable_accesskit();

    let expected = tr("Connection report");
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(320.0, 120.0),
            )),
            ..Default::default()
        },
        |ui| {
            let lbl = tr("Connection report");
            let resp = ui.link(display_body(ui, lbl));
            set_link_name(ui, &resp, lbl);
        },
    );
    output.textures_delta.clear();
    let update = output.platform_output.accesskit_update.expect("accesskit");
    let link_ok = update.nodes.iter().any(|(_, node)| {
        node.role() == egui::accesskit::Role::Link && node.label() == Some(expected)
    });
    assert!(
        link_ok,
        "expected Role::Link with logical label {expected:?}"
    );
}

#[test]
#[allow(clippy::expect_used)]
fn text_edit_hint_aligns_to_start_edge_in_ltr_and_rtl() {
    let _guard = lock_lang_for_test();
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let render_hint = |lang: Lang| {
        let _lang = LangGuard::set(lang);
        let mut field_rect = egui::Rect::NOTHING;
        let input_align = if is_rtl() {
            egui::Align2::RIGHT_CENTER
        } else {
            egui::Align2::LEFT_CENTER
        };
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320.0, 120.0),
                )),
                ..Default::default()
            },
            |ui| {
                let hint = rich_widget(ui, tr("Type a message"), |rt| rt);
                let mut draft = String::new();
                field_rect = ui
                    .add(
                        egui::TextEdit::singleline(&mut draft)
                            .hint_text(hint)
                            .align(input_align)
                            .desired_width(240.0),
                    )
                    .rect;
            },
        );
        output.textures_delta.clear();
        let hint_shape = output
            .shapes
            .iter()
            .find_map(|cs| match &cs.shape {
                egui::epaint::Shape::Text(ts) if !ts.galley.job.text.is_empty() => Some(ts),
                _ => None,
            })
            .expect("rendered hint TextShape");
        (
            hint_shape.visual_bounding_rect(),
            field_rect,
            hint_shape.galley.job.text.clone(),
        )
    };

    let (en_hint, en_field, en_text) = render_hint(Lang::En);
    assert_eq!(en_text, "Type a message");
    assert!(
        en_hint.center().x < en_field.center().x && en_hint.left() >= en_field.left(),
        "expected LTR hint {en_hint:?} near left edge of field {en_field:?}"
    );

    let (he_hint, he_field, he_text) = render_hint(Lang::He);
    let expected_he_logical = tr_in(Lang::He, "Type a message");
    assert_ne!(expected_he_logical, "Type a message");
    assert!(
        he_text
            .chars()
            .any(|c| ('\u{0590}'..='\u{05FF}').contains(&c)),
        "expected Hebrew characters in rendered hint {he_text:?}"
    );
    assert_eq!(he_text, bidi::visual_sections(expected_he_logical).concat());
    assert!(
        he_hint.center().x > he_field.center().x && he_hint.right() <= he_field.right(),
        "expected RTL hint {he_hint:?} near right edge of field {he_field:?}"
    );
}
