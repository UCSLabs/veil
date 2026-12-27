//! Veil's look: a dark palette, spacing, and the fonts, loaded from the operating system.
//!
//! Purpose: one place for every colour and size, so screens never pick their own. The values
//! are in `theme/tokens.rs`; this file loads the fonts and sets egui's own style from them.
//!
//! Invariants:
//! - Text fonts are never bundled. egui's bundled fonts carry licences outside Veil's allow
//!   list (`tools/licences.py`), so the app reads the system's UI font at start-up. Without a
//!   UI font the app cannot draw text, so that is a start-up error.
//! - Icons come from the system's Segoe icon font on Windows. Elsewhere Veil uses its bundled
//!   Phosphor subset ([`crate::icons::PHOSPHOR_TTF`], MIT), so there is always an icon font.
//! - The emoji font is optional too. In the UI it comes after the UI and symbol fonts, so it
//!   only draws what they lack. Chat uses [`chat_family`], where it comes before the symbol
//!   font: Segoe UI Symbol has one-colour copies of most emoji, which would otherwise win.

use std::sync::Arc;

use crate::system_fonts;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke,
    TextStyle, Visuals,
};

mod tokens;

pub use tokens::*;

/// The logo's colour: plain white, as in `tools/make-icons.py`.
pub const LOGO: Color32 = Color32::WHITE;

/// The corner of buttons and inputs, for the older widgets. New code names the token.
pub const RADIUS: u8 = R_SM;
pub const GAP: f32 = S2;
/// Shared proportions for the Home and Connection forms.
pub const FORM_WIDTH: f32 = 512.0;
pub const HELP_WIDTH: f32 = 320.0;
pub const PAGE_COLUMN_GAP: f32 = 32.0;
pub const FORM_CONTROL_WIDTH: f32 = 240.0;

/// The icon font family name.
pub const ICON_FAMILY: &str = "icons";

