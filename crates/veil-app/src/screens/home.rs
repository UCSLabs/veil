//! The first screen (your name, start a call, join one with an invite link, or try the demo)
//! and the screen after a call ends.
//!
//! Invariants:
//! - An invite is checked here (signature, expiry) before any device or network starts, so a
//!   bad link is reported where it was pasted. A short link is checked for its form only: the
//!   invite it stands for is fetched and verified when the call starts.

use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Align, Layout, TextEdit};
use veil_security::short_invite::InviteLink;

use crate::app::VeilApp;
use crate::icons::Icon;
use crate::model::clock;
use crate::theme::{self, FORM_CONTROL_WIDTH, FORM_WIDTH, HELP_WIDTH, MUTED, PAGE_COLUMN_GAP};
use crate::widgets::{Tone, card, pill};

const COLUMN: f32 = 440.0;

/// Help follows the control in use without changing any call or device state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum HomeHelp {
    #[default]
    Welcome,
    Name,
    NewCall,
    Join,
    Demo,
    Connection,
    DeviceKey,
    NewKey,
    Logs,
    Updates,
    SetupSelector,
    SetupCalls(bool),
    SetupJoining(bool),
    SetupServers,
    SetupHosting(bool),
    SetupManage,
}

impl HomeHelp {
    pub(super) fn text(self) -> (&'static str, &'static str) {
        let (title, detail) = match self {
            Self::SetupSelector => (
                "Active setup",
                "Switch to a saved setup for your next call. Manage connections to add or edit setups.",
            ),
            Self::SetupCalls(true) => (
                "Local calls",
                "Calls stay on connected local networks. Internet servers and router port opening are disabled.",
            ),
            Self::SetupCalls(false) => (
                "Internet and local calls",
                "Internet and local calls are enabled. This shows your settings; it does not confirm reachability.",
            ),
            Self::SetupJoining(true) => (
                "Address hidden when joining",
                "The relay hides your IP from participants when joining. The relay still sees it. Hosting is unaffected.",
            ),
            Self::SetupJoining(false) => (
                "Direct joining",
                "Direct connections are allowed when joining. Other participants may see your IP address.",
            ),
            Self::SetupServers => (
                "Connection servers",
                "Built-in helpers start when you host. A server check verifies reachability, not permission to host.",
            ),
            Self::SetupHosting(true) => (
                "Check local hosting",
                "Local hosting has not been verified. Join from another device on this network to check it.",
            ),
            Self::SetupHosting(false) => (
                "Check hosting",
                "Hosting has not been verified. Join from a second device to check the incoming path.",
            ),
            Self::SetupManage => (
                "Manage connections",
                "Add, rename, remove or test saved setups. Saving a setup makes it active for your next call.",
            ),
            Self::Welcome => (
                "Veil",
                "Video calls, screen sharing and chat, with no accounts or telemetry. Your device creates the keys, and the people in your call hold them.",
            ),
            Self::Name => (
                "Your name",
                "This is the name other people see in your call. You need a name before starting or joining.",
            ),
            Self::NewCall => (
                "Start a call",
                "Check your camera and microphone, then start the call and share an invite link. People you invite wait in the lobby until you admit them.",
            ),
            Self::Join => (
                "Join with an invite",
                "Paste the invite link you were sent. Veil checks it before opening your camera or connecting. You can check your camera and microphone before joining the host's lobby.",
            ),
            Self::Demo => (
                "Try a demo call",
                "Explore the interface with simulated people. Nothing is sent, and you do not need anyone else to join.",
            ),
            Self::Connection => (
                "Connection",
                "Choose Local only and nearby discovery, your own servers, a fixed call port, or address privacy. These settings apply to your next call.",
            ),
            Self::DeviceKey => (
                "Your device key",
                "Copy this public key to share with someone who runs a veil-node, so they can let you host calls through it. It identifies this device and cannot be used to sign in as you.",
            ),
            Self::NewKey => (
                "Replace your device key",
                "A new key means people who verified you see a new device. Use it if you think your key was copied. The first click asks for confirmation; the second replaces the key.",
            ),
            Self::Logs => (
                "Logs",
                "Open the folder with Veil's log files. If something goes wrong, use veil.log, or veil.previous.log if Veil froze or closed. They hold states, timings and errors: no names, chat or invite links.",
            ),
            Self::Updates => (
                "Check for updates",
                "Asks GitHub once per start whether a newer Veil is out. GitHub sees your IP address. Nothing is downloaded unless you choose Install.",
            ),
        };
        (crate::i18n::tr(title), crate::i18n::tr(detail))
    }
}

