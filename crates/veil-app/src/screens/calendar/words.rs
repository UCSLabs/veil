//! The calendar's words: dates, times and lengths in the language in use, and the messages the
//! store and the importer return in English.
//!
//! Invariants:
//! - Everything returned here is already translated, so it goes to `Row::named` or `text::name`,
//!   or through a part that finds no second translation for it.
//! - Dates read day then month (WRD-11). The year is left out only when it is this year's.
//! - A stored message is translated when it is shown ([`said`]). The store and the log keep
//!   English, so a log can be read by whoever helps.

use mailcraft_model::Event;
use mailcraft_time::{Date, DateTime, Weekday, month_name, month_short};

use crate::calendar;
use crate::i18n::{Lang, current, tr, trf};

fn number(n: impl std::fmt::Display) -> String {
    n.to_string()
}

pub(super) fn weekday(day: Weekday) -> &'static str {
    tr(day.name())
}

pub(super) fn weekday_short(day: Weekday) -> &'static str {
    tr(day.short())
}

/// `December 2026`, over a month of days.
pub(super) fn month_year(month: Date) -> String {
    trf(
        "{month} {year}",
        &[
            ("month", tr(month_name(month.month))),
            ("year", &number(month.year)),
        ],
    )
}

/// `8 December`.
fn day_month(day: Date) -> String {
    trf(
        "{day} {month}",
        &[
            ("day", &number(day.day)),
            ("month", tr(month_name(day.month))),
        ],
    )
}

fn with_year(date: String, year: i32) -> String {
    trf("{date} {year}", &[("date", &date), ("year", &number(year))])
}

/// `Tuesday 8 December`, with the year when it is not that of `today`.
pub(super) fn day(day: Date, today: Date) -> String {
    let date = trf(
        "{weekday} {date}",
        &[
            ("weekday", weekday(day.weekday())),
            ("date", &day_month(day)),
        ],
    );
    if day.year == today.year {
        date
    } else {
        with_year(date, day.year)
    }
}

/// `Tue 8`, over a column and in the list of what is coming up.
pub(super) fn day_short(day: Date) -> String {
    trf(
        "{weekday} {date}",
        &[
            ("weekday", weekday_short(day.weekday())),
            ("date", &number(day.day)),
        ],
    )
}

/// `Tue 8 Dec 2026`, on the date of a meeting being written.
pub(super) fn date(day: Date) -> String {
    let date = trf(
        "{day} {month}",
        &[
            ("day", &number(day.day)),
            ("month", tr(month_short(day.month))),
        ],
    );
    let date = trf(
        "{weekday} {date}",
        &[("weekday", weekday_short(day.weekday())), ("date", &date)],
    );
    with_year(date, day.year)
}

/// The title over the days in view: `Tuesday 8 December`, `7 – 13 December` and its other forms.
pub(super) fn range(from: Date, to: Date, today: Date) -> String {
    if from == to {
        return day(from, today);
    }
    if from.year != to.year {
        return from_to(
            &with_year(day_month(from), from.year),
            &with_year(day_month(to), to.year),
        );
    }
    let days = if from.month == to.month {
        trf(
            "{from} – {to} {month}",
            &[
                ("from", &number(from.day)),
                ("to", &number(to.day)),
                ("month", tr(month_name(to.month))),
            ],
        )
    } else {
        from_to(&day_month(from), &day_month(to))
    };
    if to.year == today.year {
        days
    } else {
        with_year(days, to.year)
    }
}

/// When an occurrence runs, for a label. The end's date is given when it is another day, and
/// an all-day meeting gives its days, not midnight to midnight.
pub(super) fn when(
    start: DateTime,
    end: DateTime,
    all_day: bool,
    twelve: bool,
    today: Date,
) -> String {
    let named = |date: Date| {
        if date == today {
            tr("Today").to_owned()
        } else {
            day(date, today)
        }
    };
    if all_day {
        let last = calendar::last_day(start, end);
        let days = if last == start.date {
            named(last)
        } else {
            range(start.date, last, today)
        };
        return trf("{days}, all day", &[("days", &days)]);
    }
    let end_label = if end.date == start.date {
        end.time_short(twelve)
    } else {
        at(&named(end.date), &end.time_short(twelve))
    };
    let start = at(&named(start.date), &start.time_short(twelve));
    format!("{start} – {end_label}")
}

/// A day and a time on it. Hebrew puts a word between them, as two numbers side by side are
/// drawn in the order of English.
pub(super) fn at(day: &str, time: &str) -> String {
    trf("{day}, {time}", &[("day", day), ("time", time)])
}

fn from_to(from: &str, to: &str) -> String {
    trf("{from} – {to}", &[("from", from), ("to", to)])
}

