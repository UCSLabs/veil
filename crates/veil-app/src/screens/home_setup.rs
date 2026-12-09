//! A persistent summary of saved intent; only explicit checks prove server reachability.

use super::home::{HomeHelp, HomeHelpState, helper_text, track_help};
use crate::connection::{Field, Store};
use crate::theme::{self, MUTED};
use eframe::egui::{self, Align, Layout};

pub(super) enum Action {
    Activate(u64),
    Manage,
}

pub(super) fn helper_card(
    ui: &mut egui::Ui,
    help: &mut HomeHelpState,
    height: f32,
    store: &Store,
) -> Option<Action> {
    let mut action = None;
    crate::widgets::card().show(ui, |ui| {
        ui.set_width(theme::HELP_WIDTH - 42.0);
        ui.set_min_height((height - 42.0).max(0.0));
        // Reserve the upper text, then draw it after the summary has reported hover/focus.
        let text_rect = ui
            .scope_builder(egui::UiBuilder::new().invisible(), |ui| {
                helper_text(ui, help.active());
            })
            .response
            .rect;
        let gap = (ui.max_rect().bottom() - ui.cursor().top() - 204.0).max(8.0);
        ui.add_space(gap);
        ui.separator();
        ui.add_space(4.0);
        action = summary(ui, store, help, false);
        let mut text_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("setup-context-help")
                .max_rect(text_rect)
                .layout(Layout::top_down(Align::Center)),
        );
        helper_text(&mut text_ui, help.active());
    });
    action
}

pub(super) fn summary(
    ui: &mut egui::Ui,
    store: &Store,
    help: &mut HomeHelpState,
    show_tooltips: bool,
) -> Option<Action> {
    let mut action = None;
    ui.with_layout(Layout::top_down(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        crate::i18n::ui_label(ui, crate::i18n::tr("Your setup"), |rt| {
            rt.font(theme::bold(16.0))
        });
        let mut selected = store.active_id();
        let active_name = store.active_name().to_owned();
        let setup_label = crate::i18n::tr("Your setup");
        let selector = egui::ComboBox::from_id_salt("home-active-setup")
            .truncate()
            .width(ui.available_width().min(theme::FORM_CONTROL_WIDTH))
            .selected_text(crate::i18n::display_button(ui, &active_name))
            .show_ui(ui, |ui| {
                for setup in store.setups() {
                    let option =
                        crate::i18n::ui_selectable_value(ui, &mut selected, setup.id, &setup.name);
                    track_help(&option, HomeHelp::SetupSelector, help);
                }
            })
            .response;
        selector.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, setup_label);
            info.current_text_value = Some(active_name.clone());
            info
        });
        track_help(&selector, HomeHelp::SetupSelector, help);
        if show_tooltips {
            crate::i18n::hover_text(selector, HomeHelp::SetupSelector.text().1);
        }
        if selected != store.active_id() {
            action = Some(Action::Activate(selected));
        }
        ui.add_space(4.0);
        match store.summary_config() {
            Ok(config) => {
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    setup_row(
                        ui,
                        help,
                        crate::i18n::tr("Calls"),
                        if config.local_only {
                            crate::i18n::tr("Local only")
                        } else {
                            crate::i18n::tr("Internet + local")
                        },
                        theme::TEXT,
                        HomeHelp::SetupCalls(config.local_only),
                        show_tooltips,
                    );
                    setup_row(
                        ui,
                        help,
                        crate::i18n::tr("Joining"),
                        if config.relay_only {
                            crate::i18n::tr("Address hidden")
                        } else {
                            crate::i18n::tr("Direct allowed")
                        },
                        theme::TEXT,
                        HomeHelp::SetupJoining(config.relay_only),
                        show_tooltips,
                    );
                    let (servers, colour) = server_status(store, &config);
                    setup_row(
                        ui,
                        help,
                        crate::i18n::tr("Servers"),
                        servers,
                        colour,
                        HomeHelp::SetupServers,
                        show_tooltips,
                    );
                    setup_row(
                        ui,
                        help,
                        crate::i18n::tr("Hosting"),
                        crate::i18n::tr("Not verified"),
                        theme::TEXT,
                        HomeHelp::SetupHosting(config.local_only),
                        show_tooltips,
                    );
                });
            }
            Err(problem) => {
                crate::i18n::ui_label(ui, crate::i18n::tr(problem), |rt| {
                    rt.small().color(theme::WARN)
                });
            }
        }
        let overrides = Field::ALL
            .iter()
            .any(|field| std::env::var(field.env()).is_ok_and(|value| !value.trim().is_empty()));
        let manage_label = if store.problem.is_some() {
            crate::i18n::tr("Review connection settings")
        } else if overrides {
            crate::i18n::tr("Manage · environment overrides")
        } else {
            crate::i18n::tr("Manage connections")
        };
        ui.add_space(4.0);
        let manage = ui.add(egui::Link::new(crate::i18n::rich_widget(
            ui,
            manage_label,
            |rt| rt.color(theme::ACCENT_HOVER).underline(),
        )));
        crate::i18n::set_link_name(ui, &manage, manage_label);
        track_help(&manage, HomeHelp::SetupManage, help);
        let manage = if show_tooltips {
            let tip = store.problem.as_ref().map_or_else(
                || HomeHelp::SetupManage.text().1.to_owned(),
                crate::connection::StoreProblem::localized,
            );
            crate::i18n::hover_text(manage, &tip)
        } else {
            manage
        };
        if manage.clicked() {
            action = Some(Action::Manage);
        }
    });
    action
}

