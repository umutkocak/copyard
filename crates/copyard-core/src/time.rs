//! Wording for points in time and for sizes.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::{
    Millis,
    lang::{tenths, text},
    mark, t,
};

const MINUTE: Millis = 60 * 1000;
const HOUR: Millis = 60 * MINUTE;
const DAY: Millis = 24 * HOUR;

/// Shortly after midnight, last evening is still "2 h ago" instead of "Yesterday".
const RECENT: Millis = 6 * HOUR;

const WEEKDAYS: [&str; 7] = [
    mark!("Monday"),
    mark!("Tuesday"),
    mark!("Wednesday"),
    mark!("Thursday"),
    mark!("Friday"),
    mark!("Saturday"),
    mark!("Sunday"),
];
const SHORT_WEEKDAYS: [&str; 7] =
    [mark!("Mon"), mark!("Tue"), mark!("Wed"), mark!("Thu"), mark!("Fri"), mark!("Sat"), mark!("Sun")];
const MONTHS: [&str; 12] = [
    mark!("January"),
    mark!("February"),
    mark!("March"),
    mark!("April"),
    mark!("May"),
    mark!("June"),
    mark!("July"),
    mark!("August"),
    mark!("September"),
    mark!("October"),
    mark!("November"),
    mark!("December"),
];
const SHORT_MONTHS: [&str; 12] = [
    mark!("Jan"),
    mark!("Feb"),
    mark!("Mar"),
    mark!("Apr"),
    mark!("May | short"),
    mark!("Jun"),
    mark!("Jul"),
    mark!("Aug"),
    mark!("Sep"),
    mark!("Oct"),
    mark!("Nov"),
    mark!("Dec"),
];

/// The name of a weekday, with Monday as 0.
pub fn weekday_name(weekday: usize) -> &'static str {
    text(WEEKDAYS[weekday])
}

pub fn short_weekday_name(weekday: usize) -> &'static str {
    text(SHORT_WEEKDAYS[weekday])
}

/// The name of a month, with January as 0.
pub fn month_name(month: usize) -> &'static str {
    text(MONTHS[month])
}

/// `12 December`, or `12 December 2025` with a year.
pub fn long_date(day: i64, month: usize, year: Option<i64>) -> String {
    written_date(day, month_name(month), year)
}

/// `12 Dec`, or `12 Dec 2025` with a year.
pub fn short_date(day: i64, month: usize, year: Option<i64>) -> String {
    written_date(day, text(SHORT_MONTHS[month]), year)
}

fn written_date(day: i64, month: &str, year: Option<i64>) -> String {
    match year {
        None => t!("{day} {month}", day, month),
        Some(year) => t!("{day} {month} {year}", day, month, year),
    }
}

/// `December 2025`.
pub fn long_month(month: usize, year: i64) -> String {
    t!("{month} {year}", month = month_name(month), year)
}

/// `Dec 2025`.
pub fn short_month(month: usize, year: i64) -> String {
    t!("{month} {year}", month = text(SHORT_MONTHS[month]), year)
}

/// The current time.
pub fn now() -> Millis {
    from_system(SystemTime::now())
}

pub fn from_system(time: SystemTime) -> Millis {
    time.duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_millis() as Millis)
}

/// How long ago something was, the way lists say it: "Just now", "2 min ago", "3 h ago",
/// "Yesterday", "Mon", "12 Dec" or, in another year, "12 Dec 2025".
///
/// `offset_minutes` is the difference between local time and UTC, because a day begins at
/// midnight where the user is.
pub fn relative(then: Millis, now: Millis, offset_minutes: i32) -> String {
    let elapsed = now.saturating_sub(then);
    if elapsed < MINUTE {
        return t!("Just now").to_owned();
    }
    if elapsed < HOUR {
        return t!("{minutes} min ago", minutes = elapsed / MINUTE);
    }

    let local_day = |at: Millis| (at + Millis::from(offset_minutes) * MINUTE).div_euclid(DAY);
    let (day, today) = (local_day(then), local_day(now));
    match today - day {
        0 => t!("{hours} h ago", hours = elapsed / HOUR),
        _ if elapsed < RECENT => t!("{hours} h ago", hours = elapsed / HOUR),
        1 => t!("Yesterday").to_owned(),
        2..7 => short_weekday_name(weekday(day)).to_owned(),
        _ => {
            let (year, month, number) = date(day);
            let is_this_year = date(today).0 == year;
            short_date(number, month, (!is_this_year).then_some(year))
        }
    }
}

