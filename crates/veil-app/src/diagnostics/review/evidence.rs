//! What the report found, as rows: the connection's steps, then the media that arrived.
//!
//! Invariants:
//! - Every step is named. Those that were not needed or not seen share one row each, so the
//!   steps that say something stand out.
//! - A problem is a card at the top with what to do about it, not only a coloured row.

use eframe::egui::Ui;

use crate::diagnostics::{Capture, MAX_PEERS, Snapshot, State, Step};
use crate::parts::chip::Meaning;
use crate::parts::row::inset_group;
use crate::parts::{notice, text};
use crate::screens::connection::status_row::status_row;
use crate::theme::{S1, Type};

pub(super) fn show(ui: &mut Ui, snapshot: &Snapshot) {
    text::label(ui, heading(snapshot), Type::Bar);
    text::muted(ui, scope(snapshot), Type::Small);
    if let Some(problem) = snapshot.problem() {
        // The host may have left the way in closed on purpose, so it is not a failure.
        let meaning = if problem.way_in() {
            Meaning::Warn
        } else {
            Meaning::Bad
        };
        notice::card(ui, meaning, problem.label(), problem.action(), |_| ());
    }
    ui.add_space(S1);
    inset_group(ui, |ui| steps(ui, snapshot));
    text::section(ui, snapshot.media_label());
    inset_group(ui, |ui| media(ui, snapshot));
}

fn heading(snapshot: &Snapshot) -> &'static str {
    let report = &snapshot.report;
    if report.ended {
        "Call ended"
    } else if report.reconnecting {
        "Reconnecting to the host"
    } else if report.started {
        "Call in progress"
    } else {
        "Connection check"
    }
}

fn scope(snapshot: &Snapshot) -> &'static str {
    let scope = snapshot.report.scope;
    if scope.local_only {
        "Local only"
    } else if scope.relay_only {
        "Hide my address · relay only"
    } else {
        "Internet and local calls"
    }
}

fn steps(ui: &mut Ui, snapshot: &Snapshot) {
    let hint = crate::i18n::tr(
        "A helper answering does not prove hosting permission, admission or media delivery.",
    );
    let state = |step: Step| snapshot.report.steps[step as usize];
    for step in Step::ALL {
        let mark = match state(step) {
            State::Unchecked | State::Skipped => continue,
            State::Passed => Some(Meaning::Good),
            State::Failed(problem) if problem.way_in() => Some(Meaning::Warn),
            State::Failed(_) => Some(Meaning::Bad),
            _ => None,
        };
        let answer = crate::i18n::tr(state(step).label());
        status_row(ui, mark, crate::i18n::tr(step.label()), answer, hint);
    }
    for quiet in [State::Skipped, State::Unchecked] {
        let steps = Step::ALL.into_iter().filter(|step| state(*step) == quiet);
        let names: Vec<_> = steps.map(|step| crate::i18n::tr(step.label())).collect();
        if !names.is_empty() {
            let label = crate::i18n::tr(quiet.label());
            status_row(ui, None, label, &names.join(", "), hint);
        }
    }
}

fn media(ui: &mut Ui, snapshot: &Snapshot) {
    let hint = crate::i18n::tr(snapshot.media_action());
    for peer in snapshot.peers.iter().take(MAX_PEERS) {
        let route = crate::i18n::tr(peer.route.label());
        let who = crate::i18n::trf(
            "Participant {id} · {route}",
            &[("id", &peer.id.to_string()), ("route", route)],
        );
        let arrived = peer.audio_recent || peer.video_recent;
        let mark = arrived.then_some(Meaning::Good);
        let what = peer_media(peer.audio_recent, peer.video_recent);
        status_row(ui, mark, &who, what, hint);
    }
    for (label, state) in [
        (crate::i18n::tr("Camera"), snapshot.camera),
        (crate::i18n::tr("Microphone"), snapshot.microphone),
    ] {
        let mark = match state {
            Capture::Active => Some(Meaning::Good),
            Capture::PermissionDenied | Capture::Unavailable => Some(Meaning::Bad),
            Capture::Off | Capture::Starting => None,
        };
        status_row(ui, mark, label, capture_label(state), hint);
    }
}

/// What arrived recently from one participant, in three words or fewer.
fn peer_media(audio: bool, video: bool) -> &'static str {
    match (audio, video) {
        (true, true) => crate::i18n::tr("audio and video"),
        (true, false) => crate::i18n::tr("audio only"),
        (false, true) => crate::i18n::tr("video only"),
        (false, false) => crate::i18n::tr("nothing yet"),
    }
}

fn capture_label(state: Capture) -> &'static str {
    match state {
        Capture::Off => crate::i18n::tr("off"),
        Capture::Starting => crate::i18n::tr("waiting for frames"),
        Capture::Active => crate::i18n::tr("frames observed"),
        Capture::PermissionDenied => crate::i18n::tr("permission not granted"),
        Capture::Unavailable => crate::i18n::tr("unavailable"),
    }
}
