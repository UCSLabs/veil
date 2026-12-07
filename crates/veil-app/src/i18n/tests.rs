//! Unit and headless UI tests for localization, RTL layout, and BiDi reordering.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::{HashMap, HashSet};
use std::path::Path;

use eframe::egui;

use super::*;

#[test]
fn normalizes_legacy_hebrew_tags_and_classifications() {
    assert_eq!(normalize_lang_tag("iw"), "he");
    assert_eq!(normalize_lang_tag("iw-IL"), "he-il");
    assert_eq!(normalize_lang_tag("iw_IL.UTF-8"), "he-il");
    assert_eq!(normalize_lang_tag("he-IL"), "he-il");
    assert_eq!(normalize_lang_tag("en_US.UTF-8"), "en-us");

    assert_eq!(Lang::from_tag("iw-IL"), Some(Lang::He));
    assert_eq!(Lang::from_tag("HE_IL"), Some(Lang::He));
    assert_eq!(Lang::from_tag("en-GB"), Some(Lang::En));
    assert_eq!(Lang::from_tag("fr-FR"), None);

    assert!(is_rtl_code("he"));
    assert!(is_rtl_code("iw-IL"));
    assert!(is_rtl_code("ar"));
    assert!(is_rtl_code("ku-Arab"));
    assert!(!is_rtl_code("en"));
    assert!(!is_rtl_code("ku-Latn-TR"));
    assert!(!is_rtl_code("x-he"));
    assert!(!is_rtl_code(""));
}

#[test]
fn bidi_visual_order_handles_mixed_runs_brackets_and_graphemes() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);

    let pure_ascii = "VEIL-A 123";
    assert_eq!(display(pure_ascii).as_ref(), pure_ascii);

    // Numbers, paths, versions, and parenthesized ASCII stay intact as cohesive LTR runs.
    let mixed = bidi::visual_order("גרסה v0.1.18 (1,234 משתתפים)");
    assert!(mixed.contains("v0.1.18"), "{mixed}");
    assert!(mixed.contains("1,234"), "{mixed}");

    // Pure Hebrew parenthesized caption mirrors outer punctuation and reverses inner Hebrew words.
    let pure_he_paren = bidi::visual_order("(שלום)");
    assert_eq!(pure_he_paren, "(םולש)");

    // Hebrew shortcut caption keeps `(Ctrl+Q)` as a cohesive LTR span cleanly placed beside Hebrew.
    let shortcut = bidi::visual_order("יציאה (Ctrl+Q)");
    assert!(shortcut.contains("(Ctrl+Q)"), "{shortcut}");

    // Combining niqqud stays attached to its base consonant when visually reversed.
    let niqqud = bidi::visual_order("שָׁלוֹם");
    assert!(niqqud.starts_with('ם'));
    assert!(niqqud.ends_with("שָׁ"));

    // Reset to English so sibling tests stay unaffected.
    set_current(Lang::En);
}

