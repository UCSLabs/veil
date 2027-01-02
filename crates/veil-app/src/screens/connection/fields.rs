//! The servers and the port of a setup: one row each, saying what is in use. A row opens in
//! place to be typed in, with its explanation under it.
//!
//! Invariants:
//! - Default's rows do not open while its fields are blank, because `Store` never saves a server
//!   into it. "New setup from Default" is the way to change them.
//! - A field with something wrong stays open until it is typed in again.
//! - A row shows where a server is, not its key. The whole text is in the open field.

use eframe::egui::{Align, Frame, Margin, Ui};

use super::Form as Editing;
use crate::connection::{DEFAULT_SETUP, Field as Setting, MAX_FIELD, MAX_SETUPS, Settings, Store};
use crate::icons::Icon;
use crate::parts::button::Button;
use crate::parts::field::Field;
use crate::parts::hint;
use crate::parts::layout::{Form, form as shape};
use crate::parts::row::{Row, group};
use crate::parts::text;
use crate::theme::{S2, S4, S5, Type, WARN};

/// The group of servers, and what stands under it.
pub(super) fn servers(ui: &mut Ui, form: &mut Editing, store: &Store) {
    let locked = form.setup_id == Some(DEFAULT_SETUP) && !form.baseline.has_servers();
    let overridden = Settings::overridden(|name| std::env::var(name).ok());
    text::section(ui, "Servers");
    group(ui, |ui| {
        for setting in Setting::ALL {
            row(ui, form, setting, locked);
            if overridden.contains(&setting) {
                replaced(ui, setting);
            }
        }
    });
    if form.draft.local_only && !form.draft.hide_address {
        text::muted(
            ui,
            "Internet fields are inactive in Local only. Your values are kept.",
            Type::Small,
        );
    }
    if !locked {
        return;
    }
    text::muted(ui, "Default always uses no outside servers.", Type::Small);
    let full = store.setups().len() >= MAX_SETUPS;
    if full {
        text::muted(
            ui,
            "Keep up to 16 saved setups. Remove one first.",
            Type::Small,
        );
    }
    let new = Button::secondary("New setup from Default")
        .icon(Icon::Plus)
        .enabled(!full)
        .centred();
    if new.show(ui).clicked() {
        form.new_setup();
    }
}

fn row(ui: &mut Ui, form: &mut Editing, setting: Setting, locked: bool) {
    let (mut name, blank, tip, help) = words(setting);
    if setting == Setting::Rendezvous && shape(ui.ctx()) == Form::Phone {
        // Room for the address beside it.
        name = "Rendezvous";
    }
    let usable = !locked && (!form.draft.local_only || setting == Setting::Port);
    let value = form.draft.field_mut(setting).trim().to_owned();
    let value = shown(&value).unwrap_or(blank);
    let row = Row::new(name).value(value).hint(tip).enabled(usable);
    if !usable {
        row.fact(ui);
        return;
    }
    let row = row.nav(ui);
    let wrong = form.problems.iter().any(|(field, _)| *field == setting);
    let mut open = wrong || form.open.contains(&setting);
    if row.clicked() && !wrong {
        form.open.retain(|other| *other != setting);
        open = !open;
        if open {
            form.open.push(setting);
        }
    }
    ui.ctx()
        .accesskit_node_builder(row.id, |node| node.set_expanded(open));
    if !open {
        return;
    }
    under(ui, |ui| {
        let problem = form.problems.iter().find(|(field, _)| *field == setting);
        let problem = problem.map(|(_, why)| why.clone());
        let entered = Field::new(form.draft.field_mut(setting), name)
            .hint(blank)
            .error(problem.as_deref())
            .limit(MAX_FIELD)
            .show(ui);
        if row.clicked() {
            entered.response.request_focus();
        }
        if wrong && std::mem::take(&mut form.reveal) {
            entered.response.scroll_to_me(Some(Align::Center));
        }
        if entered.response.changed() {
            form.problems.retain(|(field, _)| *field != setting);
        }
        if entered.submitted && !wrong {
            form.open.retain(|other| *other != setting);
        }
        text::muted(ui, help, Type::Small);
    });
}

