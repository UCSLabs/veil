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
    let mut store = Store::open(None);
    store.problem = Some(String::from("Nothing was saved."));
    let found = summary(&store);
    assert_eq!(found.label, "Check settings · Default · Internet + local");
    assert_eq!(found.meaning, Meaning::Warn);
    assert!(found.hint.starts_with("Nothing was saved.\n"), "{found:?}");
    // Trouble does not take the warning about your address away.
    assert!(found.hint.contains(ADDRESS_SEEN), "{found:?}");
    store.saved.hide_address = true;
    assert!(!summary(&store).hint.contains(ADDRESS_SEEN));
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
