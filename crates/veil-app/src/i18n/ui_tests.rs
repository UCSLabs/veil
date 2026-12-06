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
