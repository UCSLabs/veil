//! What each setting is called and how it is explained, and the server and port inputs.

use super::*;
use crate::connection::MAX_FIELD;
use crate::theme::{self, FORM_CONTROL_WIDTH, MUTED};
use crate::widgets::HelpState;
use eframe::egui::{self, TextEdit};

/// The contextual help shown beside the form on a wide window.
#[derive(Clone, Copy, Debug, Default)]
pub(super) enum Help {
    #[default]
    Overview,
    Field(Field),
    LocalOnly,
    Nearby,
    Router,
    Hide,
    Save,
    Back,
    Cancel,
    Setup,
}

impl Help {
    pub(super) fn text(self) -> (&'static str, &'static str) {
        let (title, detail) = match self {
            Self::Setup => (
                "Saved connections",
                "Keep a named setup for each network or VPS. Load one to edit it; Save changes makes it active for your next call. New setup copies the current fields. Default keeps blank servers: to save servers from it, give them a new name. Discard edits before loading another setup.",
            ),
            Self::Overview => (
                "Your next call",
                "All settings are optional. Leave fields blank to use Veil's defaults. Save changes to use them from your next call.",
            ),
            Self::Save => (
                "Save connection settings",
                "Save validates the fields and checks that the connection choices can work together. Saved changes apply to your next call.",
            ),
            Self::Back => (
                "Back to Home",
                "Return Home. Your connection settings are unchanged.",
            ),
            Self::Cancel => (
                "Cancel changes",
                "Discard this draft and return Home. Your saved settings stay unchanged.",
            ),
            Self::Field(field) => {
                let (label, _, _) = text(field);
                (
                    label,
                    match field {
                        Field::Rendezvous => {
                            "Helps guests find you and relays encrypted traffic when direct links fail. Use KEY@HOST:PORT from veil-node. Leave blank to run this on your computer for calls you host."
                        }
                        Field::Forwarder => {
                            "Carries larger calls without increasing your upload for every participant. Use KEY@HOST:PORT from veil-node. Leave blank to use your own, which participants must be able to reach."
                        }
                        Field::Advertise => {
                            "Public IP:PORT addresses guests can dial directly. Separate multiple addresses with commas. They appear first in your invitation."
                        }
                        Field::Port => {
                            "A fixed UDP port for hosting. Use 1 to 65535, or leave blank to choose a free port. Your own rendezvous and forwarder use the next two ports, so allow all three in a firewall or router."
                        }
                    },
                )
            }
            Self::LocalOnly => (
                "Local only",
                "Keeps calls on connected local networks. Internet helpers, update checks and router port opening are disabled. Use a full invitation. Restart Veil for a clean local-only session; a request already in flight may finish.",
            ),
            Self::Nearby => ("Discoverable nearby", NEARBY_HELP),
            Self::Router => (
                "Open a port on my router",
                "Temporarily opens the ports guests need while you host. Ports close when the call ends. Your router must support this. Local only ignores router port opening.",
            ),
            Self::Hide => (
                "Hide my address",
                "When joining, use the relay so other participants cannot see your IP. The relay still sees it. Requires a reachable relay, is slower, and does not hide a host's address. Incompatible with Local only.",
            ),
        };
        (crate::i18n::tr(title), crate::i18n::tr(detail))
    }
}

/// One labelled field, including validation and environment override feedback.
pub(super) fn field_input(
    ui: &mut egui::Ui,
    form: &mut Form,
    field: Field,
    overridden: &[Field],
    state: &mut HelpState<Help>,
    show_tooltips: bool,
) {
    let (label, hint, help) = text(field);
    let label = crate::i18n::ui_label(ui, crate::i18n::tr(label), |rt| rt.color(MUTED));
    let hint_text = crate::i18n::tr(hint);
    let edit = ui
        .add(
            TextEdit::singleline(form.draft.field_mut(field))
                .align(egui::Align2::CENTER_CENTER)
                .hint_text(crate::i18n::display_body(ui, hint_text))
                .char_limit(MAX_FIELD)
                .desired_width(ui.available_width().min(FORM_CONTROL_WIDTH)),
        )
        .labelled_by(label.id);
    crate::i18n::set_text_edit_hint(ui, &edit, hint_text);
    state.track(&label, Help::Field(field));
    state.track(&edit, Help::Field(field));
    if edit.changed() {
        form.saved = false;
        form.problems.retain(|(f, _)| *f != field);
    }
    if show_tooltips {
        let translated_help = crate::i18n::tr(help);
        crate::i18n::hover_text(label, translated_help);
        crate::i18n::hover_text(edit, translated_help);
    }
    if overridden.contains(&field) {
        let env_msg = crate::i18n::trf("Replaced by {env} for now", &[("env", field.env())]);
        crate::i18n::hover_text(
            crate::i18n::ui_label(ui, &env_msg, |rt| rt.small().color(theme::WARN)),
            crate::i18n::tr(
                "An environment variable is set, so calls use its value instead of \
                     this one. Remove the variable to use this setting.",
            ),
        );
    }
    for (_, problem) in form.problems.iter().filter(|(f, _)| *f == field) {
        crate::i18n::ui_label(ui, crate::i18n::tr(problem), |rt| {
            rt.small().color(theme::DANGER_TEXT)
        });
    }
}

pub(super) const LOCAL_HELP: &str = "Call only devices on connected local networks. Ignores internet servers and router port opening, and disables update checks. Use a full invitation. A request already in flight may finish; restart Veil for a clean local-only session.";
pub(super) const NEARBY_HELP: &str = "Needs Local only. Devices on this network can find your call and ask for its invitation using the six-digit code on the host's screen. The host still decides who may join.";

pub(super) const HIDE_HELP: &str = "When you join a call, reach everyone through the call's relay \
     only, so the others never learn your IP address. The relay still sees it, as it sees \
     everyone's. Slightly slower, and the call fails if the relay cannot be reached. Has no \
     effect when you host: your invite carries your addresses. Off by default.";

/// Label, hint and tooltip for each field.
pub(super) fn text(field: Field) -> (&'static str, &'static str, &'static str) {
    match field {
        Field::Rendezvous => (
            "Rendezvous and relay",
            "KEY@HOST:PORT",
            "A veil-node that helps guests find you, and relays when a direct link fails. It \
             sees IP addresses and timing, never your call. HOST is an IP or a DNS name; the \
             key stops any other server answering. Blank: Veil runs one on your computer for \
             each call you host.",
        ),
        Field::Forwarder => (
            "Forwarder",
            "KEY@HOST:PORT",
            "A veil-node that carries calls of 5 or more people, so your upload does not grow \
             with each person. It sees sealed frames only. HOST is an IP or a DNS name. Blank: \
             your own, which only people on your network can reach.",
        ),
        Field::Advertise => (
            "Public addresses",
            "IP:PORT, IP:PORT",
            "Addresses guests can dial you on directly, such as your router's public IP with \
             a port forwarded to this computer. Veil puts them first in every invite.",
        ),
        Field::Port => (
            "Call port",
            "Any",
            "A fixed UDP port for the calls you host. Needed if you forward a port on your \
             router. Blank: any free port.",
        ),
    }
}