/// Where each operating system usually keeps a UI font, best first. Linux distributions vary,
/// so [`crate::system_fonts`] searches their font folders when these are missing.
const UI_FONTS: &[&str] = &[
    "/system/fonts/Roboto-Regular.ttf",
    "/system/fonts/RobotoStatic-Regular.ttf",
    "/system/fonts/Roboto[wdth,wght].ttf",
    r"C:\Windows\Fonts\segoeui.ttf",
    "/System/Library/Fonts/SFNS.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];
/// Semibold, for headings and names, if present.
const BOLD_FONTS: &[&str] = &[
    "/system/fonts/Roboto-Bold.ttf",
    "/system/fonts/RobotoStatic-Bold.ttf",
    r"C:\Windows\Fonts\seguisb.ttf",
];
/// Symbols the UI font lacks (the raised hand).
const SYMBOL_FONTS: &[&str] = &[r"C:\Windows\Fonts\seguisym.ttf"];
/// Hebrew UI fallback fonts across Android, Windows, macOS, and Linux, always loaded as the
/// last fallback so Latin typography keeps its exact default shaping while Hebrew text (including
/// the language selector itself) always renders.
const HEBREW_FONTS: &[&str] = &[
    "/system/fonts/NotoSansHebrew-Regular.ttf",
    "/system/fonts/NotoSansHebrew-Bold.ttf",
    r"C:\Windows\Fonts\arial.ttf",
    r"C:\Windows\Fonts\tahoma.ttf",
    r"C:\Windows\Fonts\david.ttf",
    "/System/Library/Fonts/SFHebrew.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansHebrew-Regular.ttf",
    "/usr/share/fonts/google-noto/NotoSansHebrew-Regular.ttf",
    "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];
/// Colour emoji for chat, drawn by epaint's `color_fonts`: Segoe UI Emoji (COLR) on Windows,
/// Apple Color Emoji (sbix, a collection read at face 0) on macOS. Linux distributions vary,
/// so [`system_fonts::EMOJI_FONT_FILES`] are searched there (Noto Color Emoji is CBDT).
const EMOJI_FONTS: &[&str] = &[
    "/system/fonts/NotoColorEmoji.ttf",
    r"C:\Windows\Fonts\seguiemj.ttf",
    "/System/Library/Fonts/Apple Color Emoji.ttc",
];
/// System icon fonts: Windows 11, then Windows 10. Without one, the bundled Phosphor is used.
const ICON_FONTS: &[&str] = &[
    r"C:\Windows\Fonts\SegoeIcons.ttf",
    r"C:\Windows\Fonts\segmdl2.ttf",
];

/// What [`load_fonts`] found.
pub struct FontsFound {
    /// The system's Segoe icon font loaded, rather than the bundled Phosphor.
    pub segoe_icons: bool,
}

/// Loads the system fonts into egui. Fails only when there is no UI font at all.
pub fn load_fonts(ctx: &egui::Context) -> Result<FontsFound, String> {
    let (fonts, found) = build_fonts()?;
    ctx.set_fonts(fonts);
    Ok(found)
}

/// Builds the `egui` font definitions, including the Hebrew fallback after the primary UI font.
pub fn build_fonts() -> Result<(FontDefinitions, FontsFound), String> {
    let mut fonts = FontDefinitions::empty();
    let ui = first_readable(UI_FONTS)
        .or_else(|| system_fonts::find_font(system_fonts::UI_FONT_FILES))
        .ok_or("no system UI font found")?;
    fonts
        .font_data
        .insert("ui".into(), Arc::new(FontData::from_owned(ui)));
    let mut proportional = vec![String::from("ui")];
    if let Some(symbols) = first_readable(SYMBOL_FONTS) {
        fonts
            .font_data
            .insert("symbols".into(), Arc::new(FontData::from_owned(symbols)));
        proportional.push("symbols".into());
    }
    let emoji = first_readable(EMOJI_FONTS)
        .or_else(|| system_fonts::find_font(system_fonts::EMOJI_FONT_FILES));
    let hebrew = first_valid_hebrew(HEBREW_FONTS).or_else(system_fonts::find_hebrew_font);
    if let Some(hebrew) = hebrew {
        fonts
            .font_data
            .insert("hebrew".into(), Arc::new(FontData::from_owned(hebrew)));
    }
    // Chat: the UI font for letters, colour emoji ahead of symbols, and Hebrew as last fallback.
    let mut chat = vec![String::from("ui")];
    if let Some(emoji) = emoji {
        fonts
            .font_data
            .insert("emoji".into(), Arc::new(FontData::from_owned(emoji)));
        proportional.push("emoji".into());
        chat.push("emoji".into());
    }
    chat.extend(
        proportional
            .iter()
            .skip(1)
            .filter(|f| *f != "emoji")
            .cloned(),
    );
    if fonts.font_data.contains_key("hebrew") {
        proportional.push("hebrew".into());
        chat.push("hebrew".into());
    }
    // Emoji runs in chat (see `emoji_text`): the emoji font first, so a UI font's one-colour
    // copies (DejaVu Sans, Roboto) never win. Without an emoji font it is the chat family.
    let mut emoji_first = chat.clone();
    if let Some(at) = emoji_first.iter().position(|f| f == "emoji") {
        let emoji = emoji_first.remove(at);
        emoji_first.insert(0, emoji);
    }
    fonts.families.insert(emoji_family(), emoji_first);
    fonts.families.insert(chat_family(), chat);
    let bold = first_readable(BOLD_FONTS);
    let mut bold_family = proportional.clone();
    if let Some(bold) = bold {
        fonts
            .font_data
            .insert("bold".into(), Arc::new(FontData::from_owned(bold)));
        bold_family.insert(0, "bold".into());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, proportional.clone());
    fonts
        .families
        .insert(FontFamily::Monospace, proportional.clone());
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_family);
    let segoe = first_readable(ICON_FONTS);
    let found = FontsFound {
        segoe_icons: segoe.is_some(),
    };
    let icons = match segoe {
        Some(segoe) => FontData::from_owned(segoe),
        None => FontData::from_static(crate::icons::PHOSPHOR_TTF),
    };
    fonts.font_data.insert(ICON_FAMILY.into(), Arc::new(icons));
    // Icons, then the UI and symbol fonts for anything the icon font lacks (the hand on
    // Windows).
    let mut family = vec![String::from(ICON_FAMILY)];
    family.extend(proportional.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name(ICON_FAMILY.into()), family);
    Ok((fonts, found))
}

fn first_readable(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| std::fs::read(path).ok())
}

fn first_valid_hebrew(paths: &[&str]) -> Option<Vec<u8>> {
    paths.iter().find_map(|path| {
        std::fs::read(path)
            .ok()
            .filter(|bytes| system_fonts::has_all_hebrew_letters(bytes))
    })
}

