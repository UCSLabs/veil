//! For a host: whether this computer's firewall lets guests in, and what to do about it.
//!
//! Purpose: one note for the pre-join screen and the call's People panel. Windows gets an
//! Allow button (through Windows' own prompt); Linux and macOS get the fix in a tooltip and,
//! when there is one, a command to copy and run (`crate::firewall`). Where there is room it is
//! one row, otherwise a card.
//!
//! Invariants:
//! - Shows nothing until a check has answered something worth saying.
//! - Veil never changes a Linux or macOS firewall itself.

use eframe::egui::{
    self, Frame, Id, Margin, Rect, Role, Sense, Stroke, Ui, UiBuilder, WidgetInfo, accesskit, vec2,
};

use crate::firewall::{Firewall, Ports, Profile, State};
use crate::icons::Icon;
use crate::parts::button::{Button, Size};
use crate::parts::chip::Meaning;
use crate::parts::layout::{Lane, column, form, rtl};
use crate::parts::notice;
use crate::parts::text::{self, Place};
use crate::theme::{self, MUTED, R_MD, S1, S2, S4, TEXT, TILE, Type};

/// How long "Copied" shows on the Copy command button, in seconds.
const COPIED_FOR: f64 = 2.0;
const ICON: f32 = 18.0;
const CHECKING: &str = "Checking your firewall…";
/// The space round the button at the end of the row.
const PAD: f32 = 6.0;

const PUBLIC_HINT: &str = "Windows treats this network as Public, like a café or hotel. If it is your \
     home or office, set it to Private in Windows Settings > Network instead. \
     Allowing Public lets anyone on any Public network try to reach Veil while \
     you host. Windows asks you to confirm.";
const PRIVATE_HINT: &str = "Adds one Windows firewall rule so guests can reach this call: Veil only, \
     network calls only, this kind of network only. Windows asks you to confirm.";

/// What was pressed on the note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Allow(Profile),
    CheckAgain(Ports),
}

/// For a host: whether guests can reach you, and the button that lets them.
pub fn show(firewall: &Firewall, ui: &mut Ui) {
    let state = firewall.state();
    if says(&state) {
        ui.add_space(S2);
        let pressed = note(ui, &state, firewall.profile(), false);
        act(firewall, pressed, ui.ctx());
    }
}

/// Whether there is anything to say.
pub fn says(state: &State) -> bool {
    !matches!(state, State::Unknown | State::Allowed)
}

/// The height of a note that only informs, such as while the firewall is being checked.
pub fn line_height(ui: &Ui) -> f32 {
    let line = crate::i18n::tr(CHECKING);
    text::line(ui, line, Type::Small, f32::INFINITY).size().y
}

/// Does what was pressed.
pub fn act(firewall: &Firewall, pressed: Option<Pressed>, ctx: &egui::Context) {
    match pressed {
        Some(Pressed::Allow(profile)) => firewall.allow(profile, ctx),
        Some(Pressed::CheckAgain(ports)) => firewall.check(ports, ctx),
        None => {}
    }
}