/// The moment in UTC the way programs write it: `2026-12-25T12:00:00Z`.
pub fn iso(at: Millis) -> String {
    let seconds = at.div_euclid(1000);
    let (year, month, day) = date(seconds.div_euclid(DAY / 1000));
    let second = seconds.rem_euclid(DAY / 1000);
    let (hour, minute, second) = (second / 3600, second / 60 % 60, second % 60);
    format!("{year:04}-{:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z", month + 1)
}

/// A size in the largest unit that fits: "812 B", "4.2 MB", "38 MB".
pub fn bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut size = bytes as f64;
    let mut unit = "B";
    for larger in ["KB", "MB", "GB", "TB"] {
        // 1023.9 KB would be written as "1024 KB".
        if size.round() < 1024. {
            break;
        }
        size /= 1024.;
        unit = larger;
    }
    let rounded = (size * 10.).round();
    if rounded < 100. && rounded % 10. != 0. {
        format!("{} {unit}", tenths(rounded / 10.))
    } else {
        format!("{} {unit}", size.round())
    }
}

/// The day and the time in a way that file names can hold: `2026-12-26 at 02.14.31`.
pub fn file_stamp(at: Millis, offset_minutes: i32) -> String {
    let seconds = at.div_euclid(1000) + i64::from(offset_minutes) * 60;
    let (year, month, day) = date(seconds.div_euclid(24 * 60 * 60));
    let second = seconds.rem_euclid(24 * 60 * 60);
    let (hour, minute, second) = (second / 3600, second / 60 % 60, second % 60);
    let date = format!("{year}-{:02}-{day:02}", month + 1);
    t!("{date} at {time}", date, time = format!("{hour:02}.{minute:02}.{second:02}"))
}

/// A time the way files and databases write it, in UTC: "2026-12-25T12:00:00.123Z".
pub fn stamp(at: Millis) -> String {
    let at = at.max(0);
    let (year, month, day) = date(at.div_euclid(DAY));
    let time = at.rem_euclid(DAY);
    let (hour, minute, second) = (time / HOUR, time % HOUR / MINUTE, time % MINUTE / 1000);
    format!("{year:04}-{:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z", month + 1, time % 1000)
}

/// Reads what [`stamp`] writes, and its relatives: a space instead of the T, another number
/// of digits behind the second, an offset such as "+03:00". Without an offset it is UTC.
pub fn parse_stamp(text: &str) -> Option<Millis> {
    let text = text.trim();
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = text.get(from..to)?;
        digits.bytes().all(|byte| byte.is_ascii_digit()).then(|| digits.parse().ok())?
    };
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 60
    {
        return None;
    }
    let month = month as usize - 1;
    if !(1..=days_in_month(month, year)).contains(&day) {
        return None;
    }
    let days = (1970..year).map(days_in_year).sum::<i64>()
        + (0..month).map(|month| days_in_month(month, year)).sum::<i64>()
        + day
        - 1;

    let rest = text.get(19..)?;
    let fraction = rest.strip_prefix('.').unwrap_or_default();
    let digits = fraction.len() - fraction.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let millis: i64 = format!("{:0<3.3}", &fraction[..digits]).parse().ok()?;
    let zone = if digits > 0 { &fraction[digits..] } else { rest };
    let offset = zone_minutes(zone.trim())? * MINUTE;
    Some(days * DAY + hour * HOUR + minute * MINUTE + second * 1000 + millis - offset)
}

