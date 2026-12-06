//! The Security panel: is this call encrypted, and who have you checked?
//!
//! Purpose: checking someone should not mean reading 60 digits. Each person copies a short
//! message with their code, sends it through another app and pastes the message they get back.
//! Veil finds the code in it, compares all 60 digits (`veil_security::safety`) and marks the
//! person verified when they match. With two or more others, `group_check.rs` checks everyone
//! through one group chat.
//!
//! Invariants:
//! - One person is open at a time (`CallView::verifying`).
//! - Nobody can be marked verified without a safety number to compare.
//! - Your own code pasted back never counts as a match.
//! - Comparing digits by hand stays available, for someone on an older version of Veil.
//! - "Verified" is only a label for a device you compared. The host still admits.
//! - In a demo call the panel says the codes are made up.
//! - How someone is connected is a tooltip: it says nothing about who they are.

use eframe::egui::{
    self, Align2, Button, CornerRadius, FontId, Margin, Response, RichText, Role, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, pos2, vec2,
};
use veil_security::safety::{CodeCheck, PASTE_LIMIT, check_code, share_code};

use crate::icons::Icon;
use crate::model::{LinkPath, Participant};
use crate::screens::call::CallView;
use crate::screens::group_check::{self, Group};
use crate::theme::{self, ACCENT, MUTED, RAISED, RAISED_HOVER, TEXT};
use crate::widgets::{self, Tone, pill};

/// The phone gets a centred header, taller rows and larger type, in the Apple manner.
const PHONE: bool = cfg!(target_os = "android");
const ROW_H: f32 = if PHONE { 60.0 } else { 48.0 };
const NAME_LEFT: f32 = if PHONE { 56.0 } else { 46.0 };
const AVATAR_R: f32 = if PHONE { 20.0 } else { 16.0 };
const NAME_SIZE: f32 = if PHONE { 16.0 } else { 14.0 };
const STATUS_SIZE: f32 = if PHONE { 14.0 } else { 12.5 };

/// The person open in the panel, and what has been entered for them.
pub struct Verifying {
    id: u32,
    pasted: String,
    by_hand: bool,
}

impl Verifying {
    fn new(id: u32) -> Self {
        Self {
            id,
            pasted: String::new(),
            by_hand: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Verified,
    Unverified,
    /// No safety number yet, so there is nothing to compare.
    Connecting,
}

impl Status {
    fn of(verified: bool, safety: &str) -> Self {
        if verified {
            Self::Verified
        } else if safety.is_empty() {
            Self::Connecting
        } else {
            Self::Unverified
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Verified => crate::i18n::tr("Verified"),
            Self::Unverified => crate::i18n::tr("Not verified"),
            Self::Connecting => crate::i18n::tr("Connecting"),
        }
    }
}

/// What the person did in the open section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Copied,
    Confirmed,
    Forgot,
}

/// The line under "Encrypted".
fn summary(verified: usize, total: usize) -> String {
    match (verified, total) {
        (_, 0) => crate::i18n::tr("Nobody else is here yet").to_owned(),
        (v, t) if v == t => crate::i18n::tr("Everyone verified").to_owned(),
        (_, 1) => crate::i18n::tr("Not verified yet").to_owned(),
        (v, t) => crate::i18n::trf(
            "{v} of {t} people verified",
            &[("v", &v.to_string()), ("t", &t.to_string())],
        ),
    }
}

/// Who is open after `id`'s row is clicked. Opening someone starts with an empty form.
fn toggled(open: Option<Verifying>, id: u32) -> Option<Verifying> {
    match open {
        Some(current) if current.id == id => None,
        _ => Some(Verifying::new(id)),
    }
}

/// What to say about a pasted code, and in which colour. `None` when nothing needs saying.
fn paste_message(check: CodeCheck) -> Option<(&'static str, &'static str, egui::Color32)> {
    match check {
        CodeCheck::Match => None,
        CodeCheck::OwnCode => Some((
            crate::i18n::tr("That is your own code."),
            crate::i18n::tr("Paste the code they sent you."),
            theme::WARN,
        )),
        CodeCheck::Different => Some((
            crate::i18n::tr("Codes do not match."),
            crate::i18n::tr(
                "Check it came from them. If it did, someone may be listening: leave the call.",
            ),
            theme::DANGER_HOVER,
        )),
        CodeCheck::NotACode => Some((
            crate::i18n::tr("That is not a Veil code."),
            crate::i18n::tr(
                "Paste the whole message they sent you. It has a line starting VEIL-A or VEIL-B.",
            ),
            MUTED,
        )),
    }
}

fn connection_hint(path: LinkPath) -> &'static str {
    match path {
        LinkPath::Direct => crate::i18n::tr("Connected directly."),
        LinkPath::Punched => crate::i18n::tr("Connected directly, through both routers."),
        LinkPath::Relayed => {
            crate::i18n::tr("Connected through a relay. It cannot read the call.")
        }
        LinkPath::Forwarder => {
            crate::i18n::tr("Connected through a forwarder. It cannot read the call.")
        }
        LinkPath::Pending => crate::i18n::tr("Still connecting."),
    }
}