pub(super) type HomeHelpState = crate::widgets::HelpState<HomeHelp>;

pub(super) fn track_help(response: &egui::Response, help: HomeHelp, state: &mut HomeHelpState) {
    state.track(response, help);
}

pub fn show(app: &mut VeilApp, ui: &mut egui::Ui) {
    if let Some(Err(problem)) = app.log_opener.poll() {
        app.set_localized_home_error(problem.localized());
    }
    let mut help_state = HomeHelpState::default();
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE).inner_margin(32))
        .show(ui, |ui| {
            // The update banner takes room from the form, so the page goes compact with it.
            let compact_height = ui.available_height() < 800.0
                || matches!(app.updates.status(), crate::update::Status::Available(_));
            let height_key = ui.make_persistent_id("home-content-height");
            let last_height: f32 = ui.ctx().data(|d| d.get_temp(height_key)).unwrap_or(0.0);
            let top = ((ui.available_height() - last_height) * 0.5).max(0.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(top);
                let show_help = ui.available_width() >= FORM_WIDTH + PAGE_COLUMN_GAP + HELP_WIDTH;
                let width = ui.available_width().min(if show_help {
                    FORM_WIDTH + PAGE_COLUMN_GAP + HELP_WIDTH
                } else {
                    FORM_WIDTH
                });
                let content = ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                                crate::logo::show(
                                    ui,
                                    if compact_height { 128.0 } else { 160.0 },
                                    theme::PAGE,
                                );
                            });
                            ui.add_space(if compact_height { 16.0 } else { 24.0 });
                            update_banner(app, ui, width - 42.0);
                            let mut helper_rect = None;
                            if show_help {
                                crate::i18n::row(ui, Align::Min, |ui| {
                                    ui.spacing_mut().item_spacing.x = PAGE_COLUMN_GAP;
                                    let form = ui.allocate_ui_with_layout(
                                        egui::vec2(FORM_WIDTH, 0.0),
                                        Layout::top_down(Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = theme::GAP;
                                            home_form(app, ui, FORM_WIDTH, &mut help_state, false)
                                        },
                                    );
                                    helper_rect = Some(
                                        ui.allocate_exact_size(
                                            egui::vec2(HELP_WIDTH, form.inner.rect.height()),
                                            egui::Sense::hover(),
                                        )
                                        .0,
                                    );
                                });
                            } else {
                                home_form(app, ui, width, &mut help_state, true);
                                ui.add_space(8.0);
                                let setup_hdr_lbl = crate::i18n::tr("Your setup");
                                let hdr = egui::CollapsingHeader::new(crate::i18n::display_button(
                                    ui,
                                    setup_hdr_lbl,
                                ))
                                .show(ui, |ui| {
                                    if let Some(action) = super::home_setup::summary(
                                        ui,
                                        &app.connection,
                                        &mut help_state,
                                        true,
                                    ) {
                                        super::home_setup::apply(app, action);
                                    }
                                });
                                crate::i18n::set_button_name(
                                    ui,
                                    &hdr.header_response,
                                    hdr.openness > 0.5,
                                    setup_hdr_lbl,
                                );
                            }
                            ui.add_space(20.0);
                            crate::i18n::rich_label(
                                ui,
                                crate::i18n::tr("Tools"),
                                theme::bold(16.0),
                                theme::TEXT,
                            );
                            ui.add_space(4.0);
                            crate::screens::home_tools::show(app, ui, width, &mut help_state);
                            // Draw help after all controls have reported hover/focus, in
                            // the space reserved alongside the form. No frame of delay.
                            if let Some(rect) = helper_rect {
                                let mut helper = ui.new_child(
                                    egui::UiBuilder::new()
                                        .id_salt("home-helper")
                                        .max_rect(rect)
                                        .layout(Layout::top_down(Align::Center)),
                                );
                                if let Some(action) = super::home_setup::helper_card(
                                    &mut helper,
                                    &mut help_state,
                                    rect.height(),
                                    &app.connection,
                                ) {
                                    super::home_setup::apply(app, action);
                                }
                            }
                        },
                    );
                });
                let height = content.response.rect.height();
                if (height - last_height).abs() > 0.5 {
                    ui.ctx().data_mut(|d| d.insert_temp(height_key, height));
                    ui.ctx().request_repaint();
                }
            });
        });
}