/// Draws the note for `state`, from what it shows alone. `profile` is the last kind of network
/// known to need a rule. `centred` puts a line that only informs in the middle.
pub fn note(
    ui: &mut Ui,
    state: &State,
    profile: Option<Profile>,
    centred: bool,
) -> Option<Pressed> {
    // The button needs the kind of network a rule is for. A failed check never guesses it: a
    // Private rule clicked on a Public network would change nothing and keep failing.
    let (words, tip, profile) = match state {
        State::Unknown | State::Allowed => return None,
        State::Checking | State::Asking => {
            let line = if *state == State::Checking {
                CHECKING
            } else {
                "Confirm in the Windows prompt"
            };
            if centred {
                text::centred(ui, line, Type::Small, MUTED);
            } else {
                text::muted(ui, line, Type::Small);
            }
            return None;
        }
        // Linux and macOS: Veil changes nothing (that needs root). A command, when there is
        // one, is offered to copy and run yourself.
        State::Closed(blocker, ports) => {
            let guide = crate::firewall::guide(blocker, *ports);
            let tip = guide.detail.text();
            return closed(ui, guide.note, &tip, guide.command, *ports);
        }
        State::Blocked(Profile::Public) => (
            "This network is set to Public",
            String::new(),
            Some(Profile::Public),
        ),
        State::Blocked(profile) => (
            "Your firewall may block guests",
            String::new(),
            Some(*profile),
        ),
        State::Failed(why) => (
            "Could not allow Veil",
            failed_tooltip(why, profile),
            profile,
        ),
    };
    let button = profile.map(|profile| {
        let (label, hint) = if profile == Profile::Public {
            ("Allow on Public networks", PUBLIC_HINT)
        } else {
            ("Allow guests", PRIVATE_HINT)
        };
        (label, hint, profile)
    });
    let label = button.map_or("", |(label, ..)| label);
    if !fits(ui, words, label) {
        // The reason is on the card, not only in a tooltip.
        return notice::card(ui, Meaning::Warn, words, &tip, |ui| {
            let (label, hint, profile) = button?;
            let button = Button::secondary(label).hint(hint).wide();
            button.show(ui).clicked().then_some(Pressed::Allow(profile))
        });
    }
    let mut pressed = None;
    let end = button_width(ui, label);
    row(ui, words, &tip, end, |ui| {
        if let Some((label, hint, profile)) = button {
            let button = Button::secondary(label).hint(hint).size(Size::Compact);
            if button.show(ui).clicked() {
                pressed = Some(Pressed::Allow(profile));
            }
        }
    });
    pressed
}

/// How wide the button `label` is in the row. Nothing for no button.
fn button_width(ui: &Ui, label: &str) -> f32 {
    if label.is_empty() {
        return 0.0;
    }
    let words = text::wrapped(ui, crate::i18n::tr(label), Type::Button, f32::INFINITY);
    words.size().x + 2.0 * S4
}

/// Whether the words and the button fit on one line.
fn fits(ui: &Ui, words: &str, button: &str) -> bool {
    let words = text::wrapped(ui, crate::i18n::tr(words), Type::Secondary, f32::INFINITY);
    let taken = S4 + ICON + S2 + words.size().x + S4 + button_width(ui, button) + PAD;
    taken.ceil() <= ui.available_width()
}

/// One row: a shield, what is wrong, and one quiet fix that `add` draws in the `button` points
/// at the end. The edge says it needs you, and so do the words.
fn row(ui: &mut Ui, words: &str, tip: &str, button: f32, add: impl FnOnce(&mut Ui)) {
    let words = crate::i18n::tr(words);
    let height = form(ui.ctx()).pick(36.0, 44.0) + 2.0 * PAD;
    let laid = text::wrapped(ui, words, Type::Secondary, f32::INFINITY);
    let size = vec2(ui.available_width(), height.max(laid.size().y + 2.0 * S2));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().rect(
        rect,
        R_MD,
        TILE,
        Stroke::new(1.0, theme::WARN),
        egui::StrokeKind::Inside,
    );
    let mut lane = Lane::new(rect, 0.0);
    lane.end(PAD);
    let end = lane.end(button);
    lane.start(S4);
    let at = lane.start(ICON).center();
    Icon::Shield.paint(ui.painter(), at, ICON, theme::WARN);
    lane.start(S2);
    let said = ui.interact(lane.rest(), ui.scope_id().with(words), Sense::hover());
    said.widget_info(|| WidgetInfo::labeled(Role::Label, true, words));
    // Read out when it appears, without taking the focus.
    ui.ctx()
        .accesskit_node_builder(said.id, |node| node.set_live(accesskit::Live::Polite));
    text::paint(ui, lane.rest(), laid, Place::Start, TEXT);
    if !tip.is_empty() {
        crate::i18n::hover_text(said, tip);
    }
    let place = Rect::from_center_size(end.center(), vec2(end.width(), height - 2.0 * PAD));
    let mut end = ui.new_child(UiBuilder::new().max_rect(place).layout(column(rtl())));
    add(&mut end);
}