fn first_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

pub fn show(view: &mut CallView, ui: &mut Ui) {
    let demo = view.call.demo;
    let others = || view.call.participants.iter().filter(|p| !p.is_you);
    let total = others().count();
    let verified = others().filter(|p| p.verified).count();
    header(ui, view.call.epoch, demo, verified, total);
    ui.add_space(10.0);
    let number = if demo {
        crate::demo::group_number(view.call.epoch)
    } else {
        view.call.group.clone()
    };
    let your_name = view.call.you().map(|p| p.name.clone()).unwrap_or_default();
    let group = Group {
        number: &number,
        epoch: view.call.epoch,
        demo,
        your_name: &your_name,
    };
    let checked = group_check::show(ui, &group, others());

    let mut open = view.verifying.take();
    let mut done = None;
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for person in others() {
                let is_open = open.as_ref().is_some_and(|o| o.id == person.id);
                if row(ui, person, is_open).clicked() {
                    open = toggled(open.take(), person.id);
                } else if let Some(state) = open.as_mut().filter(|o| o.id == person.id)
                    && let Some(step) = details(ui, person, &your_name, demo, state)
                {
                    done = Some((person.id, person.name.clone(), step));
                }
            }
        });
    view.verifying = open;
    for id in &checked {
        view.call.set_verified(*id, true);
    }
    match checked.as_slice() {
        [] => {}
        many => view.notify(&crate::i18n::plural(
            "1 person verified|{n} people verified",
            many.len(),
        )),
    }
    match done {
        Some((_, _, Step::Copied)) => view.notify(crate::i18n::tr("Your code is copied")),
        Some((id, name, Step::Confirmed)) => {
            view.call.set_verified(id, true);
            view.verifying = None;
            view.notify(&crate::i18n::trf("{name} is verified", &[("name", &name)]));
        }
        Some((id, _, Step::Forgot)) => {
            view.call.set_verified(id, false);
            view.verifying = None;
        }
        None => {}
    }
}

fn header(ui: &mut Ui, epoch: u64, demo: bool, verified: usize, total: usize) {
    let tip = crate::i18n::trf(
        "Encrypted on each device. Relays and forwarders cannot open it.\nKey {epoch}: a new key starts whenever someone joins or leaves.\nVerifying is optional. It proves nobody is secretly between you and each person.",
        &[("epoch", &epoch.to_string())],
    );
    if PHONE {
        // A calm centred hero: shield, title, one short summary. Detail in the tooltip.
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
            Icon::Shield.paint(ui.painter(), rect.center(), 36.0, theme::SPEAKING);
            ui.add_space(8.0);
            ui.label(
                RichText::new(crate::i18n::display(crate::i18n::tr("Encrypted")).as_ref())
                    .size(20.0)
                    .strong()
                    .color(TEXT),
            )
            .on_hover_text(crate::i18n::display(&tip).as_ref());
            ui.add_space(4.0);
            let mut line = summary(verified, total);
            if demo {
                line.push_str(crate::i18n::tr(" · demo"));
            }
            ui.label(
                RichText::new(crate::i18n::display(&line).as_ref())
                    .size(14.0)
                    .color(MUTED),
            );
            ui.add_space(8.0);
        });
        return;
    }
    ui.with_layout(crate::i18n::row_layout(egui::Align::Center), |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(26.0, 36.0), Sense::hover());
        Icon::Shield.paint(ui.painter(), rect.center(), 20.0, theme::SPEAKING);
        ui.with_layout(egui::Layout::top_down(crate::i18n::text_align()), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            let tip = crate::i18n::trf(
                "Encrypted on each device. Relays and forwarders cannot open it.\nKey {epoch}: a new key starts whenever someone joins or leaves.",
                &[("epoch", &epoch.to_string())],
            );
            ui.label(
                RichText::new(crate::i18n::display(crate::i18n::tr("Encrypted")).as_ref())
                    .color(theme::SPEAKING),
            )
            .on_hover_text(crate::i18n::display(&tip).as_ref());
            ui.with_layout(crate::i18n::row_layout(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(crate::i18n::display(&summary(verified, total)).as_ref())
                        .small()
                        .color(MUTED),
                );
                if demo {
                    ui.label(
                        RichText::new(crate::i18n::display(crate::i18n::tr("demo")).as_ref())
                            .small()
                            .color(theme::WARN),
                    )
                    .on_hover_text(
                        crate::i18n::display(crate::i18n::tr(
                            "These codes are made up for the demo call.",
                        ))
                        .as_ref(),
                    );
                }
                let (rect, info) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                Icon::Info.paint(ui.painter(), rect.center(), 12.0, MUTED);
                info.on_hover_text(
                    crate::i18n::display(crate::i18n::tr(
                        "Verifying is optional. It proves nobody is secretly between you and this person.",
                    ))
                    .as_ref(),
                );
            });
        });
    });
}

