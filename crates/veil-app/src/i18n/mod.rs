//! Internationalisation, Hebrew (`he`) catalog lookup, and right-to-left (RTL) layout helpers.
//!
//! Logical reading order is preserved everywhere (`tr`, `trf`, `plural`, AccessKit labels, text
//! edits, and clipboard text). Rendered UI text uses [`visual_layout_job`], [`visual_galley`],
//! [`truncated_galley`], [`paint_visual_text`], [`rich_widget`], [`display_body`], and
//! [`display_button`] so `epaint` / `harfrust` shapes each Hebrew run once.

pub mod bidi;
mod catalog;
mod locale;
mod ui;

#[cfg(test)]
use std::sync::OnceLock;

#[cfg(test)]
pub(crate) use catalog::{HE_FILES, he_entries, parse_entries, tr_in, unescape};
pub use catalog::{plural, tr, trf};
pub use locale::{Lang, current, init_from_preference, is_rtl};
#[cfg(test)]
pub use locale::{is_rtl_code, normalize_lang_tag, set_current};
#[cfg(test)]
pub use ui::display;
pub use ui::{
    disabled_hover_text, display_body, display_button, end_layout, end_row, hover_text, label,
    paint_visual_text, rich_label, rich_widget, row, row_layout, set_button_name, set_label_name,
    set_link_name, set_text_edit_hint, text_align, truncated_galley, ui_colored_spans, ui_label,
    ui_nowrap_label, ui_plain_label, ui_radio_value, ui_selectable_value, visual_galley,
    visual_layout_job, wrapped_logical_lines, wrapped_row,
};

#[cfg(test)]
pub(crate) fn lock_lang_for_test() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: OnceLock<std::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
#[must_use = "bind the guard to a variable; dropping it restores English"]
pub(crate) struct LangGuard;

#[cfg(test)]
impl LangGuard {
    pub(crate) fn set(lang: Lang) -> Self {
        set_current(lang);
        Self
    }
}

#[cfg(test)]
impl Drop for LangGuard {
    fn drop(&mut self) {
        set_current(Lang::En);
    }
}

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_tests;