pub(super) fn helper_text(ui: &mut egui::Ui, help: HomeHelp) {
    let (title, detail) = help.text();
    let welcome = matches!(help, HomeHelp::Welcome);
    let title_font = theme::bold(if welcome { 28.0 } else { 20.0 });
    crate::i18n::rich_label(ui, title, title_font, ui.visuals().text_color());
    ui.add_space(8.0);
    let detail_font = egui::TextStyle::Body.resolve(ui.style());
    crate::i18n::rich_label(ui, detail, detail_font, MUTED);
}

fn home_form(
    app: &mut VeilApp,
    ui: &mut egui::Ui,
    width: f32,
    help: &mut HomeHelpState,
    show_tooltips: bool,
) -> egui::Response {
    card()
        .show(ui, |ui| {
            ui.set_width((width - 42.0).max(0.0));
            let name_lbl = crate::i18n::tr("Your name");
            let label = crate::i18n::ui_label(ui, name_lbl, |rt| rt.color(MUTED));
            let name_hint = crate::i18n::tr("How others see you");
            let name = ui
                .add(
                    TextEdit::singleline(&mut app.name)
                        .align(egui::Align2::CENTER_CENTER)
                        .hint_text(crate::i18n::display_body(ui, name_hint))
                        .char_limit(veil_call::app_msg::MAX_NAME_CHARS)
                        .desired_width(ui.available_width().min(FORM_CONTROL_WIDTH)),
                )
                .labelled_by(label.id);
            crate::i18n::set_text_edit_hint(ui, &name, name_hint);
            track_form_help(&name, HomeHelp::Name, help, show_tooltips);
            track_form_help(&label, HomeHelp::Name, help, show_tooltips);
            ui.add_space(12.0);
            start_section(app, ui, help, show_tooltips);
            ui.add_space(20.0);
            ui.separator();
            ui.add_space(12.0);
            join_section(app, ui, help, show_tooltips);
            if let Some(error) = &app.home_error {
                ui.add_space(8.0);
                let error_font = egui::TextStyle::Body.resolve(ui.style());
                crate::i18n::rich_label(
                    ui,
                    crate::i18n::tr(error),
                    error_font,
                    theme::DANGER_HOVER,
                );
            }
            let keys = app.keys.clone();
            let verified = move |key: &veil_security::PublicId| {
                keys.lock().is_ok_and(|keys| keys.is_verified(key))
            };
            if let Some(invite) = app.nearby.ui(ui, verified) {
                app.joining = Some(invite);
                app.demo = false;
                start(app, false);
            }
        })
        .response
}

fn start_section(
    app: &mut VeilApp,
    ui: &mut egui::Ui,
    help: &mut HomeHelpState,
    show_tooltips: bool,
) {
    let button = pill(
        ui,
        Some(Icon::Video),
        crate::i18n::tr("New call"),
        Tone::Primary,
        ui.available_width().min(FORM_CONTROL_WIDTH),
    );
    track_form_help(&button, HomeHelp::NewCall, help, show_tooltips);
    if button.clicked() {
        app.demo = false;
        start(app, true);
    }
}

fn join_section(
    app: &mut VeilApp,
    ui: &mut egui::Ui,
    help: &mut HomeHelpState,
    show_tooltips: bool,
) {
    let label = crate::i18n::ui_label(ui, crate::i18n::tr("Join a call"), |rt| {
        rt.font(theme::bold(18.0))
    });
    ui.add_space(4.0);
    let invite_hint = crate::i18n::tr("Paste an invite link (veil:...)");
    let field = ui
        .add(
            TextEdit::singleline(&mut app.invite)
                .align(egui::Align2::CENTER_CENTER)
                .hint_text(crate::i18n::display_body(ui, invite_hint))
                .desired_width(ui.available_width().min(FORM_CONTROL_WIDTH)),
        )
        .labelled_by(label.id);
    crate::i18n::set_text_edit_hint(ui, &field, invite_hint);
    track_form_help(&field, HomeHelp::Join, help, show_tooltips);
    let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    ui.add_space(8.0);
    let button = pill(
        ui,
        Some(Icon::Link),
        crate::i18n::tr("Join"),
        Tone::Quiet,
        ui.available_width().min(FORM_CONTROL_WIDTH),
    );
    track_form_help(&button, HomeHelp::Join, help, show_tooltips);
    if button.clicked() || entered {
        match check_invite(&app.invite) {
            Ok(invite) => {
                app.joining = Some(invite);
                app.demo = false;
                start(app, false);
            }
            Err(mut problem) => {
                if matches!(app.updates.status(), crate::update::Status::Available(_)) {
                    problem.push(' ');
                    problem.push_str(crate::i18n::tr(
                        "It may be from a newer Veil: update above, then try again.",
                    ));
                }
                app.set_localized_home_error(problem);
            }
        }
    }
}