#[test]
fn hebrew_catalog_parses_cleanly_without_duplicates_or_bidi_controls() {
    let (entries, errors) = parse_entries(HE_TSV);
    assert!(errors.is_empty(), "TSV parse errors: {errors:?}");
    assert!(entries.len() > 600, "unexpectedly small catalog");

    let mut seen: HashSet<(&str, &str)> = HashSet::new();
    for (ctx, src, tgt) in &entries {
        assert!(!tgt.trim().is_empty(), "empty target for {src:?}");
        assert!(
            seen.insert((ctx, src)),
            "duplicate entry: ({ctx:?}, {src:?})"
        );
        assert!(
            !tgt.chars()
                .any(|c| matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')),
            "unexpected BiDi control character in {src:?} => {tgt:?}"
        );
        if *ctx == "@plural" {
            let forms: Vec<_> = tgt.split('|').collect();
            assert!(
                forms.len() == 3 || forms.len() == 4,
                "plural row needs 3 or 4 CLDR forms: {src:?}"
            );
            let src_ph = placeholders(src);
            for (idx, form) in forms.iter().enumerate() {
                let form_ph = placeholders(form);
                if idx < 2 {
                    assert!(
                        form_ph.is_subset(&src_ph),
                        "unexpected placeholder in plural form {src:?} => {form:?}"
                    );
                } else {
                    assert_eq!(
                        src_ph, form_ph,
                        "placeholder mismatch in plural form {src:?} => {form:?}"
                    );
                }
            }
        } else {
            let src_ph = placeholders(src);
            let tgt_ph = placeholders(tgt);
            assert_eq!(src_ph, tgt_ph, "placeholder mismatch in {src:?} => {tgt:?}");
            assert!(
                !src.contains("â€") && !src.contains("Ã"),
                "mojibake in source key {src:?}"
            );
            if src.ends_with('…') {
                assert!(
                    tgt.ends_with('…'),
                    "missing ellipsis in Hebrew target for {src:?} => {tgt:?}"
                );
            }
            if src.len() >= 120 {
                let src_sents = sentence_count(src);
                let tgt_sents = sentence_count(tgt);
                assert!(
                    tgt_sents + 1 >= src_sents,
                    "possible dropped sentence in {src:?} ({src_sents} vs {tgt_sents}): {tgt:?}"
                );
            }
        }
    }
}

#[test]
fn hebrew_plural_follows_cldr_forms_including_many() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    assert_eq!(
        plural("1 person verified|{n} people verified", 1),
        "משתתף אחד אומת"
    );
    assert_eq!(
        plural("1 person verified|{n} people verified", 2),
        "2 משתתפים אומתו"
    );
    assert_eq!(
        plural("1 person verified|{n} people verified", 5),
        "5 משתתפים אומתו"
    );
    assert_eq!(
        plural("1 person verified|{n} people verified", 20),
        "20 משתתפים אומתו"
    );

    // 4-form CLDR Hebrew selection picks `many` for 10, 20, 100 and falls back to `other` on 3-form.
    let four = ["שנה אחת", "שנתיים", "{n} שנים", "{n} שנה"];
    assert_eq!(catalog::select_hebrew_plural_form(&four, 1), "שנה אחת");
    assert_eq!(catalog::select_hebrew_plural_form(&four, 2), "שנתיים");
    assert_eq!(catalog::select_hebrew_plural_form(&four, 5), "{n} שנים");
    assert_eq!(catalog::select_hebrew_plural_form(&four, 10), "{n} שנה");
    assert_eq!(catalog::select_hebrew_plural_form(&four, 20), "{n} שנה");
    assert_eq!(catalog::select_hebrew_plural_form(&four, 100), "{n} שנה");

    set_current(Lang::En);
    assert_eq!(
        plural("1 person verified|{n} people verified", 1),
        "1 person verified"
    );
    assert_eq!(
        plural("1 person verified|{n} people verified", 2),
        "2 people verified"
    );
}

