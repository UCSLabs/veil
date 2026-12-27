use super::*;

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
    assert_eq!(server_status(&store, &config), "Not checked");
    store.checked = Some(crate::connection::Checked {
        config: config.clone(),
        at: std::time::Instant::now(),
        servers_reachable: Some(true),
    });
    assert_eq!(server_status(&store, &config), "Reachable");
    let changed = crate::engine::plan::NetConfig {
        port: 7710,
        ..config.clone()
    };
    assert_eq!(server_status(&store, &changed), "Not checked");
    store.checked.as_mut().expect("report").at -= std::time::Duration::from_secs(301);
    assert_eq!(server_status(&store, &config), "Not checked");
}

#[test]
fn the_chip_says_what_is_saved_and_no_more() {
    let _guard = crate::i18n::lock_lang_for_test();
    let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
    let mut store = Store::open(None);
    let found = summary(&store);
    assert_eq!(found.label, "Default · Internet + local");
    assert_eq!(found.meaning, Meaning::Good);
    assert!(found.hint.contains("Hosting: Not verified"), "{found:?}");
    store.saved.local_only = true;
    assert_eq!(summary(&store).label, "Default · Local only");
}

#[test]
fn the_chip_warns_that_others_may_see_your_address_until_it_is_hidden() {
    let _guard = crate::i18n::lock_lang_for_test();
    let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
    let mut store = Store::open(None);
    let warning = "Other participants may see your IP address.";
    assert!(summary(&store).hint.contains(warning));
    store.saved.hide_address = true;
    let found = summary(&store);
    assert!(found.hint.contains("Address hidden"), "{found:?}");
    assert!(!found.hint.contains(warning), "{found:?}");
}

#[test]
fn trouble_is_said_in_words_and_explained() {
    let _guard = crate::i18n::lock_lang_for_test();
    let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
    let mut store = Store::open(None);
    store.problem = Some(crate::connection::StoreProblem::NoDir);
    let found = summary(&store);
    assert_eq!(found.label, "Default · Internet + local · Check settings");
    assert_eq!(found.meaning, Meaning::Warn);
    assert_eq!(
        found.hint,
        crate::connection::StoreProblem::NoDir.localized()
    );
}

#[test]
fn a_setup_is_described_by_what_matters_most() {
    let own = Settings {
        rendezvous: String::from("somewhere"),
        ..Settings::default()
    };
    assert_eq!(kind_of(&own), "Own servers");
    let local = Settings {
        local_only: true,
        ..own
    };
    assert_eq!(kind_of(&local), "Local only");
    let mut default = Setup {
        id: DEFAULT_SETUP,
        name: String::from("Default"),
        settings: Settings::default(),
    };
    assert_eq!(row_value(&default), "Always here");
    default.settings.local_only = true;
    assert_eq!(row_value(&default), "Local only");
}

#[cfg(windows)]
#[test]
fn a_setups_name_is_never_translated() {
    use crate::parts::layout::Form;
    use crate::parts::testing::{Bench, named};

    let mut store = Store::open(None);
    // "Calls" is a word Veil translates.
    store
        .save_setup(None, "Calls", Settings::default())
        .expect("save a setup named Calls");
    let mut bench = Bench::new(Form::Phone, true);
    let found = bench.nodes(|ui| {
        assert!(sheet(ui, &store).1.is_none(), "drawing must not act");
    });
    let kind = tr("Internet + local");
    assert!(
        found
            .iter()
            .any(|node| node.name == format!("Calls, {kind}")),
        "{found:#?}"
    );
    // With no folder to save in, the way to the settings says so instead.
    named(&found, "Review connection settings");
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