fn zone_minutes(zone: &str) -> Option<i64> {
    let (sign, hours) = match zone.bytes().next() {
        None | Some(b'Z' | b'z') => return Some(0),
        Some(b'+') => (1, &zone[1..]),
        Some(b'-') => (-1, &zone[1..]),
        _ => return None,
    };
    let (hours, minutes) = match hours.split_once(':') {
        Some(parts) => parts,
        None => hours.split_at_checked(2)?,
    };
    let minutes = if minutes.is_empty() { 0 } else { minutes.parse::<i64>().ok()? };
    Some(sign * (hours.parse::<i64>().ok()? * 60 + minutes))
}

/// Monday is 0. Days count from 1 January 1970, a Thursday.
pub(crate) fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

/// Year, month from 0, and day of the month.
pub(crate) fn date(day: i64) -> (i64, usize, i64) {
    let mut left = day.max(0);
    let mut year = 1970;
    while left >= days_in_year(year) {
        left -= days_in_year(year);
        year += 1;
    }
    let mut month = 0;
    while left >= days_in_month(month, year) {
        left -= days_in_month(month, year);
        month += 1;
    }
    (year, month, left + 1)
}

/// The other way round. `None` when there is no such day, or it was before 1970.
pub(crate) fn day_of(year: i64, month: usize, number: i64) -> Option<i64> {
    if !(1970..10_000).contains(&year) || month > 11 || !(1..=days_in_month(month, year)).contains(&number) {
        return None;
    }
    let years: i64 = (1970..year).map(days_in_year).sum();
    let months: i64 = (0..month).map(|month| days_in_month(month, year)).sum();
    Some(years + months + number - 1)
}

fn days_in_year(year: i64) -> i64 {
    if is_leap(year) { 366 } else { 365 }
}

