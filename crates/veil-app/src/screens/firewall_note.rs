//! For a host: whether this computer's firewall lets guests in, and what to do about it.
//!
//! Purpose: one note for the pre-join screen and the call's People panel. Windows gets an
//! Allow button (through Windows' own prompt); Linux and macOS get the fix in a tooltip and,
//! when there is one, a command to copy and run (`crate::firewall`).
//!
//! Invariants:
//! - Shows nothing until a check has answered something worth saying.
//! - Veil never changes a Linux or macOS firewall itself.

use eframe::egui::{self, RichText};

use crate::firewall::{Failure, Firewall, Profile, State};
use crate::icons::Icon;
use crate::theme::{self, MUTED};
use crate::widgets::{Tone, pill};

/// How long "Copied" shows on the Copy command button, in seconds.
const COPIED_FOR: f64 = 2.0;

/// For a host: whether guests can reach you, and the button that lets them.
pub fn show(firewall: &Firewall, ui: &mut egui::Ui) {
    let width = ui.available_width().min(280.0);
    let state = firewall.state();
    // Linux and macOS: a note with the fix in its tooltip. Veil changes nothing (that needs
    // root): a command, when there is one, is offered to copy and run yourself.
    if let State::Closed(blocker, ports) = &state {
        let guide = crate::firewall::guide(blocker, *ports);
        let tooltip = guide.detail.text();
        ui.add_space(8.0);
        let note = crate::i18n::ui_label(ui, crate::i18n::tr(guide.note), |rt| {
            rt.small().color(theme::WARN)
        });
        crate::i18n::hover_text(note, &tooltip);
        if let Some(command) = guide.command {
            // Shown, not only in a tooltip, so keyboard and touch users can read it first.
            let shown = RichText::new(&command).small().monospace().color(MUTED);
            ui.add(egui::Label::new(shown).wrap());
            let copied_id = egui::Id::unique("firewall_command_copied");
            let now = ui.input(|i| i.time);
            let copied = ui
                .ctx()
                .data(|d| d.get_temp::<f64>(copied_id))
                .is_some_and(|at| now - at < COPIED_FOR);
            let text = if copied {
                crate::i18n::tr("Copied")
            } else {
                crate::i18n::tr("Copy command")
            };
            let btn = pill(ui, Some(Icon::Copy), text, Tone::Quiet, width);
            if crate::i18n::hover_text(btn, &tooltip).clicked() {
                ui.ctx().copy_text(command);
                ui.ctx().data_mut(|d| d.insert_temp(copied_id, now));
            }
            if copied {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(COPIED_FOR));
            }
        }
        // After changing the firewall, see the answer here rather than going back.
        if pill(
            ui,
            Some(Icon::Refresh),
            crate::i18n::tr("Check again"),
            Tone::Quiet,
            width,
        )
        .clicked()
        {
            firewall.check(*ports, ui.ctx());
        }
        return;
    }
    // The button needs the kind of network a rule is for. A failed check never guesses it: a
    // Private rule clicked on a Public network would change nothing and keep failing.
    let (note, profile) = match &state {
        State::Unknown | State::Allowed | State::Closed(..) => return,
        State::Checking => (crate::i18n::tr("Checking your firewall…"), None),
        State::Asking => (crate::i18n::tr("Confirm in the Windows prompt"), None),
        State::Blocked(Profile::Public) => (
            crate::i18n::tr("This network is set to Public"),
            Some(Profile::Public),
        ),
        State::Blocked(profile) => (
            crate::i18n::tr("Your firewall may block guests"),
            Some(*profile),
        ),
        State::Failed(_) => (crate::i18n::tr("Could not allow Veil"), firewall.profile()),
    };
    let warn = matches!(state, State::Blocked(_) | State::Failed(_));
    ui.add_space(8.0);
    let colour = if warn { theme::WARN } else { MUTED };
    let label = crate::i18n::ui_label(ui, note, |rt| rt.small().color(colour));
    if let State::Failed(why) = &state {
        let help = failed_tooltip(why, profile);
        crate::i18n::hover_text(label, &help);
    }
    if let Some(profile) = profile {
        let (text, tip) = if profile == Profile::Public {
            (
                crate::i18n::tr("Allow on Public networks"),
                crate::i18n::tr(
                    "Windows treats this network as Public, like a café or hotel. If it is your \
                 home or office, set it to Private in Windows Settings > Network instead. \
                 Allowing Public lets anyone on any Public network try to reach Veil while \
                 you host. Windows asks you to confirm.",
                ),
            )
        } else {
            (
                crate::i18n::tr("Allow guests"),
                crate::i18n::tr(
                    "Adds one Windows firewall rule so guests can reach this call: Veil only, \
                 network calls only, this kind of network only. Windows asks you to confirm.",
                ),
            )
        };
        let btn = pill(ui, Some(Icon::Shield), text, Tone::Quiet, width);
        if crate::i18n::hover_text(btn, tip).clicked() {
            firewall.allow(profile, ui.ctx());
        }
    }
}

