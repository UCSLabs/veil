use std::time::Instant;

use super::*;

fn call(expires: u64, until_end: bool) -> Call {
    let mut call = Call::live("Call".into(), "Host", true, Instant::now());
    call.invite_expires = expires;
    call.invite_until_end = until_end;
    call
}

#[test]
fn the_time_left_rounds_up_to_whole_minutes() {
    assert_eq!(
        lifetime_text(&call(4_600, false), 1_000),
        "One person · expires in 60 min"
    );
    assert_eq!(
        lifetime_text(&call(4_600, false), 4_479),
        "One person · expires in 3 min"
    );
    assert_eq!(
        lifetime_text(&call(4_600, false), 4_560),
        "One person · expires in under a minute"
    );
    assert_eq!(
        lifetime_text(&call(4_600, false), 9_999),
        "One person · expires in under a minute",
        "a replacement is on its way"
    );
}

#[test]
fn until_the_call_ends_shows_no_countdown() {
    assert_eq!(
        lifetime_text(&call(9_999_999, true), 1_000),
        "One person · until the call ends"
    );
    assert_eq!(lifetime_text(&call(0, false), 1_000), "One person per link");
}

#[test]
fn the_qr_needs_a_real_call_and_the_full_link_a_short_one() {
    let mut call = call(0, false);
    for (demo, short, shown) in [
        (false, true, Extras::Both),
        (false, false, Extras::Qr),
        (true, true, Extras::FullLink),
        (true, false, Extras::None),
    ] {
        call.demo = demo;
        call.invite_full = String::from("veil:full");
        call.invite = String::from(if short { "veil:short" } else { "veil:full" });
        assert_eq!(extras(&call), shown);
    }
}

#[test]
fn the_prompt_is_centred_but_never_above_the_stage() {
    assert_eq!(card_top(0.0, 1000.0, 300.0), 350.0);
    assert_eq!(card_top(100.0, 400.0, 300.0), 100.0 + S2);
}

#[test]
fn none_of_a_short_links_secret_is_on_the_card() {
    // Each link has its own secret, so anything they all share is not part of it.
    let start = |link: &str| link.chars().take(LINK_SHOWN).collect::<String>();
    let first = start(&short_link());
    assert!((0..8).all(|_| start(&short_link()) == first));
}

/// The card shows that start and nothing after it.
#[cfg(windows)]
#[test]
fn the_box_shows_only_the_start_of_a_short_link() {
    use crate::parts::testing::Bench;
    let link = short_link();
    let start: String = link.chars().take(LINK_SHOWN).collect();
    let mut bench = Bench::new(Form::Desktop, false);
    let found = bench.nodes(|ui| link_box(ui, &link));
    let shown: Vec<_> = found.iter().filter(|n| n.name.contains("veil:")).collect();
    assert!(!shown.is_empty());
    assert!(shown.iter().all(|n| n.name == format!("{start}…")), "{shown:?}");
}

#[cfg(windows)]
#[test]
fn the_two_links_stack_when_they_do_not_fit_side_by_side() {
    use crate::parts::testing::{Bench, named};
    for (width, stacked) in [(400.0, false), (110.0, true)] {
        let mut bench = Bench::new(Form::Desktop, false);
        bench.size = vec2(width, 300.0);
        let found = bench.nodes(|ui| {
            links(ui, Extras::Both);
        });
        let (qr, full) = (named(&found, "QR code").rect, named(&found, "Full link").rect);
        assert_eq!(qr.bottom() <= full.top(), stacked, "{qr:?} {full:?}");
        assert!(full.right() <= width, "{full:?}");
    }
}

#[allow(clippy::expect_used)]
fn short_link() -> String {
    let server = ["203.0.113.7:7700".parse().expect("address")];
    let mut rng = getrandom::rand_core::UnwrapErr(getrandom::SysRng);
    let (short, _) =
        veil_security::short_invite::ShortInvite::create("veil:full", &server, &mut rng)
            .expect("short link");
    let link = short.to_link();
    assert!(link.chars().count() > LINK_SHOWN);
    link
}