/// A stable label/value list with centered text inside each column.
fn status_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &str,
    colour: egui::Color32,
) -> egui::Response {
    let width = ui.available_width().min(theme::FORM_CONTROL_WIDTH);
    let row = ui
        .allocate_ui_with_layout(
            egui::vec2(width, 18.0),
            crate::i18n::row_layout(Align::Center),
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(72.0, 18.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        crate::i18n::ui_label(ui, label, |rt| rt.small().color(MUTED));
                    },
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(width - 80.0, 18.0),
                    Layout::top_down(Align::Center),
                    |ui| {
                        crate::i18n::ui_label(ui, value, |rt| {
                            rt.font(theme::bold(14.0)).color(colour)
                        });
                    },
                );
            },
        )
        .response;
    let response = ui.interact(
        row.rect,
        egui::Id::unique(("home-setup-status", label)),
        egui::Sense::focusable_noninteractive(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Label,
            ui.is_enabled(),
            format!("{label}: {value}"),
        )
    });
    if response.has_focus() {
        ui.painter().rect_stroke(
            row.rect.expand(2.0),
            4,
            egui::Stroke::new(1.0, theme::TEXT),
            egui::StrokeKind::Outside,
        );
    }
    response
}

fn setup_row(
    ui: &mut egui::Ui,
    help: &mut HomeHelpState,
    label: &str,
    value: &str,
    colour: egui::Color32,
    topic: HomeHelp,
    show_tooltips: bool,
) {
    let response = status_row(ui, label, value, colour);
    track_help(&response, topic, help);
    if show_tooltips {
        crate::i18n::hover_text(response, topic.text().1);
    }
}

fn server_status(
    store: &Store,
    config: &crate::engine::plan::NetConfig,
) -> (&'static str, egui::Color32) {
    if config.local_only {
        return (crate::i18n::tr("Off"), MUTED);
    }
    if config.rendezvous.is_none() && config.forwarder.is_none() {
        return (crate::i18n::tr("Built in"), theme::TEXT);
    }
    let checked = store.checked.as_ref().filter(|checked| {
        checked.config == *config && checked.at.elapsed() < std::time::Duration::from_secs(300)
    });
    match checked.and_then(|checked| checked.servers_reachable) {
        Some(true) => (crate::i18n::tr("Reachable"), theme::SPEAKING),
        Some(false) => (crate::i18n::tr("Check failed"), theme::WARN),
        None => (crate::i18n::tr("Not checked"), theme::TEXT),
    }
}