#[test]
fn every_source_i18n_key_exists_in_hebrew_catalog() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let (entries, errors) = parse_entries(HE_TSV);
    assert!(errors.is_empty(), "TSV parse errors: {errors:?}");
    let mut plain = HashMap::new();
    let mut plurals = HashSet::new();
    for (ctx, src, tgt) in entries {
        let src = unescape(src).into_owned();
        if ctx == "@plural" {
            plurals.insert(src);
        } else if ctx.is_empty() {
            plain.insert(src, tgt);
        }
    }

    let mut sources = Vec::new();
    collect_rs_files(&manifest, &mut sources);
    let mut const_strs: HashMap<String, String> = HashMap::new();
    for file in &sources {
        let text = std::fs::read_to_string(file).expect("read rust source");
        collect_const_strs(&text, &mut const_strs);
    }

    let mut missing = Vec::new();
    for file in &sources {
        if file.components().any(|c| c.as_os_str() == "i18n") {
            continue;
        }
        let text = std::fs::read_to_string(file).expect("read rust source");
        for kind in ["tr(", "trf("] {
            for expr in extract_call_first_args(&text, kind) {
                for key in resolve_keys_in_expr(&expr, &const_strs) {
                    if !plain.contains_key(key.as_str()) {
                        missing.push(format!("{}: {key}", file.display()));
                    }
                }
            }
        }
        for expr in extract_call_first_args(&text, "plural(") {
            for key in resolve_keys_in_expr(&expr, &const_strs) {
                if !plurals.contains(key.as_str()) {
                    missing.push(format!("{} (plural): {key}", file.display()));
                }
            }
        }
    }

    // Verify dynamic `&'static str` helper methods return keys present in `he.tsv`.
    for step in crate::diagnostics::Step::ALL {
        if !plain.contains_key(step.label()) {
            missing.push(format!("Step::label: {}", step.label()));
        }
    }
    for state in [
        crate::diagnostics::State::Unchecked,
        crate::diagnostics::State::Waiting,
        crate::diagnostics::State::Passed,
        crate::diagnostics::State::Skipped,
    ] {
        if !plain.contains_key(state.label()) {
            missing.push(format!("State::label: {}", state.label()));
        }
    }
    for problem in crate::diagnostics::Problem::ALL {
        if !plain.contains_key(problem.label()) {
            missing.push(format!("Problem::label: {}", problem.label()));
        }
        if !plain.contains_key(problem.action()) {
            missing.push(format!("Problem::action: {}", problem.action()));
        }
    }
    for route in [
        crate::model::LinkPath::Direct,
        crate::model::LinkPath::Punched,
        crate::model::LinkPath::Relayed,
        crate::model::LinkPath::Forwarder,
        crate::model::LinkPath::Pending,
    ] {
        if !plain.contains_key(route.label()) {
            missing.push(format!("LinkPath::label: {}", route.label()));
        }
    }
    for bar in [
        crate::model::handover::Bar::Good,
        crate::model::handover::Bar::Ok,
        crate::model::handover::Bar::Poor,
    ] {
        if !plain.contains_key(bar.label()) {
            missing.push(format!("handover::Bar::label: {}", bar.label()));
        }
    }
    for choice in crate::data_use::DataUse::ALL {
        if !plain.contains_key(choice.label()) {
            missing.push(format!("DataUse::label: {}", choice.label()));
        }
        if !plain.contains_key(choice.help()) {
            missing.push(format!("DataUse::help: {}", choice.help()));
        }
    }
    for label in [
        "No other admitted participants",
        "Recent decoded media received",
        "No recent decoded media observed",
        "Ask the other participants whether they are sending audio or video. A media link or shared keys alone do not prove delivery; silent or disabled capture may be intentional. This report cannot prove what another device receives.",
    ] {
        if !plain.contains_key(label) {
            missing.push(format!("Snapshot media: {label}"));
        }
    }
    for f in veil_media::Filter::ALL {
        let lbl = crate::screens::effects::filter_label(f);
        if !plain.contains_key(lbl) {
            missing.push(format!("Filter label: {lbl}"));
        }
    }
    for b in veil_media::Blur::ALL {
        let lbl = crate::screens::effects::blur_label(b);
        if !plain.contains_key(lbl) {
            missing.push(format!("Blur label: {lbl}"));
        }
    }

    assert!(
        missing.is_empty(),
        "Missing Hebrew translations:\n{}",
        missing.join("\n")
    );
}

#[test]
fn handover_notices_translate_both_variants_in_hebrew() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let now_host = crate::handover_ui::translate_notice(crate::model::handover::Notice::NowHost(
        String::from("Ana"),
    ));
    assert_ne!(now_host, "Ana is now the host.");
    assert!(now_host.contains("Ana"));
    let you_are_host =
        crate::handover_ui::translate_notice(crate::model::handover::Notice::YouAreHost);
    assert_ne!(
        you_are_host,
        "You are now the host. Earlier invite links no longer work."
    );
    set_current(Lang::En);
}

#[test]
fn headless_rtl_widgets_wrap_and_preserve_logical_accesskit_names() {
    let _guard = lock_lang_for_test();
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);
    ctx.enable_accesskit();

    set_current(Lang::He);
    let mut wrapped_lines = Vec::new();
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 480.0),
            )),
            ..Default::default()
        },
        |ui| {
            row(ui, egui::Align::Center, |ui| {
                let _ = crate::widgets::pill(
                    ui,
                    None,
                    tr("Start a call"),
                    crate::widgets::Tone::Primary,
                    160.0,
                );
                let mut flag = false;
                let _ = crate::widgets::toggle_row(
                    ui,
                    &mut flag,
                    tr("Local only"),
                    tr("Use the same Wi-Fi or hotspot. No internet helpers."),
                );
                wrapped_lines = wrapped_logical_lines(
                    ui,
                    tr("Check your camera and microphone, then start the call and share an invite link. People you invite wait in the lobby until you admit them."),
                    &egui::FontId::proportional(14.0),
                    180.0,
                );
                let _ = label(ui, tr("Choose how your next call connects."));
            });
        },
    );
    output.textures_delta.clear();
    assert!(
        wrapped_lines.len() >= 2,
        "expected wrapped Hebrew lines: {wrapped_lines:?}"
    );
    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let has_logical = update.nodes.iter().any(|(_, node)| {
        node.label()
            .is_some_and(|lbl| lbl.contains("התחלת שיחה") || lbl.contains("מקומי בלבד"))
    });
    assert!(
        has_logical,
        "expected logical Hebrew names in AccessKit nodes"
    );
    set_current(Lang::En);
}

