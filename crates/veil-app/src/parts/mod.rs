//! The shared parts of the redesigned screens (UI-01): buttons, switches, rows, menus,
//! notices, chips, panels and pages. `docs/design/ui-parts.md` lists each one with when to
//! use it, and which screen files each redesign issue owns.
//!
//! Purpose: a screen says what it has ("a main action called Join"), and the part decides its
//! size, colour, focus ring, touch target and name for a screen reader, on both desktop and
//! phone. Screens never pick a colour, a corner or a text size.
//!
//! Invariants:
//! - Every part takes its words from the caller, so they can be translated.
//! - Nothing here knows about left and right: rows are painted through [`layout::Lane`], which
//!   mirrors with the `ui`'s own direction. All text goes through `text.rs`.
//! - A state shown by a colour or a dot is also in the part's spoken name.
//! - Sizes are the least height; a part grows when the person makes text larger.
//!
//! shortcut: some parts have no caller until their screen is redesigned, so unused code is
//! allowed here; remove the allow when UI-01 closes.
#![allow(dead_code)]

pub mod button;
pub mod chip;
pub mod field;
pub mod hint;
pub mod icon_button;
pub mod layout;
pub mod menu;
pub mod notice;
pub mod overlay;
pub mod page;
pub mod person;
pub mod row;
pub mod slider;
pub mod switch;
pub mod text;

#[cfg(all(test, windows))]
pub mod testing;
#[cfg(all(test, windows))]
mod tests;
