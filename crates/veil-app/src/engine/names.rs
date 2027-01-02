//! Display names and raised hands in a real call: who is called what, whose hand is up, and
//! when to send your own name and hand.
//!
//! Purpose: each member sends its name and hand as sealed `AppMessage::Name` and
//! `AppMessage::Hand` (see `veil_call::app_msg`). [`Names`] keeps what arrived, by device,
//! and names people who have not sent one yet ("Host", or "Guest" and a key prefix).
//! [`Announcer`] decides when to send yours: for a few seconds after each key epoch, new
//! routes, a new link or a change of hand, once a second. A member that moves to the new
//! epoch a moment later than you cannot open a message sealed for it before then, and a link
//! that comes up late missed the first send, so one send is not enough. Each send carries the
//! current hand, so a lowered hand and someone who joins later both end up right.
//!
//! Invariants:
//! - A name is self-chosen and unverified. Who someone is rests on the safety number; the
//!   host badge comes from the invite's host key, never from a name.
//! - Names and hands are kept by device key, so they survive epoch changes.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use veil_call::AppMessage;
use veil_security::PublicId;

use super::short;

/// How long your name is sent again, once a second, after something changes.
pub const ANNOUNCE_FOR: Duration = Duration::from_secs(5);

/// The names other members sent.
#[derive(Default)]
pub struct Names {
    known: HashMap<PublicId, String>,
    hands: HashSet<PublicId>,
}

impl Names {
    /// The name `device` sent, or how to call them until they do.
    pub fn of(&self, device: &PublicId, host: &PublicId) -> String {
        if let Some(name) = self.known.get(device) {
            return name.clone();
        }
        if device == host {
            String::from("Host")
        } else {
            format!("Guest {}", short(device))
        }
    }

    /// Stores a name. Returns `true` if it changed.
    pub fn set(&mut self, device: PublicId, name: String) -> bool {
        self.known.insert(device, name.clone()) != Some(name)
    }

    /// Stores the name a guest knocked with and returns its lobby label: the name with the key
    /// prefix, so two people who chose the same name can be told apart. A key prefix the guest
    /// typed at the end of the name is dropped first, so it cannot pass for the real one when
    /// the row is cut short. That is best effort: other brackets or a full stop get past it, and
    /// the real prefix still comes last. No name: the usual "Guest" label, and any earlier name is
    /// dropped, so a knock never shows a name it did not carry.
    pub fn knocked(&mut self, device: PublicId, name: &str, host: &PublicId) -> String {
        let name = without_key_tail(name);
        if name.is_empty() {
            self.known.remove(&device);
            return self.of(&device, host);
        }
        self.known.insert(device, name.to_owned());
        tagged(name, &device)
    }

    /// Forgets the name of someone who did not get in.
    pub fn forget(&mut self, device: &PublicId) {
        self.known.remove(device);
    }

    /// Whether `device` last said its hand is raised.
    pub fn hand(&self, device: &PublicId) -> bool {
        self.hands.contains(device)
    }

    /// Stores a hand state. Returns `true` if it changed.
    pub fn set_hand(&mut self, device: PublicId, raised: bool) -> bool {
        if raised {
            self.hands.insert(device)
        } else {
            self.hands.remove(&device)
        }
    }
}

/// `name` with the key prefix after it, once: a name that already ends in this device's own
/// prefix stays as it is. The only place that adds a prefix to a name.
fn tagged(name: &str, device: &PublicId) -> String {
    let tag = format!(" ({})", short(device));
    if name.ends_with(&tag) {
        name.to_owned()
    } else {
        format!("{name}{tag}")
    }
}

/// What to show for each person: their name, plus their key prefix when someone else in the
/// call (you included) shows the same name, so no two people ever look alike (audit L4).
/// Names match ignoring case, spacing and a trailing key prefix, so "priya (ab12cd34)" cannot
/// pose as a tagged "Priya".
///
/// shortcut: letters that only look alike (Latin "a", Cyrillic "а") still count as different;
/// add a confusables table if that is ever abused. The safety number stays the real check.
pub fn labels<'a>(
    yours: Option<&str>,
    people: impl IntoIterator<Item = (&'a PublicId, &'a str)>,
) -> HashMap<PublicId, String> {
    let people: Vec<(&PublicId, &str)> = people.into_iter().collect();
    let mut count: HashMap<String, usize> = HashMap::new();
    for name in yours.into_iter().chain(people.iter().map(|(_, n)| *n)) {
        *count.entry(base(name)).or_default() += 1;
    }
    people
        .into_iter()
        .map(|(device, name)| {
            let name = name.trim();
            let label = if count.get(&base(name)).copied().unwrap_or(0) > 1 {
                tagged(name, device)
            } else {
                name.to_string()
            };
            (*device, label)
        })
        .collect()
}