#[test]
#[allow(clippy::expect_used)]
fn rtl_ui_helpers_report_logical_hebrew_accesskit_names() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);
    ctx.enable_accesskit();
    let mut pick = Some(1u32);
    let mut selected = Some("a".to_owned());
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 480.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui_label(ui, "שלום עולם", |rt| rt.small());
            ui_radio_value(ui, &mut pick, Some(1), "אפשרות ראשונה");
            ui_selectable_value(ui, &mut selected, Some("a".to_owned()), "בחירה ראשונה");
            let btn = ui.button(display_button(ui, "כפתור בדיקה"));
            set_button_name(ui, &btn, false, "כפתור בדיקה");
            crate::mobile::widgets::label(ui, "כותרת ניידת", 16.0, false, egui::Color32::WHITE);
        },
    );
    output.textures_delta.clear();
    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let labels: Vec<&str> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().or_else(|| node.value()))
        .collect();
    for expected in [
        "שלום עולם",
        "אפשרות ראשונה",
        "בחירה ראשונה",
        "כפתור בדיקה",
        "כותרת ניידת",
    ] {
        assert!(
            labels.contains(&expected),
            "missing logical Hebrew AccessKit label {expected:?} in {labels:?}"
        );
    }
    set_current(Lang::En);
}

#[test]
#[allow(clippy::expect_used)]
fn epaint_shapes_pure_and_mixed_hebrew_once_in_visual_order() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);

    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 240.0),
            )),
            ..Default::default()
        },
        |ui| {
            ui_label(ui, "חיבור", |rt| rt);
            ui_label(ui, "שלום Veil 12", |rt| rt);
        },
    );
    output.textures_delta.clear();

    let mut shaped_lines: Vec<String> = Vec::new();
    for shape in &output.shapes {
        if let egui::Shape::Text(t) = &shape.shape {
            for row in &t.galley.rows {
                let mut glyphs: Vec<_> = row.glyphs.iter().filter(|g| g.size().x > 0.0).collect();
                glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
                let visual: String = glyphs.iter().map(|g| g.chr).collect();
                shaped_lines.push(visual);
            }
        }
    }
    assert!(
        shaped_lines.iter().any(|l| l == "רוביח"),
        "expected single Hebrew word shaped once left-to-right as 'רוביח', got {shaped_lines:?}"
    );
    assert!(
        shaped_lines.iter().any(|l| l == "Veil 12 םולש"),
        "expected mixed Hebrew/Latin shaped left-to-right as 'Veil 12 םולש', got {shaped_lines:?}"
    );
    set_current(Lang::En);
}

#[test]
#[allow(clippy::expect_used)]
fn volume_link_and_ui_label_report_logical_hebrew_accesskit_and_paint_single_pass_glyphs() {
    let _guard = lock_lang_for_test();
    set_current(Lang::He);
    let ctx = egui::Context::default();
    let _ = crate::theme::load_fonts(&ctx);
    crate::theme::apply(&ctx);
    ctx.enable_accesskit();

    let mut gain = 1.0_f32;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 240.0),
            )),
            ..Default::default()
        },
        |ui| {
            let _ = crate::screens::call_menus::volume(
                ui,
                "עוצמת שמע",
                &mut gain,
                2.0,
                "גרירה לכיוון העוצמה",
            );
            let _ = crate::screens::home::link(ui, "חיבור", crate::theme::MUTED);
            let _ = ui_label(ui, "בדיקה", |rt| rt);
        },
    );
    output.textures_delta.clear();

    let mut shaped_lines: Vec<String> = Vec::new();
    for shape in &output.shapes {
        if let egui::Shape::Text(t) = &shape.shape {
            for row in &t.galley.rows {
                let mut glyphs: Vec<_> = row.glyphs.iter().filter(|g| g.size().x > 0.0).collect();
                glyphs.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x));
                let visual: String = glyphs.iter().map(|g| g.chr).collect();
                shaped_lines.push(visual);
            }
        }
    }
    assert!(
        shaped_lines.iter().any(|l| l == "רוביח"),
        "expected link text 'חיבור' shaped once left-to-right as 'רוביח', got {shaped_lines:?}"
    );
    assert!(
        shaped_lines.iter().any(|l| l == "הקידב"),
        "expected ui_label 'בדיקה' shaped once left-to-right as 'הקידב', got {shaped_lines:?}"
    );

    let update = output
        .platform_output
        .accesskit_update
        .expect("accesskit tree");
    let labels: Vec<&str> = update
        .nodes
        .iter()
        .filter_map(|(_, node)| node.label().or_else(|| node.value()))
        .collect();
    for expected in ["עוצמת שמע", "חיבור", "בדיקה"] {
        assert!(
            labels.contains(&expected),
            "missing logical Hebrew AccessKit label {expected:?} in {labels:?}"
        );
    }
    set_current(Lang::En);
}

