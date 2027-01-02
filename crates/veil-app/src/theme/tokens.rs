//! The token values: every colour, corner, gap and type size Veil draws with (UI-01).
//!
//! Purpose: names carry meaning, not appearance, so a screen asks for `LINK` or `DANGER_TEXT`
//! and never writes a hex value (COL-01). Everything here is re-exported by [`crate::theme`].
//!
//! Invariants:
//! - Text is at least 4.5:1 on every fill it is drawn on, and marks at least 3:1. The tests
//!   below hold the list of pairs; add a pair there before using a new one.
//! - The chosen edge and the focus ring go round a shape, so they are measured against what is
//!   around it, not against the shape's own fill.
//! - Fills and text are separate tokens. `ACCENT` and `DANGER` are fills only: as text on a
//!   dark surface they are too dim, so links use `LINK` and red words use `DANGER_TEXT`.
//! - Hover and pressed are darker than the fill, so white text never loses contrast.
//!
//! shortcut: dark values only, add light ones when the light drawings exist (see the gaps in
//! `docs/design/profiles/veil.md`).

// Some values have no user until their screen is redesigned (UI-01).
#![allow(dead_code)]

use eframe::egui::Color32;

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// Surfaces, from the back forwards.

/// The page behind everything.
pub const PAGE: Color32 = rgb(0x17161C);
/// Panels, bars, menus, dialogs and cards.
pub const SURFACE: Color32 = rgb(0x222129);
/// Tiles with no picture, groups on a surface and the track of a segmented choice.
pub const TILE: Color32 = rgb(0x292831);
/// Inputs, idle buttons and toasts.
pub const RAISED: Color32 = rgb(0x2E2D37);
pub const RAISED_HOVER: Color32 = rgb(0x3A3945);
pub const RAISED_PRESSED: Color32 = rgb(0x27262F);
/// Hairlines and the grabber on a sheet.
pub const LINE: Color32 = rgb(0x3D3B47);
/// The dimmed page behind a dialog or a sheet: black at 55%.
pub const SCRIM: Color32 = Color32::from_black_alpha(140);
/// Behind a name drawn over a picture: black at 70%.
pub const OVERLAY_LABEL: Color32 = Color32::from_black_alpha(179);

// Text.

pub const TEXT: Color32 = rgb(0xF3F2F7);
pub const MUTED: Color32 = rgb(0xA7A5B4);
/// Links, ticks, unread dots and the focus ring.
pub const LINK: Color32 = rgb(0xA3A0F8);
/// Text and icons on `ACCENT` and `DANGER`.
pub const ON_FILL: Color32 = rgb(0xF3F2F7);
/// Red words and red icons: errors, destructive rows, a muted microphone.
pub const DANGER_TEXT: Color32 = rgb(0xF58A8C);

// Meaning.

/// The one main action on a screen, and a switch that is on. A fill, never text.
pub const ACCENT: Color32 = rgb(0x5B57E0);
pub const ACCENT_HOVER: Color32 = rgb(0x4A46C4);
pub const ACCENT_PRESSED: Color32 = rgb(0x403CB0);
/// Leave, and confirming something destructive. A fill, never text.
pub const DANGER: Color32 = rgb(0xC02A2E);
pub const DANGER_HOVER: Color32 = rgb(0xA82226);
pub const DANGER_PRESSED: Color32 = rgb(0x921C20);
/// The ring round whoever is speaking, and good connection states.
pub const SPEAKING: Color32 = rgb(0x4CC38A);
/// Warnings: demo mode, relayed connections, someone waiting.
pub const WARN: Color32 = rgb(0xE8B34B);
/// Behind a crossed icon while your microphone or camera is off (VEIL-01).
pub const DANGER_TINT: Color32 = rgb(0x4A2A30);
/// `DANGER_TINT` with 15% `DANGER`.
pub const DANGER_TINT_HOVER: Color32 = rgb(0x5C2A30);
/// `DANGER_TINT` with 25% `DANGER`.
pub const DANGER_TINT_PRESSED: Color32 = rgb(0x682A30);
/// Behind the Demo chip and other warnings that stay.
pub const WARN_TINT: Color32 = rgb(0x3A3222);
/// A switch that is off.
pub const SWITCH_OFF: Color32 = rgb(0x3D3B47);
/// Avatar fills, chosen by [`person_colour`].
pub const PEOPLE: [Color32; 5] = [
    rgb(0xA83E6C),
    rgb(0x276AA0),
    rgb(0x4A7423),
    rgb(0x8A5A12),
    rgb(0x7A4FBF),
];

/// A stable colour for someone, from the bytes of their ID (FNV-1a, 32 bit).
pub fn person_colour(id: &[u8]) -> Color32 {
    let hash = id.iter().fold(0x811C_9DC5u32, |hash, byte| {
        (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193)
    });
    PEOPLE[hash as usize % PEOPLE.len()]
}

// Corners, by the shape they belong to.

/// Small insets: a menu row's hover, the chosen part of a segmented choice.
pub const R_XS: u8 = 6;
/// Buttons, inputs, toasts and segmented tracks.
pub const R_SM: u8 = 10;
/// Cards, panels, dialogs, menus and groups.
pub const R_MD: u8 = 12;
/// The call's action bar.
pub const R_LG: u8 = 14;
/// The top corners of a phone sheet.
pub const R_XL: u8 = 16;