/// Compact endpoints for a timed meeting in the band, even when only one of its days is visible.
pub(super) fn band_times(start: DateTime, end: DateTime, twelve: bool) -> [String; 2] {
    [start, end].map(|at| {
        let date = trf(
            "{day} {month}",
            &[
                ("day", &number(at.date.day)),
                ("month", tr(month_short(at.date.month))),
            ],
        );
        trf(
            "{time} · {date}",
            &[("time", &at.time_short(twelve)), ("date", &date)],
        )
    })
}

/// `45 min`, `1 h` or `1 h 30 min`.
pub(super) fn length(minutes: i64) -> String {
    let (hours, rest) = (number(minutes / 60), number(minutes % 60));
    match (minutes / 60, minutes % 60) {
        (0, _) => trf("{n} min", &[("n", &rest)]),
        (_, 0) => trf("{n} h", &[("n", &hours)]),
        _ => trf("{h} h {m} min", &[("h", &hours), ("m", &rest)]),
    }
}

/// When a reminder shows. A longer one (an import's) shows only
/// [`calendar::CAPSULE_LEAD`] before, so it reads as that.
pub(super) fn reminder(before: Option<u32>) -> String {
    match before {
        None => tr("None").to_owned(),
        Some(0) => tr("At the start").to_owned(),
        Some(minutes) => trf(
            "{n} min before",
            &[("n", &number(minutes.min(calendar::CAPSULE_LEAD)))],
        ),
    }
}

/// Whose meeting it is: `You host`, or who it came from.
pub(super) fn host(event: &Event) -> String {
    if calendar::hosting(event) {
        return tr("You host").to_owned();
    }
    match event.organizer.as_ref().map(|host| host.name.trim()) {
        Some(name) if !name.is_empty() => trf("From {name}", &[("name", name)]),
        _ => tr("Sent to you").to_owned(),
    }
}

/// [`host`], then the people on it: `You host · Ada, Grace`.
pub(super) fn host_and_people(event: &Event) -> String {
    let mut who = host(event);
    let people = calendar::people(event);
    if !people.is_empty() {
        who.push_str(" · ");
        who.push_str(&people.join(", "));
    }
    who
}

/// The messages the store and the importer fill with values, written as they are there. A test
/// holds that each still is, and that each has its Hebrew.
pub(super) const MESSAGES: [&str; 13] = [
    "Your saved calendar could not be read ({why}) and recovery could not acquire the lock ({locked}). {FILE} was left in place. Restart Veil to retry recovery.",
    "This version of Veil cannot open calendar format {version}. {FILE} was left in place.",
    "Your saved calendar holds more than {MAX_EVENTS} meetings. Reduce the count in {FILE} or move the file before restarting Veil.",
    "Your saved calendar could not be read ({why}). {FILE} was left in place. Restart Veil to try again.",
    "Your saved calendar could not be read ({why}). It was kept as {kept} in Veil's folder.",
    "Your saved calendar could not be read ({why}) or set aside ({moved}). Move {FILE} out of Veil's folder, then restart Veil.",
    "Your calendar could not be saved: {why}",
    "Your calendar could not be locked: {why}",
    "Your saved calendar could not be checked: {why}",
    "Your calendar holds {MAX_EVENTS} meetings. Delete some to add another.",
    "Your calendar holds {MAX_EVENTS} meetings. Delete some to add the rest.",
    "Only the first {MAX_IMPORT} meetings were read. Split the file to import the rest.",
    "The file could not be saved: {why}",
];

/// A message from the store or the importer, in the language in use.
pub(super) fn said(message: &str) -> String {
    let whole = tr(message);
    if current() == Lang::En || whole != message {
        return whole.to_owned();
    }
    MESSAGES
        .iter()
        .find_map(|template| {
            let values = values_in(template, message)?;
            // A value may be a message too, such as why the file is locked.
            let values: Vec<_> = values.iter().map(|(name, v)| (*name, tr(v))).collect();
            Some(trf(template, &values))
        })
        .unwrap_or_else(|| message.to_owned())
}

/// The value of each `{name}` in `template`, when `message` was made from it.
fn values_in<'a>(template: &'a str, message: &'a str) -> Option<Vec<(&'a str, &'a str)>> {
    let (before, mut template) = template.split_once('{')?;
    let mut message = message.strip_prefix(before)?;
    let mut values = Vec::new();
    loop {
        let (name, after) = template.split_once('}')?;
        let (literal, next) = after
            .split_once('{')
            .map_or((after, None), |(literal, next)| (literal, Some(next)));
        let end = match next {
            Some(_) => message.find(literal)?,
            None => message.strip_suffix(literal)?.len(),
        };
        values.push((name, &message[..end]));
        message = &message[end + literal.len()..];
        match next {
            Some(next) => template = next,
            None => return Some(values),
        }
    }
}