/// Linux and macOS: what is in the way, the command that fixes it, and a new check.
fn closed(
    ui: &mut Ui,
    title: &str,
    tip: &str,
    command: Option<String>,
    ports: Ports,
) -> Option<Pressed> {
    notice::card(ui, Meaning::Warn, title, "", |ui| {
        ui.spacing_mut().item_spacing.y = S2;
        if let Some(command) = command {
            // Shown, not only in a tooltip, so keyboard and touch users can read it first.
            Frame::new()
                .fill(theme::PAGE)
                .corner_radius(theme::R_SM)
                .inner_margin(Margin::symmetric(S2 as i8, S1 as i8))
                .show(ui, |ui| {
                    let size = text::font(ui, Type::Small).size;
                    let shown = egui::RichText::new(&command).monospace().size(size);
                    ui.add(egui::Label::new(shown.color(MUTED)).wrap());
                });
            let id = Id::unique("firewall_command_copied");
            let now = ui.input(|i| i.time);
            let at = ui.ctx().data(|d| d.get_temp::<f64>(id));
            let copied = at.is_some_and(|at| now - at < COPIED_FOR);
            let text = if copied { "Copied" } else { "Copy command" };
            let copy = Button::secondary(text).icon(Icon::Copy).wide().show(ui);
            if crate::i18n::hover_text(copy, tip).clicked() {
                ui.ctx().copy_text(command);
                ui.ctx().data_mut(|d| d.insert_temp(id, now));
            }
            if copied {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(COPIED_FOR));
            }
        } else {
            text::muted(ui, tip, Type::Small);
        }
        // After changing the firewall, see the answer here rather than going back.
        let again = Button::secondary("Check again").icon(Icon::Refresh).wide();
        let again = crate::i18n::hover_text(again.show(ui), tip);
        again.clicked().then_some(Pressed::CheckAgain(ports))
    })
}

/// Windows failure reasons come from `crate::firewall` as English text, some with the OS
/// error appended; translate the known shapes and keep that OS detail verbatim.
fn translate_failure(why: &str) -> String {
    for (prefix, template) in [
        ("cannot find Veil: ", "cannot find Veil: {detail}"),
        (
            "cannot start PowerShell: ",
            "cannot start PowerShell: {detail}",
        ),
        (
            "cannot talk to PowerShell: ",
            "cannot talk to PowerShell: {detail}",
        ),
        ("PowerShell failed: ", "PowerShell failed: {detail}"),
    ] {
        if let Some(detail) = why.strip_prefix(prefix) {
            return crate::i18n::trf(template, &[("detail", detail)]);
        }
    }
    if let Some(code) = why
        .strip_prefix("netsh failed (")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return crate::i18n::trf("netsh failed ({code})", &[("code", code)]);
    }
    crate::i18n::tr(why).to_owned()
}