/// One person: avatar, name and status. Click to open or close their section.
fn row(ui: &mut Ui, person: &Participant, open: bool) -> Response {
    let status = Status::of(person.verified, &person.safety);
    let can_open = status != Status::Connecting;
    let sense = if can_open { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), sense);
    let status_lbl = status.label();
    let label = format!("{}: {status_lbl}", person.name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, can_open, &label));
    let hint = connection_hint(person.path);
    let shown_hint = crate::i18n::display(hint);
    if !ui.is_rect_visible(rect) {
        return response.on_hover_text(shown_hint.as_ref());
    }

    let painter = ui.painter();
    let rtl = crate::i18n::is_rtl();
    let corners = CornerRadius::same(6);
    if can_open && response.hovered() {
        painter.rect_filled(rect, corners, RAISED_HOVER);
    } else if open {
        painter.rect_filled(rect, corners, RAISED);
    }
    if response.has_focus() {
        painter.rect_stroke(rect, corners, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    }
    let y = rect.center().y;
    let colour = if status == Status::Verified {
        theme::SPEAKING
    } else {
        MUTED
    };
    let shown_status = crate::i18n::display(status_lbl);
    let elided = if rtl {
        widgets::avatar(painter, pos2(rect.right() - 6.0 - AVATAR_R, y), AVATAR_R, &person.name);
        let mut left = rect.left() + 8.0;
        if can_open {
            widgets::chevron(painter, pos2(left + 5.0, y), open, MUTED);
            left += 18.0;
        }
        let text = painter.text(
            pos2(left, y),
            Align2::LEFT_CENTER,
            shown_status.as_ref(),
            FontId::proportional(STATUS_SIZE),
            colour,
        );
        let mut name_left = text.right() + 8.0;
        if status == Status::Verified {
            let center = pos2(text.right() + 9.0, y);
            Icon::Shield.paint(painter, center, 12.0, colour);
            name_left += 16.0;
        }
        let name_right = rect.right() - NAME_LEFT;
        let mut job = egui::text::LayoutJob::single_section(
            crate::i18n::display(&person.name).into_owned(),
            egui::TextFormat::simple(FontId::proportional(NAME_SIZE), TEXT),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((name_right - name_left).max(1.0));
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let elided = galley.elided;
        painter.galley(
            pos2(name_right - galley.size().x, y - galley.size().y / 2.0),
            galley,
            TEXT,
        );
        elided
    } else {
        widgets::avatar(painter, pos2(rect.left() + 6.0 + AVATAR_R, y), AVATAR_R, &person.name);
        let mut right = rect.right() - 8.0;
        if can_open {
            widgets::chevron(painter, pos2(right - 5.0, y), open, MUTED);
            right -= 18.0;
        }
        let text = painter.text(
            pos2(right, y),
            Align2::RIGHT_CENTER,
            shown_status.as_ref(),
            FontId::proportional(STATUS_SIZE),
            colour,
        );
        let mut name_right = text.left() - 8.0;
        if status == Status::Verified {
            let center = pos2(text.left() - 9.0, y);
            Icon::Shield.paint(painter, center, 12.0, colour);
            name_right -= 16.0;
        }
        let name_left = rect.left() + NAME_LEFT;
        let mut job = egui::text::LayoutJob::single_section(
            person.name.clone(),
            egui::TextFormat::simple(FontId::proportional(NAME_SIZE), TEXT),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width((name_right - name_left).max(1.0));
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let elided = galley.elided;
        painter.galley(pos2(name_left, y - galley.size().y / 2.0), galley, TEXT);
        elided
    };
    if elided {
        let full = format!("{}\n{hint}", person.name);
        response.on_hover_text(crate::i18n::display(&full).as_ref())
    } else {
        response.on_hover_text(shown_hint.as_ref())
    }
}

/// The open person's section.
fn details(
    ui: &mut Ui,
    person: &Participant,
    me: &str,
    demo: bool,
    state: &mut Verifying,
) -> Option<Step> {
    let margin = Margin {
        left: 6,
        right: 6,
        top: 10,
        bottom: 14,
    };
    egui::Frame::new()
        .inner_margin(margin)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if person.verified {
                let forget = wide(ui, None, crate::i18n::tr("Forget"), Tone::Quiet).on_hover_text(
                    crate::i18n::display(crate::i18n::tr("Stop treating this device as verified."))
                        .as_ref(),
                );
                return forget.clicked().then_some(Step::Forgot);
            }
            if state.by_hand {
                by_hand(ui, person, state)
            } else {
                by_paste(ui, person, me, demo, state)
            }
        })
        .inner
}

