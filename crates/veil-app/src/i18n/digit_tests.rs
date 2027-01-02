//! Drawn order of Arabic-Indic digits. These check shaped glyph positions, not section text:
//! `harfrust` guesses a direction for each run, so a correct section can still draw reversed.
#![allow(clippy::expect_used)]

use eframe::egui;

use super::*;

/// The characters of `logical` as painted, left to right, through [`visual_galley`].
fn drawn(ctx: &egui::Context, logical: &str) -> String {
    let mut drawn = String::new();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let galley = visual_galley(
            ui.painter(),
            logical,
            egui::FontId::proportional(14.0),
            egui::Color32::WHITE,
        );
        let mut glyphs: Vec<_> = galley
            .rows
            .iter()
            .flat_map(|row| &row.glyphs)
            .filter(|g| g.size().x > 0.0)
            .collect();
        glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
        drawn = glyphs.iter().map(|g| g.chr).collect();
    });
    output.textures_delta.clear();
    drawn
}

#[test]
fn arabic_indic_digits_are_drawn_left_to_right() {
    let _lock = lock_lang_for_test();
    let _he = LangGuard::set(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut wrong = Vec::new();
    for (logical, expected) in [
        // U+0660..=U+0669, then U+06F0..=U+06F9.
        ("אב٣٤גד", "דג٣٤בא"),
        ("אב۳۴גד", "דג۳۴בא"),
        ("שלום ٠١٢٣٤٥٦٧٨٩", "٠١٢٣٤٥٦٧٨٩ םולש"),
        ("שלום ۰۱۲۳۴۵۶۷۸۹", "۰۱۲۳۴۵۶۷۸۹ םולש"),
        // Digits sharing a run with Latin text and separators.
        ("שלום ۱۲:۳۴ Veil", "۱۲:۳۴ Veil םולש"),
        // No Hebrew at all, such as a wrapped line holding only a number.
        ("٣٤", "٣٤"),
        ("۳۴", "۳۴"),
        ("۳۴ Veil", "۳۴ Veil"),
    ] {
        let got = drawn(&ctx, logical);
        if got != expected {
            wrong.push(format!("{logical:?}: drew {got:?}, expected {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