fn track_form_help(
    response: &egui::Response,
    topic: HomeHelp,
    help: &mut HomeHelpState,
    show_tooltips: bool,
) {
    track_help(response, topic, help);
    if show_tooltips {
        crate::i18n::hover_text(response.clone(), topic.text().1);
    }
}

/// A small text button with no frame.
pub(crate) fn link(ui: &mut egui::Ui, text: &str, colour: egui::Color32) -> egui::Response {
    let shown = crate::i18n::rich_widget(ui, text, |rt| rt.small().color(colour));
    let resp = ui.add(egui::Button::new(shown).frame(false));
    crate::i18n::set_button_name(ui, &resp, false, text);
    resp
}

/// A card above everything else while a newer Veil is out, so it is not missed: older
/// versions may not open newer invite links. Install where this build can install itself,
/// otherwise a button to the release page.
fn update_banner(app: &mut VeilApp, ui: &mut egui::Ui, width: f32) {
    use crate::update::{self, Install, Status};
    let Status::Available(version) = app.updates.status() else {
        return;
    };
    let install = app.updates.install_state();
    // One row, so the form below stays in view without scrolling. Detail is in tooltips.
    card()
        .stroke(egui::Stroke::new(1.5, theme::ACCENT))
        .inner_margin(egui::Margin::symmetric(16, 8))
        .show(ui, |ui| {
            // `width` assumes the card's usual 20 px side margin; this one uses 16.
            ui.set_width(width + 8.0);
            crate::i18n::row(ui, Align::Center, |ui| {
                let installed = update::shown_version(update::DEV_BUILD);
                let out = crate::i18n::trf("Veil {version} is out", &[("version", &version.to_string())]);
                let tip = crate::i18n::trf(
                    "You have {installed}. Update so you can open the newest invite links.",
                    &[("installed", &installed)],
                );
                let have = crate::i18n::trf("You have {installed}", &[("installed", &installed)]);
                crate::i18n::hover_text(crate::i18n::ui_label(ui, &out, |rt| rt.strong()), &tip);
                crate::i18n::ui_label(ui, &have, |rt| rt.small().color(MUTED));
                crate::i18n::end_row(ui, Align::Center, |ui| {
                    if !app.updates.can_install() {
                        let button = crate::i18n::hover_text(pill(
                            ui,
                            None,
                            crate::i18n::tr("Get the update"),
                            Tone::Primary,
                            150.0,
                        ), crate::i18n::tr("Opens the release page."),);
                        if button.clicked() {
                            update::open(version);
                        }
                        return;
                    }
                    match &install {
                        Install::Idle | Install::Failed(_) => {
                            let button = crate::i18n::hover_text(pill(
                                ui,
                                None,
                                crate::i18n::tr("Install and restart"),
                                Tone::Primary,
                                170.0,
                            ), crate::i18n::tr(
                                    "Downloads it from GitHub, checks Veil's release signature, then installs it. Veil restarts to finish.",
                                ),);
                            if button.clicked() {
                                app.updates.install(version, ui.ctx());
                            }
                        }
                        Install::Working(step) => {
                            let msg = translate_install_step(step);
                            crate::i18n::ui_label(ui, &msg, |rt| rt.color(MUTED));
                        }
                        Install::Started => {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                    if crate::i18n::hover_text(link(ui, crate::i18n::tr("What's new"), MUTED), crate::i18n::tr("Opens the release page."),)
                        .clicked()
                    {
                        update::open(version);
                    }
                });
            });
            if let Install::Failed(why) = &install {
                crate::i18n::ui_label(ui, crate::i18n::tr("Update failed."), |rt| {
                    rt.small().color(theme::WARN)
                });
                let detail = translate_install_failure(why);
                crate::i18n::ui_label(ui, &detail, |rt| rt.small().color(MUTED));
            }
        });
    ui.add_space(12.0);
}

/// Reads an invite link, or says plainly what is wrong with it.
fn check_invite(text: &str) -> Result<InviteLink, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(crate::i18n::tr("Paste the invite link you were sent.").to_owned());
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    InviteLink::parse(text, now).map_err(|e| {
        let reason = invite_error_reason(&e);
        crate::i18n::trf(
            "This invite link does not work: {error}",
            &[("error", &reason)],
        )
    })
}

fn invite_error_reason(err: &veil_security::SecurityError) -> String {
    use veil_security::SecurityError;
    match err {
        SecurityError::BadSignature => crate::i18n::tr("signature did not verify").to_owned(),
        SecurityError::BadKey => crate::i18n::tr("key is not valid").to_owned(),
        SecurityError::Malformed(part) => {
            let part_tr = crate::i18n::tr(part);
            crate::i18n::trf("malformed input: {part}", &[("part", part_tr)])
        }
        SecurityError::Expired => crate::i18n::tr("invite has expired").to_owned(),
        SecurityError::TooLarge => crate::i18n::tr("input is too large").to_owned(),
        SecurityError::UnknownKey => crate::i18n::tr("frame uses an unknown key").to_owned(),
        SecurityError::Replay => crate::i18n::tr("frame was replayed or is too old").to_owned(),
        SecurityError::Decrypt => crate::i18n::tr("decryption failed").to_owned(),
        SecurityError::Encrypt => crate::i18n::tr("encryption failed").to_owned(),
        SecurityError::CounterExhausted => {
            crate::i18n::tr("frame counter exhausted, rekey required").to_owned()
        }
    }
}

pub(crate) fn start(app: &mut VeilApp, host: bool) {
    if app.name.trim().is_empty() {
        app.set_localized_home_error(crate::i18n::tr("Enter your name first.").to_owned());
        return;
    }
    app.clear_home_error();
    app.nearby.stop();
    app.go_pre_join(host);
}

/// After leaving: how long the call lasted, and the way back.
pub fn ended(app: &mut VeilApp, ui: &mut egui::Ui) {
    let crate::app::Screen::Ended {
        title,
        lasted,
        reason,
    } = &app.screen
    else {
        return;
    };
    let (title, lasted, reason) = (title.clone(), *lasted, reason.clone());
    page(ui, "ended", |ui| {
        let shown_reason = crate::i18n::tr(&reason);
        crate::i18n::ui_label(ui, shown_reason, |rt| rt.font(theme::bold(28.0)));
        let meta = format!("{title} · {}", clock(lasted));
        crate::i18n::ui_label(ui, &meta, |rt| rt.color(MUTED));
        ui.add_space(20.0);
        if pill(
            ui,
            None,
            crate::i18n::tr("Back to home"),
            Tone::Primary,
            220.0,
        )
        .clicked()
        {
            app.go_home();
        }
        let report_lbl = crate::i18n::tr("Connection report");
        let report_link = ui.link(crate::i18n::display_body(ui, report_lbl));
        crate::i18n::set_link_name(ui, &report_link, report_lbl);
        if report_link.clicked() {
            app.diagnostics.open();
        }
    });
}

/// A column on the page background, centred both ways. `id` names the screen: the column's
/// height is remembered from the last frame, so a screen settles one frame after it first
/// shows or changes height.
pub fn page(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE))
        .show(ui, |ui| {
            let key = ui.make_persistent_id(("page", id));
            let last: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
            ui.add_space(top_space(ui.available_height(), last));
            let height = ui
                .with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.set_max_width(COLUMN);
                    add(ui);
                })
                .response
                .rect
                .height();
            if (height - last).abs() > 0.5 {
                ui.ctx().data_mut(|d| d.insert_temp(key, height));
                ui.ctx().request_repaint();
            }
        });
}