/// The message "Copy my code" copies: who it is from and for, then the code. The names only
/// help people keep track; Veil checks the code alone.
fn share_message(me: &str, them: &str, code: &str) -> String {
    format!("Veil code from {me} for {them}. Paste it into Veil to check.\n{code}")
}

/// The usual way: swap messages through another app, and Veil compares the codes in them.
fn by_paste(
    ui: &mut Ui,
    person: &Participant,
    me: &str,
    demo: bool,
    state: &mut Verifying,
) -> Option<Step> {
    let mut step = None;
    let name = first_name(&person.name);
    let swap = crate::i18n::trf("Swap codes with {name}", &[("name", name)]);
    ui.label(RichText::new(crate::i18n::display(&swap).as_ref()).strong());
    ui.label(
        RichText::new(
            crate::i18n::display(crate::i18n::tr(
                "Use an app you already trust, not this call's chat.",
            ))
            .as_ref(),
        )
        .small()
        .color(MUTED),
    )
    .on_hover_text(
        crate::i18n::display(crate::i18n::tr(
            "Someone between you could change a code sent through this call.",
        ))
        .as_ref(),
    );
    ui.add_space(2.0);
    let width = ui.available_width();
    if wide(ui, Some(Icon::Copy), crate::i18n::tr("Copy my code"), Tone::Quiet).clicked() {
        let code = share_code(&person.safety, person.side);
        ui.ctx().copy_text(share_message(first_name(me), name, &code));
        step = Some(Step::Copied);
    }
    let hint = crate::i18n::trf("Paste {name}'s message", &[("name", name)]);
    ui.add_sized(
        [width, if PHONE { 48.0 } else { 20.0 }],
        TextEdit::singleline(&mut state.pasted)
            .hint_text(crate::i18n::display(&hint).as_ref())
            .align(Align2::LEFT_CENTER)
            .char_limit(PASTE_LIMIT)
            .desired_width(width),
    );
    if !state.pasted.trim().is_empty() {
        let check = check_code(&person.safety, person.side, &state.pasted);
        if check == CodeCheck::Match {
            step = Some(Step::Confirmed);
        }
        if let Some((text, tip, colour)) = paste_message(check) {
            ui.label(
                RichText::new(crate::i18n::display(text).as_ref())
                    .small()
                    .color(colour),
            )
            .on_hover_text(crate::i18n::display(tip).as_ref());
        }
    }
    ui.with_layout(crate::i18n::row_layout(egui::Align::Center), |ui| {
        if quiet_link(ui, crate::i18n::tr("Compare by hand"), MUTED)
            .on_hover_text(
                crate::i18n::display(crate::i18n::tr(
                    "Read the full number together, in person or by phone.",
                ))
                .as_ref(),
            )
            .clicked()
        {
            state.by_hand = true;
        }
        if demo
            && quiet_link(ui, crate::i18n::tr("Fill demo code"), theme::WARN)
                .on_hover_text(
                    crate::i18n::display(crate::i18n::tr(
                        "Pretends the other person sent you their code.",
                    ))
                    .as_ref(),
                )
                .clicked()
        {
            state.pasted = share_code(&person.safety, person.side.other());
        }
    });
    step
}