/// Something more about the row just drawn, in line with its label.
fn under(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let margin = Margin {
        left: S5 as i8,
        right: S5 as i8,
        top: 0,
        bottom: S4 as i8,
    };
    Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = S2;
        add(ui);
    });
}

/// An environment variable is used instead of this field for now.
fn replaced(ui: &mut Ui, setting: Setting) {
    under(ui, |ui| {
        let line = format!("Replaced by {env} for now", env = setting.env());
        hint::on(
            text::coloured(ui, &line, Type::Small, WARN),
            "An environment variable is set, so calls use its value instead of \
                 this one. Remove the variable to use this setting.",
        );
    });
}

/// What a row shows of a field that is filled in: a server's address without its key.
fn shown(value: &str) -> Option<&str> {
    let address = value.rsplit_once('@').map_or(value, |(_, address)| address);
    (!address.is_empty()).then_some(address)
}

/// Each field's label, what blank means, its tooltip, and the help under it once it is open.
fn words(setting: Setting) -> (&'static str, &'static str, &'static str, &'static str) {
    match setting {
        Setting::Rendezvous => (
            "Rendezvous and relay",
            ON_THIS_DEVICE,
            RENDEZVOUS_TIP,
            RENDEZVOUS_HELP,
        ),
        Setting::Forwarder => ("Forwarder", ON_THIS_DEVICE, FORWARDER_TIP, FORWARDER_HELP),
        Setting::Advertise => ("Public addresses", AUTOMATIC, ADVERTISE_TIP, ADVERTISE_HELP),
        Setting::Port => ("Call port", "Any", PORT_TIP, PORT_HELP),
    }
}

// Not "Veil's own", which could be read as a server that Veil's makers run.
const ON_THIS_DEVICE: &str = "On this device";
const AUTOMATIC: &str = "Automatic";

const RENDEZVOUS_TIP: &str = "A veil-node that helps guests find you, and relays when a direct link fails. It \
     sees IP addresses and timing, never your call. HOST is an IP or a DNS name; the \
     key stops any other server answering. Blank: Veil runs one on your computer for \
     each call you host.";
const RENDEZVOUS_HELP: &str = "Helps guests find you and relays encrypted traffic when direct links fail. Use KEY@HOST:PORT from veil-node. Leave blank to run this on your computer for calls you host.";
const FORWARDER_TIP: &str = "A veil-node that carries calls of 5 or more people, so your upload does not grow \
     with each person. It sees sealed frames only. HOST is an IP or a DNS name. Blank: \
     your own, which only people on your network can reach.";
const FORWARDER_HELP: &str = "Carries larger calls without increasing your upload for every participant. Use KEY@HOST:PORT from veil-node. Leave blank to use your own, which participants must be able to reach.";
const ADVERTISE_TIP: &str = "Addresses guests can dial you on directly, such as your router's public IP with \
     a port forwarded to this computer. Veil puts them first in every invite.";
const ADVERTISE_HELP: &str = "Public IP:PORT addresses guests can dial directly. Separate multiple addresses with commas. They appear first in your invitation.";
const PORT_TIP: &str = "A fixed UDP port for the calls you host. Needed if you forward a port on your \
     router. Blank: any free port.";
const PORT_HELP: &str = "A fixed UDP port for hosting. Use 1 to 65535, or leave blank to choose a free port. Your own rendezvous and forwarder use the next two ports, so allow all three in a firewall or router.";

#[cfg(test)]
mod tests {
    use super::shown;

    #[test]
    fn a_row_shows_where_a_server_is_and_not_its_key() {
        assert_eq!(
            shown("abc123@relay.example.org:7700"),
            Some("relay.example.org:7700")
        );
        assert_eq!(shown("192.0.2.7:7710"), Some("192.0.2.7:7710"));
        assert_eq!(shown(""), None);
        assert_eq!(shown("abc123@"), None);
    }
}