// Gaps. Nothing between these values.

pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 20.0;
pub const S6: f32 = 24.0;
pub const S8: f32 = 32.0;
pub const S12: f32 = 48.0;
pub const S16: f32 = 64.0;

/// What a piece of text is for. The size and weight follow from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    /// The one title on a start screen: 30 semibold.
    Page,
    /// The title of a full page such as Settings: 24 semibold.
    Screen,
    /// A side panel's title: 22 semibold.
    Panel,
    /// A dialog's title: 18 semibold.
    Dialog,
    /// A phone sheet's title: 17 semibold.
    Sheet,
    /// The title in a bar: 16 semibold.
    Bar,
    /// Everything that is read: 15 regular.
    Body,
    /// Button labels: 14 semibold.
    Button,
    /// Supporting lines and values: 14 regular.
    Secondary,
    /// Hints and times: 13 regular. The smallest text for reading.
    Small,
    /// A heading above a group: 12 semibold, drawn in capitals.
    Section,
}

impl Type {
    pub const ALL: [Self; 11] = [
        Self::Page,
        Self::Screen,
        Self::Panel,
        Self::Dialog,
        Self::Sheet,
        Self::Bar,
        Self::Body,
        Self::Button,
        Self::Secondary,
        Self::Small,
        Self::Section,
    ];

    /// The size in points at the normal text scale.
    pub const fn size(self) -> f32 {
        match self {
            Self::Page => 30.0,
            Self::Screen => 24.0,
            Self::Panel => 22.0,
            Self::Dialog => 18.0,
            Self::Sheet => 17.0,
            Self::Bar => 16.0,
            Self::Body => 15.0,
            Self::Button | Self::Secondary => 14.0,
            Self::Small => 13.0,
            Self::Section => 12.0,
        }
    }

    pub const fn semibold(self) -> bool {
        !matches!(self, Self::Body | Self::Secondary | Self::Small)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2.1 relative luminance of an opaque colour.
    fn luminance(colour: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(colour.r()) + 0.7152 * channel(colour.g()) + 0.0722 * channel(colour.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// `over` drawn on `under`. Colours are premultiplied, as egui keeps them.
    fn drawn_on(over: Color32, under: Color32) -> Color32 {
        let keep = 1.0 - f32::from(over.a()) / 255.0;
        let mix = |o: u8, u: u8| (f32::from(o) + f32::from(u) * keep).round() as u8;
        Color32::from_rgb(
            mix(over.r(), under.r()),
            mix(over.g(), under.g()),
            mix(over.b(), under.b()),
        )
    }

    fn check(what: &str, least: f32, inks: &[Color32], fills: &[Color32]) {
        for ink in inks {
            for fill in fills {
                let ratio = contrast(*ink, *fill);
                assert!(
                    ratio >= least,
                    "{what}: {ink:?} on {fill:?} is {ratio:.2}:1, needs {least}:1"
                );
            }
        }
    }

    const PLAIN: [Color32; 6] = [PAGE, SURFACE, TILE, RAISED, RAISED_HOVER, RAISED_PRESSED];

    #[test]
    fn the_contrast_sum_matches_the_known_ends() {
        assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
        assert!((contrast(TEXT, TEXT) - 1.0).abs() < 0.01);
    }

    #[test]
    fn words_reach_four_and_a_half_to_one() {
        check("plain", 4.5, &[TEXT, MUTED, LINK, DANGER_TEXT], &PLAIN);
        check("states", 4.5, &[SPEAKING, WARN], &PLAIN);
        check(
            "accent",
            4.5,
            &[ON_FILL],
            &[ACCENT, ACCENT_HOVER, ACCENT_PRESSED],
        );
        check(
            "danger",
            4.5,
            &[ON_FILL],
            &[DANGER, DANGER_HOVER, DANGER_PRESSED],
        );
        check("people", 4.5, &[ON_FILL], &PEOPLE);
        check(
            "off",
            4.5,
            &[DANGER_TEXT],
            &[DANGER_TINT, DANGER_TINT_HOVER, DANGER_TINT_PRESSED],
        );
        check("demo", 4.5, &[WARN], &[WARN_TINT]);
    }

    #[test]
    fn a_name_over_the_brightest_picture_can_be_read() {
        check(
            "overlay",
            4.5,
            &[TEXT],
            &[drawn_on(OVERLAY_LABEL, Color32::WHITE)],
        );
    }

    #[test]
    fn marks_and_knobs_reach_three_to_one() {
        // Both go round a shape: `PLAIN` is what can be around it.
        check("focus ring, chosen edge", 3.0, &[LINK], &PLAIN);
        check("knob", 3.0, &[TEXT], &[ACCENT, SWITCH_OFF]);
    }

    #[test]
    fn a_persons_colour_is_stable_and_uses_the_published_hash() {
        // FNV-1a test vectors: "" is 0x811C9DC5 and "a" is 0xE40C292C.
        assert_eq!(person_colour(b""), PEOPLE[0x811C_9DC5usize % 5]);
        assert_eq!(person_colour(b"a"), PEOPLE[0xE40C_292Cusize % 5]);
    }

    #[test]
    fn reading_text_is_never_under_thirteen() {
        for role in Type::ALL {
            assert!(role.size() >= 13.0 || role == Type::Section, "{role:?}");
        }
    }
}