/// `name` without trailing words that look like a key prefix ("aabbccdd", "(aabbccdd)",
/// "· aabbccdd"), and without the separators left in front of them. A name with no such word
/// keeps its punctuation: "Ana-" stays "Ana-".
pub(crate) fn without_key_tail(name: &str) -> &str {
    let mut name = name.trim();
    loop {
        let rest = name.trim_end_matches(is_separator);
        let (head, last) = rest.rsplit_once(char::is_whitespace).unwrap_or(("", rest));
        if looks_like_a_key(last) {
            name = head.trim_end_matches(is_separator);
        } else {
            return name;
        }
    }
}

/// The word [`without_key_tail`] takes off the end of `name` first, if words stand before it.
pub(crate) fn key_tail(name: &str) -> Option<&str> {
    let rest = name.trim().trim_end_matches(is_separator);
    let (_, last) = rest.rsplit_once(char::is_whitespace)?;
    looks_like_a_key(last).then_some(last)
}

fn is_separator(c: char) -> bool {
    c.is_whitespace() || "·-|,:".contains(c)
}

fn looks_like_a_key(word: &str) -> bool {
    let word = word.trim_matches(['(', ')', '[', ']']);
    word.len() == 8 && word.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A name as compared: lower case, single spaces, without a trailing "(8 hex digits)".
fn base(name: &str) -> String {
    let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
    let mut joined = words.join(" ");
    if let Some(open) = joined.rfind(" (") {
        let tail = &joined[open + 2..];
        if tail.len() == 9
            && tail.ends_with(')')
            && tail[..8].bytes().all(|b| b.is_ascii_hexdigit())
        {
            joined.truncate(open);
        }
    }
    joined
}

/// When to send your own name and hand.
pub struct Announcer {
    mine: Option<AppMessage>,
    hand: bool,
    until: Option<Instant>,
    linked: HashSet<PublicId>,
}

impl Announcer {
    /// `None` inside if your name is not a valid name (then nothing is sent).
    pub fn new(your_name: &str) -> Self {
        Self {
            mine: AppMessage::name(your_name).ok(),
            hand: false,
            until: None,
            linked: HashSet::new(),
        }
    }

    /// Something changed (keys, routes): send your name again for a while.
    pub fn restart(&mut self, now: Instant) {
        self.until = Some(now + ANNOUNCE_FOR);
    }

    /// The peers linked now. A new one restarts the sends.
    pub fn links(&mut self, linked: HashSet<PublicId>, now: Instant) {
        if !linked.is_subset(&self.linked) {
            self.restart(now);
        }
        self.linked = linked;
    }

    /// Your hand went up or down: send it, and send it again for a while.
    pub fn set_hand(&mut self, raised: bool, now: Instant) {
        self.hand = raised;
        self.restart(now);
    }

    /// Your name (if it is a valid one) and hand, if they should go out now.
    pub fn due(&self, now: Instant) -> Vec<AppMessage> {
        if !self.until.is_some_and(|until| now < until) {
            return Vec::new();
        }
        self.mine
            .iter()
            .cloned()
            .chain([AppMessage::Hand(self.hand)])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use veil_security::Identity;

    use super::*;

    #[test]
    fn people_are_named_by_what_they_sent_or_by_role() {
        let (host, guest) = (Identity::generate().public(), Identity::generate().public());
        let mut names = Names::default();
        assert_eq!(names.of(&host, &host), "Host");
        assert_eq!(names.of(&guest, &host), format!("Guest {}", short(&guest)));
        assert!(!names.hand(&guest), "a hand starts down");
        assert!(names.set_hand(guest, true));
        assert!(!names.set_hand(guest, true), "the same hand again is no change");
        assert!(names.hand(&guest));
        assert!(names.set_hand(guest, false), "lowering clears it");
        assert!(!names.hand(&guest));
        assert!(names.set(guest, "Priya".into()));
        assert!(
            !names.set(guest, "Priya".into()),
            "the same name again is no change"
        );
        assert_eq!(names.of(&guest, &host), "Priya");
    }

    #[test]
    fn a_shared_name_shows_the_key_prefix() {
        let (a, b, c) = (
            Identity::generate().public(),
            Identity::generate().public(),
            Identity::generate().public(),
        );
        let shown = labels(Some("Jo"), [(&a, "Priya"), (&b, " priya "), (&c, "Sam")]);
        assert_eq!(shown[&a], format!("Priya ({})", short(&a)));
        assert_eq!(shown[&b], format!("priya ({})", short(&b)));
        assert_eq!(shown[&c], "Sam", "a name nobody else has stays as it is");

        let shown = labels(Some("Jo"), [(&a, "JO")]);
        assert_eq!(shown[&a], format!("JO ({})", short(&a)), "nobody looks like you");

        let fake = format!("Priya ({})", short(&a));
        let shown = labels(None, [(&a, "Priya"), (&b, fake.as_str())]);
        assert!(shown[&a].ends_with(&format!("({})", short(&a))));
        assert!(
            shown[&b].ends_with(&format!("({})", short(&b))),
            "a copied prefix does not hide the real one"
        );
    }

    #[test]
    fn a_knock_names_the_lobby_row_until_declined() {
        let (host, guest) = (Identity::generate().public(), Identity::generate().public());
        let mut names = Names::default();
        let tag = format!("({})", short(&guest));
        assert_eq!(names.knocked(guest, "Ana", &host), format!("Ana {tag}"));
        assert_eq!(
            names.of(&guest, &host),
            "Ana",
            "People shows it once let in"
        );
        names.forget(&guest);
        assert_eq!(names.of(&guest, &host), format!("Guest {}", short(&guest)));
        assert_eq!(
            names.knocked(guest, "", &host),
            format!("Guest {}", short(&guest))
        );

        // A typed key prefix is dropped, so it cannot pass for the real one.
        for fake in [
            "Martin · aabbccdd",
            "Martin (AABBCCDD)",
            "Martin aabbccdd [12345678]",
        ] {
            assert_eq!(
                names.knocked(guest, fake, &host),
                format!("Martin {tag}"),
                "{fake}"
            );
        }
        // Punctuation stays when no key prefix follows it.
        for plain in ["Ana-", "Ana:", "Ana ·"] {
            assert_eq!(
                names.knocked(guest, plain, &host),
                format!("{plain} {tag}")
            );
        }
        assert_eq!(
            names.knocked(guest, "aabbccdd", &host),
            format!("Guest {}", short(&guest))
        );
        assert_eq!(
            names.knocked(guest, "Cafe 2024", &host),
            format!("Cafe 2024 {tag}")
        );
    }

    #[test]
    fn your_name_goes_out_for_a_while_after_each_change() {
        let now = Instant::now();
        let mut announcer = Announcer::new(" Jo ");
        assert!(
            announcer.due(now).is_empty(),
            "nothing before the first keys"
        );
        announcer.restart(now);
        let down = vec![AppMessage::Name("Jo".into()), AppMessage::Hand(false)];
        assert_eq!(announcer.due(now), down);
        assert!(announcer.due(now + ANNOUNCE_FOR).is_empty());

        let later = now + ANNOUNCE_FOR * 2;
        let peer = Identity::generate().public();
        announcer.links(HashSet::from([peer]), later);
        assert!(!announcer.due(later).is_empty(), "a new link restarts");
        let quiet = later + ANNOUNCE_FOR;
        announcer.links(HashSet::from([peer]), quiet);
        assert!(announcer.due(quiet).is_empty(), "the same links do not");
        announcer.links(HashSet::new(), quiet);
        assert!(announcer.due(quiet).is_empty(), "nor does a link going away");
    }

    #[test]
    fn your_hand_goes_out_when_it_changes_and_with_each_announcement() {
        let now = Instant::now();
        let mut announcer = Announcer::new("Jo");
        announcer.set_hand(true, now);
        assert!(announcer.due(now).contains(&AppMessage::Hand(true)), "raising sends at once");
        let later = now + ANNOUNCE_FOR * 2;
        assert!(announcer.due(later).is_empty());
        announcer.restart(later);
        assert!(
            announcer.due(later).contains(&AppMessage::Hand(true)),
            "a new epoch (someone joining) sends the raised hand again"
        );
        announcer.set_hand(false, later);
        assert!(announcer.due(later).contains(&AppMessage::Hand(false)), "lowering is sent too");
    }

    #[test]
    fn an_invalid_name_is_never_sent() {
        let now = Instant::now();
        let mut announcer = Announcer::new("   ");
        announcer.restart(now);
        assert_eq!(announcer.due(now), [AppMessage::Hand(false)], "only the hand goes out");
    }
}
