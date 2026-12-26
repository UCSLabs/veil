//! The picture shown while you choose an area to share.
//!
//! Purpose: captures the picked source a few times a second for the area step.
//!
//! Invariant: a failure message goes away when the source can be captured again, but only a
//! message this preview put there.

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
        *lock(&state.error) = Some(CANNOT_CAPTURE.to_string());
        ctx.request_repaint();
        return;
    };
    let mut failing = false;
    while !stop.load(Ordering::Relaxed) {
        if show_preview(state, &mut failing, capture.grab()) {
            ctx.request_repaint();
        }
        wait(PREVIEW_EVERY, stop);
    }
}

/// Shows one capture in the preview, or says that it failed. `true` if the screen changed.
///
/// A failure can pass: on Windows a capture fails while its window is being resized. So the
/// next picture takes the message away again, but only one this preview put there (`failing`).
fn show_preview(
    state: &State,
    failing: &mut bool,
    grabbed: Result<Option<Grabbed>, MediaError>,
) -> bool {
    match grabbed {
        Ok(Some(picture)) => {
            if std::mem::take(failing) {
                *lock(&state.error) = None;
            }
            *lock(&state.preview) = Some(shrink(&picture, PREVIEW_BOX));
            true
        }
        Ok(None) => false,
        Err(_) => {
            *lock(&state.error) = Some(CANNOT_CAPTURE.to_string());
            !std::mem::replace(failing, true)
        }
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

    #[test]
    fn a_preview_that_recovers_takes_its_message_away() {
        let (state, mut failing) = (State::default(), false);
        let failed = || Err(MediaError::Capture("the window changed size"));
        assert!(show_preview(&state, &mut failing, failed()));
        assert_eq!(lock(&state.error).as_deref(), Some(CANNOT_CAPTURE));
        assert!(!show_preview(&state, &mut failing, Ok(None)));
        assert!(lock(&state.error).is_some(), "no picture yet");
        assert!(show_preview(&state, &mut failing, picture()));
        assert_eq!(*lock(&state.error), None);
        assert!(lock(&state.preview).is_some());
    }

    #[test]
    fn a_preview_leaves_a_message_it_did_not_put_there() {
        let (state, mut failing) = (State::default(), false);
        *lock(&state.error) = Some(CHOOSER_FAILED.to_string());
        assert!(show_preview(&state, &mut failing, picture()));
        assert_eq!(lock(&state.error).as_deref(), Some(CHOOSER_FAILED));
    }
}
