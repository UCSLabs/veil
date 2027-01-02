//! What is copied, and that the report fits every width.

#![allow(clippy::expect_used)]

use super::*;
use crate::theme;

#[test]
fn review_is_frozen_and_reopening_resets_sensitive_choices() {
    let mut review = Review {
        call: Some(crate::diagnostics::tests::example()),
        ..Default::default()
    };
    review.open();
    let shown = review.preview.clone();
    review.call.as_mut().expect("call").report.reconnecting = true;
    assert_eq!(
        review.preview, shown,
        "engine updates cannot alter the reviewed copy"
    );
    review.capture();
    assert_ne!(review.preview, shown);
    review.include = Include {
        addresses: true,
        device_keys: true,
    };
    review.rebuild();
    assert!(review.preview.contains("192.0.2.7"));
    review.open();
    assert_eq!(review.include, Include::default());
    assert!(!review.preview.contains("192.0.2.7"));
}

#[test]
fn the_text_opens_again_each_time_it_changes() {
    let mut review = Review {
        call: Some(crate::diagnostics::tests::example()),
        ..Default::default()
    };
    review.open();
    assert!(review.preview_open);
    review.preview_open = false;
    // Refresh.
    review.capture();
    assert!(review.preview_open);
    review.preview_open = false;
    // An Include switch.
    review.include.addresses = true;
    review.rebuild();
    assert!(review.preview_open);
    review.preview_open = false;
    review.open();
    assert!(review.preview_open);
}

#[test]
fn copied_text_is_exactly_the_frozen_preview() {
    let mut review = Review {
        call: Some(crate::diagnostics::tests::example()),
        ..Default::default()
    };
    review.open();
    let expected = review.preview.clone();
    review.call = None;
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        review.copy_preview(ui.ctx())
    });
    assert!(output.platform_output.commands.iter().any(
        |command| matches!(command, egui::OutputCommand::CopyText(text) if text == &expected)
    ));
    assert!(review.copied);
    output.textures_delta.clear();
}

#[test]
fn report_content_fits_phone_and_desktop_widths() {
    let ctx = egui::Context::default();
    theme::load_fonts(&ctx).expect("system fonts");
    theme::apply(&ctx);
    for width in [264.0, 320.0, 540.0, 600.0, 760.0] {
        let mut review = Review {
            call: Some(crate::diagnostics::tests::example()),
            ..Default::default()
        };
        review.open();
        review.include = Include {
            addresses: true,
            device_keys: true,
        };
        review.rebuild();
        for _ in 0..3 {
            let mut used = 0.0;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width + 32.0, 2400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                        egui::Rect::from_min_size(egui::pos2(8.0, 8.0), egui::vec2(width, 2300.0)),
                    ));
                    review.content(&mut child);
                    used = child.min_rect().width();
                },
            );
            output.textures_delta.clear();
            assert!(used <= width + 1.0, "report expanded {used} beyond {width}");
        }
    }
}

/// Device keys are random, and some keys used to wrap one glyph past the phone width.
#[test]
fn report_fits_a_phone_for_any_device_key() {
    let ctx = egui::Context::default();
    theme::load_fonts(&ctx).expect("system fonts");
    theme::apply(&ctx);
    let width = 264.0;
    for _ in 0..100 {
        let snapshot = crate::diagnostics::tests::example();
        let key = veil_net::node_addr::key_text(&snapshot.own_device.expect("device"));
        let mut review = Review {
            call: Some(snapshot),
            ..Default::default()
        };
        review.open();
        review.include = Include {
            addresses: true,
            device_keys: true,
        };
        review.rebuild();
        let mut used = 0.0;
        for _ in 0..3 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width + 32.0, 2400.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                        egui::Rect::from_min_size(egui::pos2(8.0, 8.0), egui::vec2(width, 2300.0)),
                    ));
                    review.content(&mut child);
                    used = child.min_rect().width();
                },
            );
            output.textures_delta.clear();
        }
        assert!(
            used <= width + 1.0,
            "key {key} expanded the report to {used}"
        );
    }
}