fn failed_tooltip(why: &str, profile: Option<Profile>) -> String {
    let why = translate_failure(why);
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

    #[test]
    fn failed_tooltip_translates_reason_with_and_without_profile() {
        let _lock = lock_lang_for_test();
        let _he = LangGuard::set(Lang::He);
        let reason = "could not read the firewall rules";
        let he_reason = crate::i18n::tr(reason);
        assert_ne!(he_reason, reason);

        let with_profile = failed_tooltip(reason, Some(Profile::Private));
        assert_eq!(with_profile, he_reason);

        let without_profile = failed_tooltip(reason, None);
        assert!(
            without_profile.contains(he_reason),
            "got: {without_profile}"
        );
        assert!(
            !without_profile.contains(reason),
            "untranslated English remained: {without_profile}"
        );
    }

    #[test]
    fn failed_tooltip_translates_windows_reasons_built_with_an_os_error() {
        let _lock = lock_lang_for_test();
        let os_error = "The system cannot find the file specified. (os error 2)";
        // (reason as `crate::firewall` builds it, its English part, its verbatim detail)
        let mut reasons: Vec<(String, &str, &str)> = [
            "cannot find Veil",
            "cannot start PowerShell",
            "cannot talk to PowerShell",
            "PowerShell failed",
        ]
        .into_iter()
        .map(|english| (format!("{english}: {os_error}"), english, os_error))
        .collect();
        reasons.push((
            format!("netsh failed ({:?})", Some(5)),
            "netsh failed",
            "Some(5)",
        ));
        for (reason, english, detail) in &reasons {
            let reason = reason.as_str();
            let _en = LangGuard::set(Lang::En);
            assert_eq!(failed_tooltip(reason, Some(Profile::Private)), reason);

            let _he = LangGuard::set(Lang::He);
            for profile in [Some(Profile::Private), None] {
                let he = failed_tooltip(reason, profile);
                assert!(
                    he.chars().any(|c| ('\u{0590}'..='\u{05FF}').contains(&c)),
                    "expected Hebrew in {he:?}"
                );
                assert!(!he.contains(*english), "untranslated English in {he:?}");
                assert!(he.contains(*detail), "OS detail missing in {he:?}");
            }
        }
    }

    #[cfg(windows)]
    #[allow(clippy::expect_used)]
    mod drawn {
        use super::super::*;
        use crate::firewall::Blocker;
        use crate::parts::layout::Form;
        use crate::parts::testing::{Bench, Node, named};

        fn at(width: f32, state: &State, profile: Option<Profile>) -> (Bench, Vec<Node>) {
            let mut bench = Bench::new(Form::Desktop, false);
            bench.size.x = width + 32.0;
            let found = bench.nodes(|ui| {
                note(ui, state, profile, false);
            });
            (bench, found)
        }

        #[test]
        fn quiet_until_there_is_something_to_say() {
            for state in [State::Unknown, State::Allowed] {
                assert!(!says(&state));
                let (_, found) = at(480.0, &state, None);
                assert!(found.iter().all(|node| node.name.is_empty()), "{found:?}");
            }
            assert!(says(&State::Checking) && !needs_you(&State::Checking));
        }

        #[test]
        fn a_blocked_host_is_warned_in_a_row_or_a_card() {
            let state = State::Blocked(Profile::Private);
            for (width, one_row) in [(480.0, true), (260.0, false)] {
                let (mut bench, found) = at(width, &state, Some(Profile::Private));
                let words = named(&found, "Your firewall may block guests");
                let fix = named(&found, "Allow guests");
                assert!(words.live, "read out when it appears");
                let same = (words.rect.center().y - fix.rect.center().y).abs() < 1.0;
                assert_eq!(same, one_row, "{width}");
                bench.click(fix.rect.center());
                let mut pressed = None;
                bench.frame(|ui| pressed = note(ui, &state, None, false));
                assert_eq!(pressed, Some(Pressed::Allow(Profile::Private)));
            }
        }

        #[test]
        fn a_failure_never_guesses_the_kind_of_network() {
            let state = State::Failed(String::from("could not read the firewall rules"));
            let (_, found) = at(480.0, &state, None);
            named(&found, "Could not allow Veil");
            assert!(!found.iter().any(|node| node.role == Role::Button));
            let (_, found) = at(480.0, &state, Some(Profile::Public));
            named(&found, "Allow on Public networks");
        }

        #[test]
        fn a_linux_host_gets_the_command_and_a_new_check() {
            let ports = Ports::for_host(7710, true, false);
            let blocker = Blocker::Ufw { sure: true };
            let command = crate::firewall::guide(&blocker, ports)
                .command
                .expect("a command");
            let state = State::Closed(blocker, ports);
            let (mut bench, found) = at(480.0, &state, None);
            named(&found, &command);
            named(&found, "Copy command");
            bench.click(named(&found, "Check again").rect.center());
            let mut pressed = None;
            bench.frame(|ui| pressed = note(ui, &state, None, false));
            assert_eq!(pressed, Some(Pressed::CheckAgain(ports)));
        }
    }
}
