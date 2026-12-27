//! The Hebrew catalog while several people redraw the screens: its files may not disagree, and
//! the words a screen gives to a shared part (`crate::parts`) need a row too, because the part
//! translates them and the screen never calls `tr`.

#![allow(clippy::expect_used)]

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::tests::{
    collect_const_strs, collect_rs_files, module_path_for_file, resolve_keys_in_expr,
    strip_comments_and_char_literals,
};
use super::{HE_FILES, he_entries, parse_entries, unescape};

#[test]
fn no_file_repeats_a_row_and_two_files_never_disagree() {
    let mut all: HashMap<(&str, &str), (&str, &str)> = HashMap::new();
    for (file, tsv) in HE_FILES {
        let mut here = HashSet::new();
        for (context, english, hebrew) in parse_entries(tsv).0 {
            assert!(
                here.insert((context, english)),
                "duplicate entry in {file}: ({context:?}, {english:?})"
            );
            let (first, before) = *all.entry((context, english)).or_insert((file, hebrew));
            assert_eq!(before, hebrew, "{first} and {file} disagree on {english:?}");
        }
    }
}

/// The calls that give words to a part, and which of their arguments are words. The rest are
/// IDs, sizes and names someone chose.
const WORDS: [(&str, &[usize]); 37] = [
    ("Button::primary(", &[0]),
    ("Button::secondary(", &[0]),
    ("Button::danger(", &[0]),
    ("IconButton::new(", &[1]),
    ("IconButton::device(", &[1]),
    ("Row::new(", &[0]),
    ("Field::new(", &[1]),
    (".hint(", &[0]),
    (".detail(", &[0]),
    (".value(", &[0]),
    (".error(", &[0]),
    (".submit(", &[0]),
    (".dot(", &[0]),
    ("label(", &[1]),
    ("muted(", &[1]),
    ("coloured(", &[1]),
    ("heading(", &[1]),
    ("centred(", &[1]),
    ("centred_heading(", &[1]),
    ("section(", &[1]),
    ("link(", &[1]),
    ("centred_link(", &[1]),
    ("danger_link(", &[1]),
    ("switch(", &[2]),
    ("segmented(", &[1, 2]),
    ("level(", &[1]),
    ("menu(", &[2]),
    ("back(", &[1, 2]),
    ("toast(", &[2, 3]),
    ("card(", &[2, 3]),
    ("error(", &[1]),
    ("status(", &[1, 3]),
    ("warning(", &[1, 2]),
    ("page(", &[2, 3]),
    ("back_link(", &[1]),
    ("side_panel(", &[2, 3]),
    ("overlay(", &[2, 3]),
];

/// The arguments of every call written `call`, such as `"Row::new("`.
fn call_args(source: &str, call: &str) -> Vec<Vec<String>> {
    let mut found = Vec::new();
    for (at, _) in source.match_indices(call) {
        let before = source[..at].chars().next_back().unwrap_or(' ');
        let method = call.starts_with('.');
        if !method && (before.is_alphanumeric() || before == '_' || before == '.') {
            continue;
        }
        let mut args = vec![String::new()];
        let (mut depth, mut quoted, mut escaped) = (1, false, false);
        for c in source[at + call.len()..].chars() {
            if quoted {
                quoted = escaped || c != '"';
                escaped = c == '\\' && !escaped;
            } else {
                match c {
                    '"' => quoted = true,
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 1 => {
                        args.push(String::new());
                        continue;
                    }
                    _ => {}
                }
                if depth == 0 {
                    break;
                }
            }
            if let Some(arg) = args.last_mut() {
                arg.push(c);
            }
        }
        found.push(args);
    }
    found
}

/// The English a source file gives to the parts, in literals and named constants.
fn words_for_parts(
    source: &str,
    module: &str,
    consts: &HashMap<String, Vec<(String, String)>>,
) -> Vec<String> {
    let mut words = Vec::new();
    if !source.contains("parts::") {
        return words;
    }
    for (call, which) in WORDS {
        for args in call_args(source, call) {
            let given = which.iter().filter_map(|index| args.get(*index));
            // `tests.rs` checks what is inside these.
            for arg in given.filter(|arg| !["tr(", "trf(", "plural("].iter().any(|f| arg.contains(f)))
            {
                let keys = resolve_keys_in_expr(arg.trim().trim_start_matches('&'), module, consts);
                let spoken = |key: &String| key.chars().any(char::is_alphabetic);
                words.extend(keys.into_iter().filter(spoken));
            }
        }
    }
    words
}

#[test]
fn words_given_to_the_parts_are_in_the_hebrew_catalog() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let known: HashSet<String> = he_entries()
        .0
        .into_iter()
        .filter(|(context, ..)| context.is_empty())
        .map(|(_, english, _)| unescape(english).into_owned())
        .collect();
    let mut consts = HashMap::new();
    let mut sources = Vec::new();
    for file in collect_rs_files(&root) {
        let raw = std::fs::read_to_string(&file).expect("read rust source");
        let source = strip_comments_and_char_literals(&raw);
        let module = module_path_for_file(&root, &file);
        collect_const_strs(&source, &module, &mut consts);
        sources.push((file, module, source));
    }
    let mut missing = Vec::new();
    let mut seen = 0;
    for (file, module, source) in &sources {
        let inside = file.strip_prefix(&root).unwrap_or(file);
        let test = file.file_name().is_some_and(|name| name == "tests.rs");
        if test || inside.starts_with("parts") || inside.starts_with("i18n") {
            continue;
        }
        for word in words_for_parts(source, module, &consts) {
            seen += 1;
            if !known.contains(&word) {
                missing.push(format!("{}: {word}", inside.display()));
            }
        }
    }
    assert!(seen > 0, "the parts are in use");
    assert!(
        missing.is_empty(),
        "Add a row to this flow's file under i18n/he/:\n{}",
        missing.join("\n")
    );
}

#[test]
fn literals_choices_and_constants_are_found_but_ids_and_translated_text_are_not() {
    let source = r#"
        use crate::parts::button::Button;
        const WHY: &str = "Not yet";
        Button::primary(if on { "Stop, now" } else { "Start" }).hint(WHY).show(ui);
        page::page(ui, "an-id", "Title", "Home", page::PAGE_WIDTH, |ui| {});
        Row::new(&crate::i18n::trf("{n} left", &[("n", &n)])).nav(ui);
        Row::named("Ana").value("").nav(ui);
        ui.label("old style");
    "#;
    let mut consts = HashMap::new();
    collect_const_strs(source, "m", &mut consts);
    let mut words = words_for_parts(source, "m", &consts);
    words.sort();
    assert_eq!(words, ["Home", "Not yet", "Start", "Stop, now", "Title"]);
    assert!(words_for_parts("Button::primary(\"x\")", "m", &consts).is_empty());
}
