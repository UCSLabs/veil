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
    // Windows / macOS OS preferred language tags are used when POSIX env vars are absent.
    assert_eq!(
        locale::system_language_from(get(&[]), || vec![String::from("he-IL")]),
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
                font,
                egui::Color32::WHITE,
                70.0,
            );
            if let Some(row) = trunc.rows.first() {
                let mut glyphs: Vec<_> = row.glyphs.iter().filter(|g| g.size().x > 0.0).collect();
                glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
                truncated_visual = glyphs.iter().map(|g| g.chr).collect();
            }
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
