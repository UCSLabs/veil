// SPDX-FileCopyrightText: 2026 The Veil contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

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
    let capture = match ScreenCapture::open(source) {
        Ok(capture) => capture,
        // Opening can be slow too, so a stopped preview stays silent here as well.
        Err(why) => {
            if show_preview(state, stop, Err(why)) {
                ctx.request_repaint();
            }
            return;
        }
    };
    while !stop.load(Ordering::Relaxed) {
        let grabbed = capture.grab();
        if show_preview(state, stop, grabbed) {
            ctx.request_repaint();
        }
        wait(PREVIEW_EVERY, stop);
    }
}

/// Shows one capture in the preview, or says that it failed. `true` if the screen changed.
///
/// A failure can pass: on Windows a capture fails while its window is being resized. So the
/// next picture takes the message away again.
///
/// Does nothing once `stop` is set: a slow open or capture can end after the next preview has
/// started, and the picture and the message are then that preview's.
fn show_preview(
    state: &State,
    stop: &AtomicBool,
    grabbed: Result<Option<Grabbed>, MediaError>,
) -> bool {
    if stop.load(Ordering::Relaxed) {
        return false;
    }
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

    static GOING: AtomicBool = AtomicBool::new(false);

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
        assert!(show_preview(&state, &GOING, failed()));
        assert!(!show_preview(&state, &GOING, failed()), "already said");
        assert_eq!(state.shown_error().as_deref(), Some(CANNOT_CAPTURE));
        assert!(!show_preview(&state, &GOING, Ok(None)));
        assert!(state.shown_error().is_some(), "no picture yet");
        assert!(show_preview(&state, &GOING, picture()));
        assert_eq!(state.shown_error(), None);
        assert!(lock(&state.preview).is_some());
    }

    #[test]
    fn a_message_from_elsewhere_outlasts_a_preview_that_fails_and_recovers() {
        let state = State::default();
        show_preview(&state, &GOING, failed());
        *lock(&state.error) = Some(CHOOSER_FAILED.to_string());
        show_preview(&state, &GOING, failed());
        assert_eq!(state.shown_error().as_deref(), Some(CHOOSER_FAILED));
        show_preview(&state, &GOING, picture());
        assert_eq!(state.shown_error().as_deref(), Some(CHOOSER_FAILED));
    }

    #[test]
    fn a_stopped_preview_leaves_the_next_ones_message_and_picture() {
        let (state, stopped) = (State::default(), AtomicBool::new(true));
        *lock(&state.preview_error) = Some(CANNOT_CAPTURE.to_string());
        assert!(!show_preview(&state, &stopped, picture()));
        assert_eq!(state.shown_error().as_deref(), Some(CANNOT_CAPTURE));
        assert!(lock(&state.preview).is_none());
        *lock(&state.preview_error) = None;
        assert!(!show_preview(&state, &stopped, failed()));
        assert_eq!(state.shown_error(), None);
    }

    #[test]
    fn a_source_that_does_not_open_says_so_only_while_its_preview_goes_on() {
        let ctx = egui::Context::default();
        // Nothing was picked in the desktop's chooser, so this cannot open on any system.
        let gone = ScreenSource::Picked(u32::MAX);
        let state = State::default();
        preview_loop(&state, &ctx, &AtomicBool::new(true), gone);
        assert_eq!(state.shown_error(), None, "the next preview's message slot");
        preview_loop(&state, &ctx, &GOING, gone);
        assert_eq!(state.shown_error().as_deref(), Some(CANNOT_CAPTURE));
    }
}
