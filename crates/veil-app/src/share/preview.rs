//! The picture shown while you choose an area to share.
//!
//! Purpose: captures the picked source a few times a second for the area step.
//!
//! Invariant: the preview writes only `State::preview_error`, so when the source can be captured
//! again it takes away its own message and never one from the share, the picker or the chooser.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use eframe::egui;
use veil_media::MediaError;
use veil_media::screen::{Grabbed, ScreenCapture, ScreenSource};

use super::thumbnails::shrink;
use super::{CANNOT_CAPTURE, State, wait};
use crate::media::lock;

const PREVIEW_EVERY: Duration = Duration::from_millis(200);
/// The largest size of the area preview, in pixels.
const PREVIEW_BOX: (u32, u32) = (1_280, 720);

pub(super) fn preview_loop(
    state: &State,
    ctx: &egui::Context,
    stop: &AtomicBool,
    source: ScreenSource,
) {
    let Ok(capture) = ScreenCapture::open(source) else {
        *lock(&state.preview_error) = Some(CANNOT_CAPTURE.to_string());
        ctx.request_repaint();
        return;
    };
    while !stop.load(Ordering::Relaxed) {
        if show_preview(state, capture.grab()) {
            ctx.request_repaint();
        }
        wait(PREVIEW_EVERY, stop);
    }
}

/// Shows one capture in the preview, or says that it failed. `true` if the screen changed.
///
/// A failure can pass: on Windows a capture fails while its window is being resized. So the
/// next picture takes the message away again.
fn show_preview(state: &State, grabbed: Result<Option<Grabbed>, MediaError>) -> bool {
    match grabbed {
        Ok(Some(picture)) => {
            *lock(&state.preview_error) = None;
            *lock(&state.preview) = Some(shrink(&picture, PREVIEW_BOX));
            true
        }
        Ok(None) => false,
        Err(_) => lock(&state.preview_error)
            .replace(CANNOT_CAPTURE.to_string())
            .is_none(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::CHOOSER_FAILED;
    use super::*;

    fn picture() -> Result<Option<Grabbed>, MediaError> {
        Ok(Some(Grabbed {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        }))
    }

    fn failed() -> Result<Option<Grabbed>, MediaError> {
        Err(MediaError::Capture("the window changed size"))
    }

    #[test]
    fn a_preview_that_recovers_takes_its_message_away() {
        let state = State::default();
        assert!(show_preview(&state, failed()));
        assert!(!show_preview(&state, failed()), "already said");
        assert_eq!(state.shown_error().as_deref(), Some(CANNOT_CAPTURE));
        assert!(!show_preview(&state, Ok(None)));
        assert!(state.shown_error().is_some(), "no picture yet");
        assert!(show_preview(&state, picture()));
        assert_eq!(state.shown_error(), None);
        assert!(lock(&state.preview).is_some());
    }

    #[test]
    fn a_message_from_elsewhere_outlasts_a_preview_that_fails_and_recovers() {
        let state = State::default();
        show_preview(&state, failed());
        *lock(&state.error) = Some(CHOOSER_FAILED.to_string());
        show_preview(&state, failed());
        assert_eq!(state.shown_error().as_deref(), Some(CHOOSER_FAILED));
        show_preview(&state, picture());
        assert_eq!(state.shown_error().as_deref(), Some(CHOOSER_FAILED));
    }
}
