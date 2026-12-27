//! Draws the Connection page: the desktop form beside its help, and the phone's page.

use super::fields::{HIDE_HELP, Help, LOCAL_HELP, NEARBY_HELP, field_input};
use super::*;
use crate::app::VeilApp;
use crate::connection::MAX_FIELD;
use crate::theme::{self, FORM_CONTROL_WIDTH, HELP_WIDTH, MUTED, PAGE_COLUMN_GAP};
use crate::widgets::{HelpState, Tone, card, pill, toggle_row};
use eframe::egui::{self, Align, Layout, TextEdit};

pub(super) const CONNECTION_FORM_WIDTH: f32 = 560.0;

/// Draws the screen. Returns false when the user goes back to Home.
pub fn show(app: &mut VeilApp, ui: &mut egui::Ui, form: &mut Form) -> bool {
    form.check
        .refresh(&form.draft, app.connection.saved.local_only);
    if let Some(snapshot) = form.check.snapshot() {
        app.diagnostics.check = Some(snapshot);
    }
    if cfg!(target_os = "android") {
        return mobile_show(app, ui, form);
    }
    let mut stay = true;
    let mut help = HelpState::default();
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::PAGE).inner_margin(24))
        .show(ui, |ui| {
            let height_key = ui.make_persistent_id("connection-content-height");
            let last_height: f32 = ui.ctx().data(|d| d.get_temp(height_key)).unwrap_or(0.0);
            let top = ((ui.available_height() - last_height) * 0.5).max(0.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(top);
                let show_help =
                    ui.available_width() >= CONNECTION_FORM_WIDTH + PAGE_COLUMN_GAP + HELP_WIDTH;
                let width = ui.available_width().min(if show_help {
                    CONNECTION_FORM_WIDTH + PAGE_COLUMN_GAP + HELP_WIDTH
                } else {
                    CONNECTION_FORM_WIDTH
                });
                let content = ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width, 0.0),
                        Layout::top_down(Align::Center),
                        |ui| {
                            crate::i18n::ui_label(ui, crate::i18n::tr("Connection"), |rt| {
                                rt.font(theme::bold(28.0))
                            });
                            ui.add_space(20.0);
                            let mut helper_rect = None;
                            if show_help {
                                crate::i18n::row(ui, Align::TOP, |ui| {
                                    ui.spacing_mut().item_spacing.x = PAGE_COLUMN_GAP;
                                    let settings = ui.allocate_ui_with_layout(
                                        egui::vec2(CONNECTION_FORM_WIDTH, 0.0),
                                        Layout::top_down(Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = theme::GAP;
                                            settings(
                                                ui,
                                                form,
                                                CONNECTION_FORM_WIDTH,
                                                &mut help,
                                                false,
                                                &mut app.connection,
                                            )
                                        },
                                    );
                                    helper_rect = Some(
                                        ui.allocate_exact_size(
                                            egui::vec2(HELP_WIDTH, settings.inner.rect.height()),
                                            egui::Sense::hover(),
                                        )
                                        .0,
                                    );
                                });
                            } else {
                                settings(ui, form, width, &mut help, true, &mut app.connection);
                            }
                            form.check
                                .refresh(&form.draft, app.connection.saved.local_only);
                            if !show_help {
                                ui.add_space(8.0);
                                let hdr_lbl = crate::i18n::tr("Connection check");
                                let hdr = egui::CollapsingHeader::new(crate::i18n::display_button(
                                    ui, hdr_lbl,
                                ))
                                .show(ui, |ui| {
                                    check_controls(ui, form, app.connection.saved.local_only);
                                });
                                crate::i18n::set_button_name(
                                    ui,
                                    &hdr.header_response,
                                    hdr.openness > 0.5,
                                    hdr_lbl,
                                );
                            }
                            ui.add_space(16.0);
                            let actions_width = (FORM_CONTROL_WIDTH * 2.0 + theme::GAP).min(width);
                            ui.allocate_ui_with_layout(
                                egui::vec2(actions_width, 40.0),
                                crate::i18n::row_layout(Align::Center),
                                |ui| {
                                    let button_width = (actions_width - theme::GAP) / 2.0;
                                    let dirty = form.dirty();
                                    let back = pill(
                                        ui,
                                        None,
                                        crate::i18n::tr(if dirty { "Cancel" } else { "Back" }),
                                        Tone::Quiet,
                                        button_width,
                                    );
                                    help.track(
                                        &back,
                                        if dirty { Help::Cancel } else { Help::Back },
                                    );
                                    if !show_help {
                                        crate::i18n::hover_text(
                                            back.clone(),
                                            if dirty { Help::Cancel } else { Help::Back }.text().1,
                                        );
                                    }
                                    if back.clicked() {
                                        stay = false;
                                    }
                                    let can_save = dirty || app.connection.problem.is_some();
                                    let save = ui
                                        .add_enabled_ui(can_save, |ui| {
                                            pill(
                                                ui,
                                                None,
                                                crate::i18n::tr("Save changes"),
                                                Tone::Primary,
                                                button_width,
                                            )
                                        })
                                        .inner;
                                    help.track(&save, Help::Save);
                                    if !show_help {
                                        crate::i18n::disabled_hover_text(
                                            crate::i18n::hover_text(
                                                save.clone(),
                                                Help::Save.text().1,
                                            ),
                                            Help::Save.text().1,
                                        );
                                    }
                                    if save.clicked() && form.save(&mut app.connection) {
                                        app.updates.set_network_allowed(!form.draft.local_only);
                                        app.data_use.set(app.connection.saved.data_use);
                                    }
                                },
                            );
                            if let Some(problem) = &form.save_error {
                                crate::i18n::ui_label(ui, &problem.localized(), |rt| {
                                    rt.small().color(theme::DANGER_TEXT)
                                });
                            } else if form.dirty() {
                                crate::i18n::ui_label(
                                    ui,
                                    crate::i18n::tr("Unsaved changes"),
                                    |rt| rt.small().color(MUTED),
                                );
                            }
                            if form.saved && app.connection.problem.is_none() {
                                crate::i18n::ui_label(
                                    ui,
                                    crate::i18n::tr("Saved. Used from your next call."),
                                    |rt| rt.small().color(MUTED),
                                );
                            }
                            if let Some(problem) = &app.connection.problem {
                                let translated = problem.localized();
                                crate::i18n::ui_label(ui, &translated, |rt| {
                                    rt.small().color(theme::WARN)
                                });
                            }
                            if let Some(rect) = helper_rect {
                                let mut helper = ui.new_child(
                                    egui::UiBuilder::new()
                                        .id_salt("connection-helper")
                                        .max_rect(rect)
                                        .layout(Layout::top_down(Align::Center)),
                                );
                                connection_helper(
                                    &mut helper,
                                    form,
                                    help.active(),
                                    rect.height(),
                                    app.connection.saved.local_only,
                                );
                            }
                            if let Some(report) = form.check.report()
                                && app
                                    .connection
                                    .summary_config()
                                    .is_ok_and(|config| report.config == config)
                            {
                                app.connection.checked = Some(report);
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
    if form.results_open && !app.diagnostics.open {
        let ctx = ui.ctx().clone();
        let width = crate::screens::dialog::width(ctx.content_rect().width(), 420.0);
        let mut report = false;
        let rows = &form.check.result;
        form.results_open = crate::screens::dialog::show(
            &ctx,
            "check-results",
            crate::i18n::tr("Check results"),
            width,
            |ui| {
                if let Some(rows) = rows {
                    for row in rows {
                        let colour = match row.outcome {
                            check::Outcome::Passed => theme::SPEAKING,
                            check::Outcome::Failed => theme::DANGER_TEXT,
                            check::Outcome::Note => MUTED,
                        };
                        crate::i18n::ui_label(ui, crate::i18n::tr(row.label), |rt| {
                            rt.font(theme::bold(14.0))
                        });
                        crate::i18n::ui_label(ui, &row.detail(), |rt| rt.color(colour));
                        ui.add_space(4.0);
                    }
                } else {
                    crate::i18n::ui_label(ui, crate::i18n::tr("No results yet"), |rt| {
                        rt.color(MUTED)
                    });
                }
                let icon = Some(crate::icons::Icon::Info);
                report = crate::i18n::hover_text(
                    pill(
                        ui,
                        icon,
                        crate::i18n::tr("Connection report"),
                        Tone::Quiet,
                        width,
                    ),
                    crate::i18n::tr(
                        "Review this check's evidence before copying a redacted report.",
                    ),
                )
                .clicked();
            },
        );
        if report {
            app.diagnostics.open_check();
        }
    }
    stay
}

fn mobile_show(app: &mut VeilApp, ui: &mut egui::Ui, form: &mut Form) -> bool {
    use crate::mobile::{self, widgets as w};
    let (back, _) = mobile::app_bar(
        ui,
        "mobile-connection-bar",
        crate::i18n::tr("Connection"),
        true,
        false,
    );
    if back {
        app.go_home();
        return false;
    }
    egui::Panel::bottom("mobile-save-settings")
        .frame(
            egui::Frame::new()
                .fill(theme::PAGE)
                .inner_margin(egui::Margin::symmetric(20, 12)),
        )
        .show(ui, |ui| {
            if let Some(error) = &form.save_error {
                w::label(ui, error.localized(), 13.0, false, theme::WARN);
            }
            if form.saved && !form.dirty() {
                w::label(
                    ui,
                    crate::i18n::tr("Saved for your next call"),
                    13.0,
                    false,
                    theme::SPEAKING,
                );
            }
            if ui
                .add_enabled_ui(form.dirty(), |ui| {
                    mobile::action(ui, None, crate::i18n::tr("Save changes"), Tone::Primary)
                })
                .inner
            {
                form.save(&mut app.connection);
            }
        });
    mobile::page(ui, "mobile-connection", |ui| {
        w::label(
            ui,
            crate::i18n::tr("Choose how your next call connects."),
            16.0,
            false,
            MUTED,
        );
        if mobile::action(
            ui,
            None,
            crate::i18n::tr(if form.check.running() {
                "Checking…"
            } else {
                "Test these settings"
            }),
            Tone::Quiet,
        ) && !form.check.running()
            && let Err(problems) = form.check.start(
                &form.draft,
                app.connection.saved.local_only,
                ui.ctx().clone(),
            )
        {
            form.problems = problems;
        }
        if form.check.result.is_some()
            && mobile::action(
                ui,
                None,
                crate::i18n::tr("Preview connection report"),
                Tone::Quiet,
            )
        {
            app.diagnostics.open_check();
        }
        ui.add_space(20.0);
        w::label(
            ui,
            crate::i18n::tr("Local network"),
            20.0,
            true,
            theme::TEXT,
        );
        mobile::setting(
            ui,
            &mut form.draft.local_only,
            crate::i18n::tr("Local only"),
            crate::i18n::tr("Use the same Wi-Fi or hotspot. No internet helpers."),
        );
        ui.add_enabled_ui(form.draft.local_only, |ui| {
            mobile::setting(
                ui,
                &mut form.draft.nearby_discovery,
                crate::i18n::tr("Nearby discovery"),
                crate::i18n::tr("Let others find your call while you host."),
            );
        });
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(12.0);
        w::label(ui, crate::i18n::tr("Privacy"), 20.0, true, theme::TEXT);
        mobile::setting(
            ui,
            &mut form.draft.hide_address,
            crate::i18n::tr("Hide my address"),
            crate::i18n::tr("Use a relay when joining. Turn off Local only first."),
        );
        ui.add_space(16.0);
        let id = ui.scope_id().with("mobile-advanced-connection");
        let mut expanded = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(id))
            .unwrap_or(false);
        if mobile::action(
            ui,
            None,
            crate::i18n::tr(if expanded {
                "Hide servers and ports"
            } else {
                "Servers and ports"
            }),
            Tone::Quiet,
        ) {
            expanded = !expanded;
            ui.ctx().data_mut(|data| data.insert_temp(id, expanded));
        }
        // Always reveal invalid fields so a save error can be repaired.
        if expanded || !form.problems.is_empty() {
            ui.add_space(8.0);
            w::label(
                ui,
                crate::i18n::tr("Optional. Leave blank to use the defaults."),
                13.0,
                false,
                MUTED,
            );
            for (field, label) in [
                (Field::Rendezvous, "Rendezvous / relay"),
                (Field::Forwarder, "Forwarder"),
                (Field::Advertise, "Advertised addresses"),
                (Field::Port, "Call port"),
            ] {
                w::label(ui, crate::i18n::tr(label), 13.0, true, MUTED);
                ui.add_enabled_ui(!form.draft.local_only, |ui| {
                    ui.add_sized(
                        [ui.available_width(), 48.0],
                        TextEdit::singleline(form.draft.field_mut(field)).char_limit(MAX_FIELD),
                    );
                });
                for (_, why) in form.problems.iter().filter(|(f, _)| *f == field) {
                    w::label(ui, crate::i18n::tr(why), 13.0, false, theme::WARN);
                }
                ui.add_space(8.0);
            }
            ui.add_enabled_ui(!form.draft.local_only, |ui| {
                mobile::setting(
                    ui,
                    &mut form.draft.open_port,
                    crate::i18n::tr("Open hosting ports"),
                    crate::i18n::tr("Ask your router to make this device reachable."),
                );
            });
        }
    });
    true
}

pub(super) fn connection_helper(
    ui: &mut egui::Ui,
    form: &mut Form,
    help: Help,
    height: f32,
    saved_local: bool,
) -> egui::Response {
    card()
        .show(ui, |ui| {
            ui.set_width(HELP_WIDTH - 42.0);
            ui.set_min_height((height - 42.0).max(0.0));
            let (title, detail) = help.text();
            crate::i18n::ui_label(ui, title, |rt| rt.font(theme::bold(20.0)));
            ui.add_space(8.0);
            crate::i18n::rich_label(ui, detail, egui::FontId::proportional(14.0), MUTED);
            // Leave a deliberate gap between contextual guidance and the check tool.
            let check_height = if form.check.result.is_some() {
                210.0
            } else {
                166.0
            };
            let remaining =
                (ui.max_rect().bottom() - ui.cursor().top() - check_height - 28.0).max(8.0);
            ui.add_space(remaining);
            ui.separator();
            ui.add_space(8.0);
            check_controls(ui, form, saved_local);
        })
        .response
}

fn check_controls(ui: &mut egui::Ui, form: &mut Form, saved_local: bool) {
    crate::i18n::ui_label(ui, crate::i18n::tr("Connection check"), |rt| {
        rt.font(theme::bold(16.0))
    });
    ui.add_space(8.0);
    let running = form.check.running();
    let label = crate::i18n::tr(if running {
        "Cancel check"
    } else {
        "Test these settings"
    });
    let save_mode_first = saved_local && !form.draft.local_only;
    let scope = crate::i18n::tr(if save_mode_first {
        "Save changes first to allow internet tests."
    } else if form.dirty() {
        "Tests this draft without saving it."
    } else {
        "Tests your saved settings."
    });
    crate::i18n::ui_label(ui, scope, |rt| {
        rt.small()
            .color(if save_mode_first { theme::WARN } else { MUTED })
    });
    let button = ui
        .add_enabled_ui(!save_mode_first || running, |ui| {
            pill(
                ui,
                Some(crate::icons::Icon::Signal),
                label,
                Tone::Quiet,
                ui.available_width().min(FORM_CONTROL_WIDTH),
            )
        })
        .inner;
    if button.clicked() {
        if running {
            form.check.clear();
        } else if let Err(problems) = form.check.start(&form.draft, saved_local, ui.ctx().clone()) {
            form.problems = problems;
        }
    }
    if form.check.running() {
        crate::i18n::ui_label(ui, crate::i18n::tr("Checking…"), |rt| {
            rt.small().color(MUTED)
        });
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    if let Some(rows) = &form.check.result {
        let failed = rows
            .iter()
            .filter(|row| row.outcome == check::Outcome::Failed)
            .count();
        let (summary, colour) = if failed > 0 {
            (
                crate::i18n::plural("{n} issue found|{n} issues found", failed),
                theme::DANGER_TEXT,
            )
        } else {
            (
                crate::i18n::tr("Checks complete").to_owned(),
                theme::SPEAKING,
            )
        };
        crate::i18n::ui_label(ui, &summary, |rt| rt.small().color(colour));
        let view_lbl = crate::i18n::tr("View results");
        let view_btn = ui.add(
            egui::Button::new(crate::i18n::rich_widget(ui, view_lbl, |rt| {
                rt.color(theme::LINK)
            }))
            .frame(false),
        );
        crate::i18n::set_button_name(ui, &view_btn, false, view_lbl);
        if view_btn.clicked() {
            form.results_open = true;
        }
    }
    ui.add_space(8.0);
    crate::i18n::ui_label(
        ui,
        crate::i18n::tr("Incoming calls still need a second-device test."),
        |rt| rt.small().color(MUTED),
    );
}

pub(super) fn settings(
    ui: &mut egui::Ui,
    form: &mut Form,
    width: f32,
    help: &mut HelpState<Help>,
    show_tooltips: bool,
    store: &mut Store,
) -> egui::Response {
    let before = form.draft.clone();
    let overridden = Settings::overridden(|name| std::env::var(name).ok());
    let response = card()
        .show(ui, |ui| {
            ui.set_width((width - 42.0).max(0.0));
            if !show_tooltips {
                ui.set_min_height(378.0);
            }
            setups::controls(ui, form, store, help, show_tooltips);
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.columns(2, |columns| {
                    let (left, right) = columns.split_at_mut(1);
                    let (local_col, nearby_col) = if crate::i18n::is_rtl() {
                        (&mut right[0], &mut left[0])
                    } else {
                        (&mut left[0], &mut right[0])
                    };
                    let local = toggle_row(
                        local_col,
                        &mut form.draft.local_only,
                        crate::i18n::tr("Local only"),
                        "",
                    );
                    help.track(&local, Help::LocalOnly);
                    let nearby = nearby_col
                        .add_enabled_ui(form.draft.local_only, |ui| {
                            toggle_row(
                                ui,
                                &mut form.draft.nearby_discovery,
                                crate::i18n::tr("Discoverable nearby"),
                                "",
                            )
                        })
                        .inner;
                    help.track(&nearby, Help::Nearby);
                    if show_tooltips {
                        crate::i18n::hover_text(local, crate::i18n::tr(LOCAL_HELP));
                        let nearby = crate::i18n::hover_text(nearby, crate::i18n::tr(NEARBY_HELP));
                        crate::i18n::disabled_hover_text(
                            nearby,
                            crate::i18n::tr("Turn on Local only first."),
                        );
                    }
                });
            });
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                ui.columns(2, |columns| {
                    let (left, right) = columns.split_at_mut(1);
                    let (hosting_col, joining_col) = if crate::i18n::is_rtl() {
                        (&mut right[0], &mut left[0])
                    } else {
                        (&mut left[0], &mut right[0])
                    };
                    let router = hosting_col
                        .with_layout(Layout::top_down(Align::Center), |ui| {
                            crate::i18n::ui_label(ui, crate::i18n::tr("When hosting"), |rt| {
                                rt.small().color(MUTED)
                            });
                            ui.add_enabled_ui(!form.draft.local_only, |ui| {
                                toggle_row(
                                    ui,
                                    &mut form.draft.open_port,
                                    crate::i18n::tr("Open a port on my router"),
                                    "",
                                )
                            })
                            .inner
                        })
                        .inner;
                    help.track(&router, Help::Router);
                    if router.changed() {
                        form.draft.asked_open_port = true;
                    }
                    let hide = joining_col
                        .with_layout(Layout::top_down(Align::Center), |ui| {
                            crate::i18n::ui_label(ui, crate::i18n::tr("When joining"), |rt| {
                                rt.small().color(MUTED)
                            });
                            toggle_row(
                                ui,
                                &mut form.draft.hide_address,
                                crate::i18n::tr("Hide my address"),
                                "",
                            )
                        })
                        .inner;
                    help.track(&hide, Help::Hide);
                    if show_tooltips {
                        let router = crate::i18n::hover_text(router, crate::i18n::tr(ROUTER_HELP));
                        crate::i18n::disabled_hover_text(
                            router,
                            crate::i18n::tr("Router opening is ignored in Local only."),
                        );
                        crate::i18n::hover_text(hide, crate::i18n::tr(HIDE_HELP));
                    }
                });
            });
            if form.draft.local_only && form.draft.hide_address {
                crate::i18n::ui_label(
                    ui,
                    crate::i18n::tr(
                        "Choose either Local only or Hide my address. Local only has no relay.",
                    ),
                    |rt| rt.small().color(theme::DANGER_TEXT),
                );
            }
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);
            if form.draft.local_only && !form.draft.hide_address {
                crate::i18n::ui_label(
                    ui,
                    crate::i18n::tr(
                        "Internet fields are inactive in Local only. Your values are kept.",
                    ),
                    |rt| rt.small().color(MUTED),
                );
            }
            ui.add_space(8.0);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = 24.0;
                for pair in Field::ALL.chunks(2) {
                    ui.columns(2, |columns| {
                        for (column, field) in columns.iter_mut().zip(pair) {
                            column.with_layout(Layout::top_down(Align::Center), |ui| {
                                ui.add_enabled_ui(
                                    !form.draft.local_only || *field == Field::Port,
                                    |ui| {
                                        field_input(
                                            ui,
                                            form,
                                            *field,
                                            &overridden,
                                            help,
                                            show_tooltips,
                                        );
                                    },
                                );
                            });
                        }
                    });
                    ui.add_space(12.0);
                }
            });
        })
        .response;
    if form.draft != before {
        form.saved = false;
        form.save_error = None;
    }
    response
}