/// The fallback: read all 60 digits together.
fn by_hand(ui: &mut Ui, person: &Participant, state: &mut Verifying) -> Option<Step> {
    ui.label(
        RichText::new(
            crate::i18n::display(crate::i18n::tr("Read this together, in person or by phone."))
                .as_ref(),
        )
        .small()
        .color(MUTED),
    );
    let groups: Vec<&str> = person.safety.split(' ').collect();
    for line in groups.chunks(4) {
        ui.label(RichText::new(line.join("  ")).monospace().size(if PHONE { 16.0 } else { 13.0 }));
    }
    ui.add_space(2.0);
    let matched = wide(ui, None, crate::i18n::tr("They match"), Tone::Quiet).on_hover_text(
        crate::i18n::display(crate::i18n::tr("Remembers this device for future calls.")).as_ref(),
    );
    if quiet_link(ui, crate::i18n::tr("Swap codes instead"), MUTED).clicked() {
        state.by_hand = false;
    }
    matched.clicked().then_some(Step::Confirmed)
}

fn quiet_link(ui: &mut Ui, text: &str, colour: egui::Color32) -> Response {
    if PHONE {
        return crate::mobile::widgets::link(ui, None, text);
    }
    let resp = ui.add(
        Button::new(RichText::new(crate::i18n::display(text).as_ref()).small().color(colour))
            .frame(false),
    );
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, text));
    resp
}

/// A full-width button: the phone's 48-point action, or the desktop pill.
fn wide(ui: &mut Ui, icon: Option<Icon>, text: &str, tone: Tone) -> Response {
    let width = ui.available_width();
    if PHONE {
        crate::mobile::widgets::action(ui, icon, text, tone, width)
    } else {
        pill(ui, icon, text, tone, width)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use veil_security::safety::Side;

    #[test]
    fn nobody_can_be_verified_without_a_number() {
        assert_eq!(Status::of(false, ""), Status::Connecting);
        assert_eq!(Status::of(false, "12345"), Status::Unverified);
    }

    #[test]
    fn a_verified_person_stays_verified_while_their_number_loads() {
        assert_eq!(Status::of(true, ""), Status::Verified);
        assert_eq!(Status::of(true, "12345"), Status::Verified);
    }

    #[test]
    fn the_summary_counts_people() {
        assert_eq!(summary(0, 0), "Nobody else is here yet");
        assert_eq!(summary(0, 1), "Not verified yet");
        assert_eq!(summary(1, 4), "1 of 4 people verified");
        assert_eq!(summary(4, 4), "Everyone verified");
    }

    #[test]
    fn one_person_is_open_at_a_time() {
        let open = toggled(None, 1);
        assert_eq!(open.as_ref().map(|o| o.id), Some(1));
        let open = toggled(open, 2);
        assert_eq!(open.as_ref().map(|o| o.id), Some(2));
        assert!(toggled(open, 2).is_none());
    }

    #[test]
    fn switching_person_clears_the_pasted_code() {
        let mut open = Verifying::new(1);
        open.pasted = String::from("VEIL-A 1");
        let next = toggled(Some(open), 2).expect("second person opens");
        assert!(next.pasted.is_empty());
    }

    #[test]
    fn every_failed_paste_says_why() {
        assert!(paste_message(CodeCheck::Match).is_none());
        for check in [CodeCheck::OwnCode, CodeCheck::Different, CodeCheck::NotACode] {
            assert!(paste_message(check).is_some());
        }
    }

    #[test]
    fn the_copied_message_names_both_people_and_still_checks() {
        let number = crate::demo::safety_number(1);
        let theirs = share_message("Sam", "Jo", &share_code(&number, Side::B));
        assert!(theirs.starts_with("Veil code from Sam for Jo."));
        assert_eq!(check_code(&number, Side::A, &theirs), CodeCheck::Match);
    }

    #[test]
    fn relayed_calls_say_the_relay_cannot_read_them() {
        for path in [LinkPath::Relayed, LinkPath::Forwarder] {
            assert!(connection_hint(path).contains("cannot read"));
        }
    }

    #[test]
    fn first_names_fall_back_to_the_whole_name() {
        assert_eq!(first_name("Amara Okafor"), "Amara");
        assert_eq!(first_name("   "), "   ");
    }
}
