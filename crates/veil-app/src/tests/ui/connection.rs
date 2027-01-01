//! Settings > Connection on the desktop and the phone: editing, saving, setups and the check.

use eframe::egui::{Key, Modifiers, Role, Ui, vec2};

use super::{Folder, Page};
use crate::app::{Screen, VeilApp};
use crate::connection::{DEFAULT_SETUP, Settings};
use crate::parts::layout::{Form as Shape, set_form};
use crate::screens::connection::Form;

const DEFAULT: &str = "Setup, Default · Internet + local";

fn opened(mut page: Page) -> Page {
    page.size.y = 1200.0;
    page.settle();
    page.app.screen = Screen::Connection(Box::new(Form::from_settings(&page.app.connection)));
    page.settle();
    page
}

fn settings() -> Page {
    opened(Page::desktop())
}

/// Connection in the phone layout. `Page::phone` does not draw it: on a phone the app does.
fn phone() -> Page {
    let mut page = Page::desktop();
    set_form(&page.ctx, Shape::Phone);
    page.draw = draw;
    page.size = vec2(390.0, 1200.0);
    page.app.screen = Screen::Connection(Box::new(Form::from_settings(&page.app.connection)));
    page.settle();
    page
}

fn draw(app: &mut VeilApp, ui: &mut Ui) {
    match std::mem::replace(&mut app.screen, Screen::Home) {
        Screen::Connection(mut form) => {
            if crate::screens::connection::show(app, ui, &mut form) {
                app.screen = Screen::Connection(form);
            }
        }
        other => app.screen = other,
    }
}

/// Saves a setup called `name` as the one in use.
fn save(page: &mut Page, name: &str, settings: Settings) {
    let store = &mut page.app.connection;
    assert!(store.save_setup(None, name, settings).is_ok());
    page.app.screen = Screen::Connection(Box::new(Form::from_settings(&page.app.connection)));
    page.settle();
}

#[test]
fn back_leaves_unchanged_settings_alone_and_shows_no_save() {
    for mut page in [settings(), phone()] {
        page.expect_none("Save changes");
        page.click("Settings");
        assert!(matches!(page.app.screen, Screen::Settings));
        assert_eq!(page.app.connection.saved, Settings::default());
    }
}

#[test]
fn a_failed_save_scrolls_to_the_field() {
    let mut page = settings();
    page.click("New setup from Default");
    page.type_text("Office");
    page.click("Call port, Any");
    page.type_text("70000");
    page.click("Call port, 70000");
    page.size = vec2(500.0, 420.0);
    page.settle();
    let row = |page: &Page| page.node("Call port, 70000").and_then(|node| node.bounds());
    assert!(row(&page).is_some_and(|row| row.y0 > 420.0), "below the fold");
    page.click("Save changes");
    page.settle();
    assert!(row(&page).is_some_and(|row| row.y0 > 0.0 && row.y1 < 420.0));
}