/// Space above a column `content` high on a page `available` high: a little above centre,
/// which reads as centred, and never less than a small margin.
fn top_space(available: f32, content: f32) -> f32 {
    ((available - content) * 0.45).max(24.0)
}

/// Translates an updater step string, separating dynamic `"Downloading <amount>"` suffixes so
/// progress percentages and megabytes use a translated template.
fn translate_install_step(step: &str) -> String {
    if let Some(amount) = step.strip_prefix("Downloading ") {
        return crate::i18n::trf("Downloading {amount}", &[("amount", amount)]);
    }
    match step {
        "Starting" => crate::i18n::tr("Starting").to_owned(),
        "Checking the release" => crate::i18n::tr("Checking the release").to_owned(),
        "Installing" => crate::i18n::tr("Installing").to_owned(),
        _ => crate::i18n::tr(step).to_owned(),
    }
}

fn translate_install_failure(why: &str) -> String {
    match why {
        "this copy of Veil is updated by hand"
        | "cannot start the download"
        | "update stopped: Local only is enabled"
        | "the download timed out"
        | "invalid release URL"
        | "the release URL must use HTTPS"
        | "the redirect has no valid location"
        | "too many release redirects"
        | "the release does not have this file"
        | "the release key is not valid"
        | "the release signature is the wrong size"
        | "the release signature does not match Veil's release key"
        | "the checksum list is not text"
        | "the download does not match the signed checksum, so it was deleted"
        | "an unexpected HTTP request was attempted"
        | "cannot find the AppImage's folder"
        | "cannot find Veil's folder"
        | "no download folder"
        | "not a Windows install"
        | "not a macOS app"
        | "not an AppImage" => return crate::i18n::tr(why).to_owned(),
        _ => {}
    }
    if let Some(code) = why.strip_prefix("GitHub answered ") {
        return crate::i18n::trf("GitHub answered {code}", &[("code", code)]);
    }
    if let Some(name) = why
        .strip_prefix("the checksum list names ")
        .and_then(|rest| rest.strip_suffix(" twice"))
    {
        return crate::i18n::trf("the checksum list names {name} twice", &[("name", name)]);
    }
    if let Some(name) = why.strip_prefix("the signed checksum list does not name ") {
        return crate::i18n::trf(
            "the signed checksum list does not name {name}",
            &[("name", name)],
        );
    }
    for (prefix, template) in [
        (
            "could not reach GitHub (",
            "could not reach GitHub ({detail})",
        ),
        ("the download failed (", "the download failed ({detail})"),
        (
            "could not keep the download (",
            "could not keep the download ({detail})",
        ),
        ("could not save (", "could not save ({detail})"),
        (
            "cannot make a download folder (",
            "cannot make a download folder ({detail})",
        ),
        ("cannot replace Veil (", "cannot replace Veil ({detail})"),
        (
            "cannot start the install (",
            "cannot start the install ({detail})",
        ),
        ("cannot find Veil (", "cannot find Veil ({detail})"),
        (
            "cannot prepare the install (",
            "cannot prepare the install ({detail})",
        ),
        (
            "cannot mount the update (",
            "cannot mount the update ({detail})",
        ),
    ] {
        if let Some(detail) = why
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return crate::i18n::trf(template, &[("detail", detail)]);
        }
    }
    if let Some(rest) = why.strip_prefix("cannot start ")
        && let Some((program, detail)) = rest.split_once(" (")
        && let Some(detail) = detail.strip_suffix(')')
    {
        return crate::i18n::trf(
            "cannot start {program} ({detail})",
            &[("program", program), ("detail", detail)],
        );
    }
    if let Some(rest) = why.strip_prefix("cannot write to ")
        && let Some((folder, detail)) = rest.split_once(" (")
        && let Some(detail) = detail.strip_suffix(')')
    {
        return crate::i18n::trf(
            "cannot write to {folder} ({detail})",
            &[("folder", folder), ("detail", detail)],
        );
    }
    if let Some((program, rest)) = why.split_once(" failed (")
        && let Some((status, reason)) = rest.split_once("): ")
    {
        return crate::i18n::trf(
            "{program} failed ({status}): {why}",
            &[("program", program), ("status", status), ("why", reason)],
        );
    }
    why.to_owned()
}