fn days_in_month(month: usize, year: i64) -> i64 {
    match month {
        1 if is_leap(year) => 29,
        1 => 28,
        3 | 5 | 8 | 10 => 30,
        _ => 31,
    }
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday, 25 December 2026, 12:00 UTC.
    const NOON: Millis = 1_798_200_000_000;

    #[test]
    fn stamps_can_be_read_again() {
        for at in [0, 1, 951_782_399_999, 951_782_400_000, NOON + 123, 4_102_444_800_000] {
            assert_eq!(parse_stamp(&stamp(at)), Some(at), "{}", stamp(at));
        }
        assert_eq!(stamp(NOON + 7), "2026-12-25T12:00:00.007Z");
        for (text, at) in [
            ("2026-12-25T12:00:00.123456789Z", NOON + 123),
            ("2026-12-25 12:00:00", NOON),
            ("2026-12-25T15:00:00.5+03:00", NOON + 500),
            ("2026-12-25T07:00:00-0500", NOON),
            (" 2026-12-25T12:00:00Z ", NOON),
        ] {
            assert_eq!(parse_stamp(text), Some(at), "{text}");
        }
        for text in [
            "",
            "yesterday",
            "2026-13-01T00:00:00Z",
            "2026-02-30T00:00:00Z",
            "2026-12-25",
            "2026-12-25T1ü:00:00Z",
        ] {
            assert_eq!(parse_stamp(text), None, "{text}");
        }
    }

    fn ago(elapsed: Millis) -> String {
        relative(NOON - elapsed, NOON, 0)
    }

    #[test]
    fn file_names_hold_the_local_time() {
        assert_eq!(file_stamp(NOON, 0), "2026-12-25 at 12.00.00");
        assert_eq!(file_stamp(NOON + 31_999, 14 * 60 + 14), "2026-12-26 at 02.14.31");
        assert_eq!(file_stamp(NOON, -13 * 60), "2026-12-24 at 23.00.00");
    }

    #[test]
    fn the_last_hours_are_counted() {
        assert_eq!(ago(0), "Just now");
        assert_eq!(ago(MINUTE - 1), "Just now");
        assert_eq!(ago(MINUTE), "1 min ago");
        assert_eq!(ago(59 * MINUTE), "59 min ago");
        assert_eq!(ago(HOUR), "1 h ago");
        assert_eq!(ago(12 * HOUR), "12 h ago");
    }

    #[test]
    fn programs_get_the_whole_moment() {
        assert_eq!(iso(NOON), "2026-12-25T12:00:00Z");
        assert_eq!(iso(NOON + 9 * DAY + 3_723_999), "2027-01-03T13:02:03Z");
        assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn older_times_get_a_day() {
        assert_eq!(ago(12 * HOUR + 1), "Yesterday");
        assert_eq!(ago(36 * HOUR), "Yesterday");
        assert_eq!(ago(36 * HOUR + 1), "Wed");
        assert_eq!(ago(6 * DAY), "Sat");
        assert_eq!(ago(7 * DAY), "18 Dec");
        assert_eq!(ago(13 * DAY), "12 Dec");
        assert_eq!(ago(359 * DAY), "31 Dec 2025");
        assert_eq!(ago(378 * DAY), "12 Dec 2025");
    }

    #[test]
    fn the_time_ahead_of_a_wrong_clock_is_now() {
        assert_eq!(relative(NOON + DAY, NOON, 0), "Just now");
        assert_eq!(relative(Millis::MAX, 0, 0), "Just now");
    }

    #[test]
    fn last_evening_is_not_yesterday_right_after_midnight() {
        let midnight = NOON + 12 * HOUR;
        assert_eq!(relative(midnight - 2 * HOUR, midnight + HOUR, 0), "3 h ago");
        assert_eq!(relative(midnight - 5 * HOUR, midnight + HOUR, 0), "Yesterday");
    }

    #[test]
    fn a_day_begins_at_local_midnight() {
        // 01:00 UTC on the 25th, eleven hours before noon.
        let then = NOON - 11 * HOUR;
        assert_eq!(relative(then, NOON, 0), "11 h ago");
        assert_eq!(relative(then, NOON, 3 * 60), "11 h ago");
        // In New York it is still the evening of the 24th.
        assert_eq!(relative(then, NOON, -5 * 60), "Yesterday");
        assert_eq!(relative(NOON - 30 * DAY, NOON, -5 * 60), "25 Nov");
    }

    #[test]
    fn dates_know_leap_years() {
        assert_eq!(date(0), (1970, 0, 1));
        assert_eq!(date(11_016), (2000, 1, 29));
        assert_eq!(date(11_017), (2000, 2, 1));
        assert_eq!(date(19_782), (2024, 1, 29));
        assert_eq!(date(20_088), (2024, 11, 31));
        assert_eq!(date(20_089), (2025, 0, 1));
        assert_eq!(date(NOON / DAY), (2026, 11, 25));
        for day in [0, 11_016, 11_017, 19_782, 20_088, 20_089, NOON / DAY] {
            let (year, month, number) = date(day);
            assert_eq!(day_of(year, month, number), Some(day));
        }
        assert_eq!([day_of(2025, 1, 29), day_of(2025, 12, 1), day_of(1969, 1, 1)], [None; 3]);
        assert_eq!(SHORT_WEEKDAYS[weekday(0)], "Thu");
        assert_eq!(SHORT_WEEKDAYS[weekday(NOON / DAY)], "Fri");
    }

    #[test]
    fn sizes_are_short() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(812), "812 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1024), "1 KB");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(4_404_019), "4.2 MB");
        assert_eq!(bytes(10_188_000), "9.7 MB");
        assert_eq!(bytes(40 << 20), "40 MB");
        assert_eq!(bytes(3 << 30), "3 GB");
    }

    #[test]
    fn rounding_never_reaches_the_next_unit() {
        assert_eq!(bytes((1 << 20) - 1), "1 MB");
        assert_eq!(bytes(10 * 1024 - 1), "10 KB");
        assert_eq!(bytes((1 << 20) - 600), "1023 KB");
        assert_eq!(bytes(u64::MAX), "16777216 TB");
    }
}