pub(super) fn apply(app: &mut crate::app::VeilApp, action: Action) {
    match action {
        Action::Activate(id) => match app.connection.activate(id) {
            Ok(()) => {
                app.nearby.stop();
                app.updates
                    .set_network_allowed(!app.connection.saved.local_only);
                app.data_use.set(app.connection.saved.data_use);
                match &app.connection.problem {
                    Some(problem) => app.set_localized_home_error(problem.localized()),
                    None => app.clear_home_error(),
                }
            }
            Err(problem) => {
                let cause = match &problem {
                    crate::connection::SaveError::Fields(_) => crate::i18n::tr(
                        "This setup has invalid fields. Open Connection to fix them.",
                    ),
                    crate::connection::SaveError::Conflict(why) => crate::i18n::tr(why),
                    crate::connection::SaveError::Setup(why) => crate::i18n::tr(why),
                };
                app.set_localized_home_error(crate::i18n::trf(
                    "Cannot use this setup: {problem}",
                    &[("problem", cause)],
                ));
            }
        },
        Action::Manage => {
            app.nearby.stop();
            app.screen = crate::app::Screen::Connection(Box::new(super::connection::Form::new(
                &app.connection,
            )));
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[cfg(windows)]
    fn help_frame(
        ctx: &egui::Context,
        pointer: egui::Pos2,
    ) -> (HomeHelp, Vec<egui::epaint::ClippedShape>) {
        let mut active = HomeHelp::Welcome;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                events: vec![egui::Event::PointerMoved(pointer)],
                ..Default::default()
            },
            |ui| {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(24.0, 24.0),
                    egui::vec2(theme::HELP_WIDTH, 396.0),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect)
                        .layout(Layout::top_down(Align::Center)),
                );
                let mut help = HomeHelpState::default();
                helper_card(&mut child, &mut help, 396.0, &Store::open(None));
                active = help.active();
            },
        );
        output.textures_delta.clear();
        (active, output.shapes)
    }

    #[cfg(windows)]
    #[test]
    fn summary_hover_and_keyboard_focus_update_the_visible_helper_in_the_same_frame() {
        let ctx = egui::Context::default();
        theme::load_fonts(&ctx).expect("Windows fonts");
        theme::apply(&ctx);
        let away = egui::pos2(900.0, 700.0);
        help_frame(&ctx, away);
        for (label, expected) in [
            ("Calls", HomeHelp::SetupCalls(false)),
            ("Joining", HomeHelp::SetupJoining(false)),
            ("Servers", HomeHelp::SetupServers),
            ("Hosting", HomeHelp::SetupHosting(false)),
        ] {
            let rect = ctx
                .read_response(egui::Id::unique(("home-setup-status", label)))
                .expect("status row")
                .rect;
            let (active, shapes) = help_frame(&ctx, rect.center());
            assert_eq!(active, expected);
            assert!(shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == expected.text().0)), "helper text was not painted for {expected:?}");
        }
        assert_eq!(help_frame(&ctx, away).0, HomeHelp::Welcome);
        ctx.memory_mut(|memory| {
            memory.request_focus(egui::Id::unique(("home-setup-status", "Hosting")))
        });
        assert_eq!(help_frame(&ctx, away).0, HomeHelp::SetupHosting(false));
    }

    #[test]
    fn reachability_requires_a_recent_check_of_the_same_effective_config() {
        let mut store = Store::open(None);
        let config = crate::engine::plan::NetConfig {
            rendezvous: Some(
                veil_net::NodeAddr {
                    key: veil_security::Identity::generate().public(),
                    addr: "127.0.0.1:4433".parse().expect("address"),
                }
                .into(),
            ),
            ..Default::default()
        };
        assert_eq!(server_status(&store, &config).0, "Not checked");
        store.checked = Some(crate::connection::Checked {
            config: config.clone(),
            at: std::time::Instant::now(),
            servers_reachable: Some(true),
        });
        assert_eq!(server_status(&store, &config).0, "Reachable");
        let changed = crate::engine::plan::NetConfig {
            port: 7710,
            ..config.clone()
        };
        assert_eq!(server_status(&store, &changed).0, "Not checked");
        store.checked.as_mut().expect("report").at -= std::time::Duration::from_secs(301);
        assert_eq!(server_status(&store, &config).0, "Not checked");
    }

    #[cfg(windows)]
    #[test]
    fn every_home_helper_topic_fits_with_the_persistent_setup_summary() {
        let ctx = egui::Context::default();
        theme::load_fonts(&ctx).expect("Windows fonts");
        theme::apply(&ctx);
        for topic in [
            HomeHelp::Welcome,
            HomeHelp::Name,
            HomeHelp::NewCall,
            HomeHelp::Join,
            HomeHelp::Demo,
            HomeHelp::Connection,
            HomeHelp::DeviceKey,
            HomeHelp::NewKey,
            HomeHelp::Logs,
            HomeHelp::Updates,
            HomeHelp::SetupSelector,
            HomeHelp::SetupCalls(false),
            HomeHelp::SetupCalls(true),
            HomeHelp::SetupJoining(false),
            HomeHelp::SetupJoining(true),
            HomeHelp::SetupServers,
            HomeHelp::SetupHosting(false),
            HomeHelp::SetupHosting(true),
            HomeHelp::SetupManage,
        ] {
            let store = Store::open(None);
            let height = 396.0;
            let mut measured = 0.0;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = egui::Rect::from_min_size(
                    egui::pos2(24.0, 24.0),
                    egui::vec2(theme::HELP_WIDTH, height),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(rect)
                        .layout(Layout::top_down(Align::Center)),
                );
                let (_, focused) = ui.allocate_exact_size(
                    egui::vec2(0.0, 0.0),
                    egui::Sense::focusable_noninteractive(),
                );
                focused.request_focus();
                let mut help = HomeHelpState::default();
                track_help(&focused, topic, &mut help);
                helper_card(&mut child, &mut help, height, &store);
                measured = child.min_rect().height();
            });
            output.textures_delta.clear();
            assert!(
                measured <= height + 1.0,
                "helper overflow: {topic:?}, {measured}"
            );
        }
    }

    #[test]
    #[allow(clippy::expect_used)]
    fn setup_selector_preserves_untranslated_user_setup_names_under_hebrew() {
        let _guard = crate::i18n::lock_lang_for_test();
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
        let ctx = egui::Context::default();
        let _ = theme::load_fonts(&ctx);
        theme::apply(&ctx);
        ctx.enable_accesskit();

        let mut store = Store::open(None);
        store
            .save_setup(None, "Calls", crate::connection::Settings::default())
            .expect("save setup named Calls");
        assert_eq!(store.active_name(), "Calls");

        let mut help = HomeHelpState::default();
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640.0, 480.0),
                )),
                ..Default::default()
            },
            |ui| {
                let action = summary(ui, &store, &mut help, true);
                assert!(action.is_none(), "rendering must not trigger an action");
            },
        );
        output.textures_delta.clear();

        let painted: Vec<&str> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            painted.contains(&"Calls"),
            "expected user setup name 'Calls' to stay untranslated in {painted:?}"
        );
        let update = output
            .platform_output
            .accesskit_update
            .expect("accesskit tree");
        let values: Vec<&str> = update
            .nodes
            .iter()
            .flat_map(|(_, node)| [node.label(), node.value()].into_iter().flatten())
            .collect();
        assert!(
            values.contains(&"Calls"),
            "expected untranslated AccessKit label/value 'Calls' in {values:?}"
        );
        let combo_ok = update.nodes.iter().any(|(_, node)| {
            node.role() == egui::accesskit::Role::ComboBox
                && node.label() == Some("הגדרות תצורה")
                && node.value() == Some("Calls")
        });
        assert!(
            combo_ok,
            "expected ComboBox with localized label and logical value 'Calls'"
        );
        let expected_problem = crate::connection::StoreProblem::NoDir.localized();
        let manage_bounds = update.nodes.iter().find_map(|(_, node)| {
            (node.role() == egui::accesskit::Role::Link
                && node.label() == Some(crate::i18n::tr("Review connection settings"))
                && node.description() == Some(expected_problem.as_str()))
            .then(|| node.bounds())
            .flatten()
        });
        let manage_bounds = manage_bounds.expect(
            "expected Manage link AccessKit node with bounds and StoreProblem::NoDir description",
        );

        let pointer = egui::pos2(
            ((manage_bounds.x0 + manage_bounds.x1) * 0.5) as f32,
            ((manage_bounds.y0 + manage_bounds.y1) * 0.5) as f32,
        );
        // Frame 2 moves the pointer over the link; frame 3 lets the pointer rest so egui opens the tooltip.
        let mut move_output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640.0, 480.0),
                )),
                events: vec![egui::Event::PointerMoved(pointer)],
                time: Some(0.1),
                ..Default::default()
            },
            |ui| {
                let action = summary(ui, &store, &mut help, true);
                assert!(action.is_none(), "hovering must not trigger an action");
            },
        );
        move_output.textures_delta.clear();

        let mut hover_output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640.0, 480.0),
                )),
                time: Some(2.0),
                ..Default::default()
            },
            |ui| {
                let action = summary(ui, &store, &mut help, true);
                assert!(action.is_none(), "hovering must not trigger an action");
            },
        );
        hover_output.textures_delta.clear();
        let tooltip_painted: Vec<String> = hover_output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            tooltip_painted.iter().any(|t| t.contains("תיקייה")),
            "expected visible Hebrew NoDir tooltip when hovering Manage link, got {tooltip_painted:?}"
        );
    }

    #[test]
    fn saved_settings_problems_translate_static_and_formatted_messages() {
        use crate::connection::{BACKUP, StoreProblem};

        let _guard = crate::i18n::lock_lang_for_test();
        let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
        assert_eq!(
            StoreProblem::InvalidSetting.localized(),
            "אחת מהגדרות החיבור השמורות אינה תקינה, לכן Veil משתמשת בברירות המחדל עד לתיקון ושמירה."
        );
        assert_eq!(
            StoreProblem::Unreadable {
                why: String::from("bad json"),
                file: BACKUP,
            }
            .localized(),
            "לא ניתן היה לקרוא את הגדרות החיבור השמורות (bad json). Veil משתמשת בברירות המחדל. שמירה תשמור את הקובץ הישן בשם connection.json.bak."
        );
        assert_eq!(
            StoreProblem::NoDir.localized(),
            "ל-Veil אין תיקייה לשמירה כאן, לכן הגדרות אלה תקפות להפעלה הנוכחית בלבד."
        );
        assert_eq!(
            StoreProblem::MoveFailed(String::from("permission denied")).localized(),
            "לא ניתן היה להזיז הצידה את קובץ ההגדרות הישן (permission denied), ולכן הוא נשאר כפי שהוא. הגדרות אלה תקפות להפעלה הנוכחית בלבד."
        );
        assert_eq!(
            StoreProblem::SaveFailed(String::from("disk full")).localized(),
            "לא ניתן היה לשמור את ההגדרות (disk full). הן תקפות להפעלה הנוכחית בלבד."
        );
    }
}