#[test]
fn from_home_the_way_back_is_home() {
    let mut page = settings();
    page.app.screen = Screen::Connection(Box::new(Form::new(&page.app.connection)));
    page.settle();
    page.click("Home");
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn cancel_throws_an_edit_away() {
    for mut page in [settings(), phone()] {
        let local = if page.size.x < 400.0 {
            "Local only, Use the same Wi-Fi or hotspot. No internet helpers."
        } else {
            "Local only"
        };
        page.click(local);
        page.expect("Unsaved changes");
        page.expect("Save changes");
        page.click("Cancel");
        assert!(!page.app.connection.saved.local_only);
        assert!(matches!(page.app.screen, Screen::Settings));
    }
}

#[test]
fn local_only_is_saved_and_allows_nearby_discovery() {
    let folder = Folder::new("local-only");
    let mut page = opened(Page::desktop_in(&folder));
    assert!(page.is_disabled("Discoverable nearby, Turn on Local only first."));
    page.click("Local only");
    assert!(!page.is_disabled("Discoverable nearby"));
    assert!(page.is_disabled("Open a port on my router, Router opening is ignored in Local only."));
    page.expect("Internet fields are inactive in Local only.");
    page.click("Save changes");
    page.expect("Saved. Used from your next call.");
    page.expect_none("Save changes");
    assert!(page.app.connection.saved.local_only);
    let again = Page::desktop_in(&folder);
    assert!(
        again.app.connection.saved.local_only,
        "kept for the next run"
    );
}

#[test]
fn local_only_and_a_hidden_address_cannot_both_be_saved() {
    let mut page = settings();
    page.click("Local only");
    page.click("Hide my address, When you join, not when you host. Uses a relay, slightly slower.");
    page.expect("Choose either Local only or Hide my address.");
    page.click("Save changes");
    page.expect("Changes not saved");
    assert_eq!(page.app.connection.saved, Settings::default());
}

#[test]
fn hovering_a_choice_explains_it() {
    let mut page = settings();
    page.hover("Hide my address, When you join, not when you host. Uses a relay, slightly slower.");
    page.expect("so the others never learn your IP address");
}

#[test]
fn default_is_locked_and_starts_a_new_setup() {
    let mut page = settings();
    page.expect("Default always uses no outside servers.");
    page.click("Call port, Any");
    page.expect_none("A fixed UDP port for hosting.");
    page.click("New setup from Default");
    page.expect("Unsaved changes");
    page.type_text("Office");
    page.click("Call port, Any");
    page.type_text("70000");
    page.click("Save changes");
    page.expect("Changes not saved. Fix the highlighted fields.");
    page.expect("A fixed UDP port for hosting.");
    assert_eq!(page.app.connection.setups().len(), 1);
    // What is wrong stays in sight, whether its row is clicked or Enter is pressed in it.
    page.click("Call port, 70000");
    page.expect("A fixed UDP port for hosting.");
    page.press(Modifiers::NONE, Key::Enter);
    page.expect("A fixed UDP port for hosting.");
}

#[test]
fn a_new_setup_is_kept_loaded_and_removed() {
    let mut page = settings();
    page.click(DEFAULT);
    page.click("New setup");
    page.type_text("Office");
    page.click("Save changes");
    let store = &page.app.connection;
    assert_eq!(store.active_name(), "Office");
    assert_eq!(store.setups().len(), 2);
    page.click("Setup, Office · Internet + local");
    assert!(
        page.is_disabled("Remove setup, Switch to another setup before removing this one."),
        "the active one stays"
    );
    page.press(Modifiers::NONE, Key::Escape);

    assert!(page.app.connection.activate(DEFAULT_SETUP).is_ok());
    page.app.screen = Screen::Connection(Box::new(Form::from_settings(&page.app.connection)));
    page.settle();
    page.click(DEFAULT);
    page.expect_none("Remove setup");
    page.click("Office, Internet + local");
    page.click("Setup, Office · Internet + local");
    page.click("Remove setup");
    page.expect("Remove this setup?");
    let (keep, gone) = (page.rect("Keep setup"), page.rect("Remove"));
    assert!(gone.top() >= keep.bottom(), "the red choice is under the button");
    page.click("Keep setup");
    assert_eq!(page.app.connection.setups().len(), 2);
    page.click("Setup, Office · Internet + local");
    page.click("Remove setup");
    page.click("Remove");
    assert_eq!(page.app.connection.setups().len(), 1);
    assert_eq!(page.app.connection.active_id(), DEFAULT_SETUP);
}

#[test]
fn an_edit_is_saved_or_discarded_before_another_setup_loads() {
    let mut page = settings();
    save(&mut page, "Office", Settings::default());
    page.click("Local only");
    page.click("Setup, Office · Internet + local");
    page.expect("Save or discard edits before loading another setup.");
    assert!(page.is_disabled("Default, Internet + local"));
    assert!(page.is_disabled("New setup"));
    page.click("Setup, Office · Internet + local");
    page.click("Discard edits");
    page.expect_none("Unsaved changes");
    assert!(!page.is_on("Local only"));
}

#[test]
fn a_server_row_shows_its_address_and_never_its_key() {
    let mut page = settings();
    let key = "k".repeat(52);
    let rendezvous = format!("{key}@relay.example.org:7700");
    let draft = Settings {
        rendezvous,
        ..Settings::default()
    };
    let store = &mut page.app.connection;
    let _ = store.save_setup(None, "Office", draft);
    page.app.connection.saved.rendezvous = format!("{key}@relay.example.org:7700");
    page.app.screen = Screen::Connection(Box::new(Form::from_settings(&page.app.connection)));
    page.settle();
    page.expect("relay.example.org:7700");
    page.expect_none(&key);
}

#[test]
fn the_check_has_a_page_of_its_own_and_waits_to_be_asked() {
    for mut page in [settings(), phone()] {
        page.click("Connection check");
        page.expect("Tests your saved settings.");
        page.expect("Test these settings");
        page.expect_none("Checking…");
        page.click("Connection");
        page.centre("Connection check");
    }
}

#[test]
fn saved_local_only_blocks_an_internet_test_until_another_choice_is_saved() {
    let mut page = settings();
    let local = Settings {
        local_only: true,
        ..Settings::default()
    };
    save(&mut page, "Office", local);
    page.click("Local only");
    page.click("Connection check");
    page.expect("Save changes first to allow internet tests.");
    assert!(page.is_disabled("Test these settings"));
}

#[test]
fn long_names_narrow_windows_and_large_text_stay_inside() {
    let long = "The quite remarkably long office name xx";
    for shape in [Shape::Desktop, Shape::Phone] {
            let mut page = phone();
            set_form(&page.ctx, shape);
            page.size = vec2(360.0, 1600.0);
            save(&mut page, long, Settings::default());
            page.ctx.all_styles_mut(|style| {
                for font in style.text_styles.values_mut() {
                    font.size *= 1.5;
                }
            });
            page.settle();
            // The letters in a field run on past its edge, where they are not drawn.
            let nodes = page.nodes.iter();
            for node in nodes.filter(|node| node.role() != Role::TextRun) {
                let Some(bounds) = node.bounds() else {
                    continue;
                };
                let name = super::name_of(node);
                assert!(
                    bounds.x0 >= -0.5 && bounds.x1 <= 360.5,
                    "{name:?} at {bounds:?}"
                );
            }
    }
}

#[test]
fn every_phone_row_is_tall_enough() {
    let mut page = phone();
    page.click("Connection check");
    page.click("Connection");
    for name in ["Connection check", "New setup from Default"] {
        let bounds = page.node(name).and_then(|node| node.bounds());
        assert!(bounds.is_some_and(|b| b.y1 - b.y0 >= 44.0), "{name}");
    }
}

#[test]
fn a_save_that_did_not_reach_the_disk_can_be_tried_again() {
    let folder = Folder::new("save-again");
    for shape in [Shape::Desktop, Shape::Phone] {
        let mut page = opened(Page::desktop_in(&folder));
        set_form(&page.ctx, shape);
        page.app.connection.problem = Some("The disk is full.".into());
        page.settle();
        page.expect("The disk is full.");
        page.expect_none("Unsaved changes");
        page.expect_none("Discard edits");
        page.click("Save changes");
        assert!(page.app.connection.problem.is_none());
        page.expect_none("Save changes");
    }
}

#[test]
fn androids_back_goes_up_one_page_at_a_time_and_keeps_the_edit() {
    let mut page = phone();
    page.click("Local only, Use the same Wi-Fi or hotspot. No internet helpers.");
    page.click("Connection check");
    page.expect("Test these settings");
    crate::screens::connection::back(&mut page.app);
    page.settle();
    page.expect("Unsaved changes");
    crate::screens::connection::back(&mut page.app);
    assert!(matches!(page.app.screen, Screen::Settings));

    page.app.screen = Screen::Connection(Box::new(Form::new(&page.app.connection)));
    crate::screens::connection::back(&mut page.app);
    assert!(matches!(page.app.screen, Screen::Home));
}

#[test]
fn tab_goes_down_the_page_before_it_reaches_save() {
    let mut page = settings();
    page.click("Local only");
    let mut order = Vec::new();
    for _ in 0..30 {
        page.press(Modifiers::NONE, Key::Tab);
        order.extend(page.focused());
    }
    let at = |name: &str| order.iter().position(|one| one == name);
    let (back, check, save) = (at("Cancel"), at("Connection check"), at("Save changes"));
    assert!(back.is_some() && back < check && check < save, "{order:?}");
}

#[test]
fn the_keyboard_brings_up_the_help_too() {
    let mut page = settings();
    let help = "reach everyone through the call's relay";
    page.expect_none(help);
    for _ in 0..30 {
        page.press(Modifiers::NONE, Key::Tab);
        let on = page.focused().is_some_and(|name| name.starts_with("Hide my address"));
        if on {
            page.expect(help);
            return;
        }
        page.expect_none(help);
    }
    panic!("Tab never reached Hide my address");
}