/// The font family for chat text and emoji: colour emoji win over one-colour symbols.
pub fn chat_family() -> FontFamily {
    FontFamily::Name("chat".into())
}

/// The font family for emoji runs in chat: the emoji font first. Only for text that
/// [`crate::emoji_text`] has marked as emoji, since emoji fonts also hold digits.
pub fn emoji_family() -> FontFamily {
    FontFamily::Name("emoji".into())
}

/// The chat font at the body text size of `ui`.
pub fn chat_font(ui: &egui::Ui) -> FontId {
    FontId::new(TextStyle::Body.resolve(ui.style()).size, chat_family())
}

/// A semibold font of `size`, or regular where no semibold was found.
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Dark visuals and Veil's spacing.
pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = SURFACE;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = RAISED;
    visuals.faint_bg_color = RAISED;
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = LINK;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    let radius = CornerRadius::same(RADIUS);
    for (widget, fill) in [
        (&mut visuals.widgets.noninteractive, SURFACE),
        (&mut visuals.widgets.inactive, RAISED),
        (&mut visuals.widgets.hovered, RAISED_HOVER),
        (&mut visuals.widgets.active, RAISED_PRESSED),
        (&mut visuals.widgets.open, RAISED_HOVER),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.corner_radius = radius;
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0, TEXT);
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(visuals);
    ctx.global_style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(GAP, GAP);
        style.spacing.button_padding = egui::vec2(14.0, 8.0);
        style.spacing.window_margin = Margin::same(16);
        style.spacing.interact_size.y = 34.0;
        for (text, size) in [
            (TextStyle::Heading, Type::Panel.size()),
            (TextStyle::Body, Type::Body.size()),
            (TextStyle::Button, Type::Button.size()),
            (TextStyle::Small, Type::Small.size()),
            (TextStyle::Monospace, 14.0),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text) {
                font.size = size;
            }
        }
        if let Some(heading) = style.text_styles.get_mut(&TextStyle::Heading) {
            heading.family = FontFamily::Name("bold".into());
        }
    });
}

/// A stable colour for someone's avatar, from their name. Prefer [`person_colour`] with the
/// person's ID where there is one, so two people of one name differ.
pub fn avatar_colour(name: &str) -> Color32 {
    person_colour(name.as_bytes())
}

/// Up to two initials: first letters of the first and last words. A key after the name, which
/// tells two people of one name apart, is not a word of it.
pub fn initials(name: &str) -> String {
    let plain = crate::engine::names::without_key_tail(name);
    let plain = if plain.is_empty() { name } else { plain };
    let mut words = plain.split_whitespace();
    let first = words.next().and_then(|w| w.chars().next());
    let last = words.last().and_then(|w| w.chars().next());
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_take_first_and_last_words() {
        assert_eq!(initials("Amara Okafor"), "AO");
        assert_eq!(initials("lucía de la Fuente"), "LF");
        assert_eq!(initials("Sam"), "S");
        assert_eq!(initials("  "), "");
        assert_eq!(initials("Priya (ab12cd34)"), "P");
        assert_eq!(initials("Amara Okafor (ab12cd34)"), "AO");
        assert_eq!(initials("deadbeef"), "D", "a name that is only a key");
    }

    #[test]
    fn avatar_colours_are_stable() {
        assert_eq!(avatar_colour("Kenji"), avatar_colour("Kenji"));
    }

    #[test]
    fn hebrew_fixed_linux_filenames_are_covered_by_xdg_search() {
        for path in HEBREW_FONTS {
            if path.starts_with("/usr/share/fonts/")
                && let Some(file) = path.rsplit('/').next()
            {
                assert!(
                    system_fonts::HEBREW_FONT_FILES.contains(&file),
                    "Linux fixed Hebrew font {file} missing from system_fonts::HEBREW_FONT_FILES"
                );
            }
        }
    }

    #[test]
    fn build_fonts_attaches_hebrew_fallback_when_available() {
        let Ok((fonts, _)) = build_fonts() else {
            return;
        };
        if fonts.font_data.contains_key("hebrew") {
            for family in [
                FontFamily::Proportional,
                FontFamily::Monospace,
                FontFamily::Name("bold".into()),
                chat_family(),
                emoji_family(),
            ] {
                assert_eq!(
                    fonts.families[&family].last().map(String::as_str),
                    Some("hebrew"),
                    "expected hebrew as last fallback in {family:?}"
                );
            }
        }
    }
}