#[cfg(test)]
mod tests {
    use super::top_space;
    use super::translate_install_failure;
    use super::translate_install_step;
    use super::{HomeHelp, HomeHelpState, track_help};
    use eframe::egui;

    fn help_frame(
        ctx: &egui::Context,
        pointer: Option<egui::Pos2>,
        focus_name: bool,
    ) -> (HomeHelp, [egui::Rect; 2]) {
        let event = egui::Event::PointerMoved(pointer.unwrap_or(egui::pos2(500.0, 500.0)));
        let input = egui::RawInput {
            events: vec![event],
            ..Default::default()
        };
        let mut active = HomeHelp::Welcome;
        let mut rects = [egui::Rect::NOTHING; 2];
        let mut output = ctx.run_ui(input, |ui| {
            let mut help = HomeHelpState::default();
            for (index, topic) in [HomeHelp::Name, HomeHelp::Join].into_iter().enumerate() {
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(200.0, 40.0), egui::Sense::click());
                rects[index] = rect;
                if index == 0 && focus_name {
                    response.request_focus();
                }
                track_help(&response, topic, &mut help);
            }
            active = help.active();
        });
        output.textures_delta.clear();
        (active, rects)
    }

    #[test]
    fn hover_help_follows_pointer_and_returns_to_about() {
        let ctx = egui::Context::default();
        let (_, rects) = help_frame(&ctx, None, false);
        assert_eq!(
            help_frame(&ctx, Some(rects[0].center()), false).0,
            HomeHelp::Name
        );
        assert_eq!(
            help_frame(&ctx, Some(rects[1].center()), false).0,
            HomeHelp::Join
        );
        assert_eq!(help_frame(&ctx, None, false).0, HomeHelp::Welcome);
    }

    #[test]
    fn hover_help_overrides_focus_then_restores_focused_help() {
        let ctx = egui::Context::default();
        let (_, rects) = help_frame(&ctx, None, true);
        assert_eq!(help_frame(&ctx, None, true).0, HomeHelp::Name);
        assert_eq!(
            help_frame(&ctx, Some(rects[1].center()), true).0,
            HomeHelp::Join
        );
        assert_eq!(help_frame(&ctx, None, true).0, HomeHelp::Name);
    }

    #[test]
    fn a_short_column_sits_just_above_centre() {
        // 800 high page, 400 high column: 200 each side if centred, a little less above.
        assert_eq!(top_space(800.0, 400.0), 180.0);
    }

    #[test]
    fn a_tall_column_keeps_a_small_margin() {
        assert_eq!(top_space(500.0, 900.0), 24.0);
    }

    #[test]
    fn install_step_translates_dynamic_download_progress() {
        let _guard = crate::i18n::lock_lang_for_test();
        {
            let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
            assert_eq!(translate_install_step("Downloading 50%"), "Downloading 50%");
            assert_eq!(
                translate_install_step("Downloading 12 MB"),
                "Downloading 12 MB"
            );
        }
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
        assert_eq!(translate_install_step("Starting"), "התחלה");
        assert_eq!(translate_install_step("Downloading 50%"), "הורדה 50%");
        assert_eq!(translate_install_step("Downloading 12 MB"), "הורדה 12 MB");
        assert_eq!(translate_install_step("Installing"), "התקנה");
    }

    #[test]
    fn install_failure_translates_formatted_updater_reasons() {
        let _lock = crate::i18n::lock_lang_for_test();
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
        assert_eq!(
            translate_install_failure("the download failed (connection reset)"),
            "ההורדה נכשלה (connection reset)"
        );
        assert_eq!(
            translate_install_failure("could not reach GitHub (timed out)"),
            "לא ניתן היה ליצור קשר עם GitHub (timed out)"
        );
        assert_eq!(
            translate_install_failure("GitHub answered 503"),
            "GitHub השיב בקוד 503"
        );
        assert_eq!(
            translate_install_failure("the signed checksum list does not name veil.dmg"),
            "רשימת סכומי הבדיקה החתומה אינה כוללת את veil.dmg"
        );
        assert_eq!(
            translate_install_failure("the checksum list names veil.dmg twice"),
            "רשימת סכומי הבדיקה כוללת את veil.dmg פעמיים"
        );
        assert_eq!(
            translate_install_failure("cannot replace Veil (Permission denied (os error 13))"),
            "לא ניתן להחליף את Veil (Permission denied (os error 13))"
        );
        assert_eq!(
            translate_install_failure(
                "cannot start /usr/bin/hdiutil (No such file or directory (os error 2))"
            ),
            "לא ניתן להפעיל את /usr/bin/hdiutil (No such file or directory (os error 2))"
        );
        assert_eq!(
            translate_install_failure(
                "cannot write to /Applications/.Veil.app.update (cannot start /usr/bin/ditto (No such file or directory))"
            ),
            "לא ניתן לכתוב אל /Applications/.Veil.app.update (cannot start /usr/bin/ditto (No such file or directory))"
        );
        assert_eq!(
            translate_install_failure("hdiutil failed (exit status: 1): resource busy"),
            "hdiutil נכשל (exit status: 1): resource busy"
        );
    }
}