fn failed_tooltip(why: &Failure, profile: Option<Profile>) -> String {
    let why = why.text();
    if profile.is_some() {
        why
    } else {
        crate::i18n::trf(
            "{why}. Veil could not tell which kind of network this is. In Windows \
             Defender Firewall, allow inbound UDP for Veil on the network type shown in \
             Windows Settings > Network.",
            &[("why", &why)],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firewall::{Blocker, Ports, guide};
    use crate::i18n::{Lang, LangGuard, lock_lang_for_test};

    #[test]
    fn guide_text_is_english_by_default_and_translates_in_hebrew() {
        let _lock = lock_lang_for_test();
        let cases = [
            (
                Blocker::Ufw { sure: true },
                Ports::for_host(7710, true, false),
            ),
            (
                Blocker::Ufw { sure: false },
                Ports::for_host(7710, false, false),
            ),
            (
                Blocker::Ufw { sure: false },
                Ports::for_host(0, false, false),
            ),
            (
                Blocker::Firewalld {
                    zone: "public".into(),
                },
                Ports::for_host(7710, false, false),
            ),
            (
                Blocker::Firewalld {
                    zone: "public".into(),
                },
                Ports::for_host(0, false, false),
            ),
            (Blocker::MacBlockAll, Ports::for_host(7710, false, false)),
            (Blocker::MacBlocked, Ports::for_host(7710, false, false)),
        ];

        for (blocker, ports) in &cases {
            let g = guide(blocker, *ports);
            let _en = LangGuard::set(Lang::En);
            let en = g.detail.text();
            assert!(
                !en.chars().any(|c| ('\u{0590}'..='\u{05FF}').contains(&c)),
                "English guide has Hebrew glyphs: {en:?}"
            );

            let _he = LangGuard::set(Lang::He);
            let he = g.detail.text();
            assert_ne!(he, en, "expected Hebrew translation for {blocker:?}");
            assert!(
                he.chars().any(|c| ('\u{0590}'..='\u{05FF}').contains(&c)),
                "expected Hebrew glyphs in {he:?}"
            );
            if matches!(blocker, Blocker::Firewalld { .. }) {
                assert!(he.contains("public"), "zone missing in {he:?}");
            }
            if ports.call == 7710 && !matches!(blocker, Blocker::MacBlockAll | Blocker::MacBlocked)
            {
                assert!(he.contains("7710"), "port missing in {he:?}");
            }
        }
    }

    fn has_hebrew(text: &str) -> bool {
        text.chars().any(|c| ('\u{0590}'..='\u{05FF}').contains(&c))
    }

    #[test]
    fn failed_tooltip_translates_every_reason_and_the_unknown_network_sentence() {
        let _lock = lock_lang_for_test();
        let os_error = "The system cannot find the file specified. (os error 2)";
        // (failure, its English text, the part kept as the system gave it)
        let cases = [
            (
                Failure::FindVeil(os_error.into()),
                format!("cannot find Veil: {os_error}"),
                os_error,
            ),
            (
                Failure::StartPowerShell(os_error.into()),
                format!("cannot start PowerShell: {os_error}"),
                os_error,
            ),
            (
                Failure::TalkToPowerShell(os_error.into()),
                format!("cannot talk to PowerShell: {os_error}"),
                os_error,
            ),
            (
                Failure::PowerShell(os_error.into()),
                format!("PowerShell failed: {os_error}"),
                os_error,
            ),
            (
                Failure::ReadRules,
                "could not read the firewall rules".into(),
                "",
            ),
            (
                Failure::UnusablePath,
                "Veil's path cannot be used in a rule".into(),
                "",
            ),
            (
                Failure::Declined,
                "Windows did not allow the change".into(),
                "",
            ),
            (
                Failure::Netsh(Some(5)),
                "netsh failed (Some(5))".into(),
                "Some(5)",
            ),
        ];
        for (failure, english, detail) in &cases {
            let _en = LangGuard::set(Lang::En);
            assert_eq!(&failed_tooltip(failure, Some(Profile::Private)), english);

            let _he = LangGuard::set(Lang::He);
            let reason = failed_tooltip(failure, Some(Profile::Private));
            assert!(has_hebrew(&reason), "expected Hebrew in {reason:?}");
            assert!(reason.contains(detail), "OS detail missing in {reason:?}");

            // Without a known network the reason is followed by what to do. Check that part on
            // its own: the reason's Hebrew must not hide an untranslated sentence.
            let whole = failed_tooltip(failure, None);
            let sentence = whole.strip_prefix(&reason);
            assert!(
                sentence.is_some_and(|s| has_hebrew(s) && !s.contains("could not tell")),
                "expected {reason:?} then a Hebrew sentence, got {whole:?}"
            );
        }
    }
}