fn placeholders(s: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut rest = s;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            out.insert(after[..close].to_owned());
            rest = &after[close + 1..];
        } else {
            break;
        }
    }
    out
}

fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_rs_files(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
}

fn sentence_count(s: &str) -> usize {
    s.replace(['?', '!'], ".")
        .split('.')
        .filter(|part| !part.trim().is_empty())
        .count()
}

fn collect_const_strs(src: &str, out: &mut HashMap<String, String>) {
    let mut idx = 0;
    while let Some(pos) = src[idx..].find("const ") {
        let after = &src[idx + pos + "const ".len()..];
        let Some(colon) = after.find(':') else {
            idx += pos + "const ".len();
            continue;
        };
        let name = after[..colon].trim();
        let rest = after[colon + 1..].trim_start();
        if let Some(after_ty) = rest.strip_prefix("&str") {
            let rhs = after_ty.trim_start();
            if let Some(after_eq) = rhs.strip_prefix('=') {
                let val = after_eq.trim_start();
                if let Some(after_quote) = val.strip_prefix('"')
                    && let Some(lit) = take_string_literal(after_quote)
                    && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    out.insert(name.to_owned(), lit);
                }
            }
        }
        idx += pos + "const ".len();
    }
}

fn extract_call_first_args(src: &str, kind: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut idx = 0;
    while let Some(pos) = src[idx..].find(kind) {
        let abs = idx + pos;
        if abs > 0 {
            let prev = src[..abs].chars().next_back().unwrap_or(' ');
            if prev.is_ascii_alphanumeric() || prev == '_' {
                idx = abs + kind.len();
                continue;
            }
        }
        let start = abs + kind.len();
        let mut depth = 1usize;
        let mut brace_depth = 0usize;
        let mut in_str = false;
        let mut escaped = false;
        let mut end = src.len();
        for (rel, ch) in src[start..].char_indices() {
            if in_str {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_str = false;
                }
                continue;
            }
            match ch {
                '"' => in_str = true,
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = start + rel;
                        break;
                    }
                }
                ',' if depth == 1 && brace_depth == 0 => {
                    end = start + rel;
                    break;
                }
                _ => {}
            }
        }
        out.push(src[start..end].to_owned());
        idx = start;
    }
    out
}

fn resolve_keys_in_expr(expr: &str, const_strs: &HashMap<String, String>) -> Vec<String> {
    let mut keys = Vec::new();
    let trimmed = expr.trim();
    let mut rest = trimmed;
    while let Some(q) = rest.find('"') {
        let after = &rest[q + 1..];
        if let Some(lit) = take_string_literal(after) {
            keys.push(lit);
            let mut skipped = 0usize;
            let mut esc = false;
            for (rel, ch) in after.char_indices() {
                if esc {
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    skipped = rel + 1;
                    break;
                }
            }
            rest = &after[skipped..];
        } else {
            break;
        }
    }
    if keys.is_empty() {
        let ident = trimmed.rsplit("::").next().unwrap_or(trimmed).trim();
        if let Some(val) = const_strs.get(ident) {
            keys.push(val.clone());
        }
    }
    keys
}

fn take_string_literal(after_opening_quote: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = after_opening_quote.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '\n' | '\r' => {
                    while chars
                        .peek()
                        .is_some_and(|ch| matches!(ch, ' ' | '\t' | '\n' | '\r'))
                    {
                        let _ = chars.next();
                    }
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}
