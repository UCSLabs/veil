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
    let _guard = crate::i18n::lock_lang_for_test();
    let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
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
    let _guard = crate::i18n::lock_lang_for_test();
    let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::En);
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
fn hebrew_lifetime_text_uses_singular_for_one_minute() {
    let _guard = crate::i18n::lock_lang_for_test();
    let _lang = crate::i18n::LangGuard::set(crate::i18n::Lang::He);
    assert_eq!(
        lifetime_text(&call(4_600, false), 4_540),
        "אדם אחד · יפוג בעוד דקה"
    );
    assert_eq!(
        lifetime_text(&call(4_600, false), 4_480),
        "אדם אחד · יפוג בעוד 2 דקות"
    );
    assert_eq!(
        lifetime_text(&call(4_600, false), 4_300),
        "אדם אחד · יפוג בעוד 5 דקות"
    );
}
