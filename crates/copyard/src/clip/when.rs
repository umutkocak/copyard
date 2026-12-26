//! Wording for points in time, the way the user's own calendar and clock show them.

use copyard_core::{Millis, meaning::Calendar};
use copyard_platform::clock;

const MINUTE: Millis = 60_000;
const DAY: Millis = 24 * 60 * MINUTE;

const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A moment in local time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Local {
    /// Days since 1 January 1970.
    pub day: i64,
    /// Minutes since midnight.
    pub minute: i64,
}

impl Local {
    pub fn new(at: Millis) -> Local {
        Local::with_offset(at, clock::utc_offset_minutes_at(at))
    }

    fn with_offset(at: Millis, offset_minutes: i32) -> Local {
        let local = at + Millis::from(offset_minutes) * MINUTE;
        Local { day: local.div_euclid(DAY), minute: local.rem_euclid(DAY) / MINUTE }
    }

    /// `14:36`, or `2:36 PM` where people write it like that.
    pub fn clock(self) -> String {
        clock_text(self.minute, clock::is_24_hour())
    }
}

/// What words such as “yesterday” mean at this moment.
pub fn calendar(now: Millis) -> Calendar {
    Calendar { now, today: Local::new(now).day, start_of }
}

/// The first moment of a local day.
pub fn start_of(day: i64) -> Millis {
    let midnight = day * DAY;
    // The offset can change during the day, so ask for the one at midnight.
    let guess = midnight - Millis::from(clock::utc_offset_minutes_at(midnight)) * MINUTE;
    midnight - Millis::from(clock::utc_offset_minutes_at(guess)) * MINUTE
}

/// Next to a clip below the name of its day: `9 min` today, `14:36` on other days.
pub fn below_day(then: Millis, now: Millis) -> String {
    let (local, today) = (Local::new(then), Local::new(now).day);
    if local.day == today { age(then, now) } else { local.clock() }
}

/// Next to a clip in a menu: `9 min` today, `Thu` or `12 Dec` on other days.
pub fn in_menu(then: Millis, now: Millis) -> String {
    let (day, today) = (Local::new(then).day, Local::new(now).day);
    if day == today { age(then, now) } else { short_day(day, today) }
}

/// As part of a sentence: `just now`, `41 min ago`, `yesterday`, `on 12 December`.
pub fn ago(then: Millis, now: Millis) -> String {
    let (day, today) = (Local::new(then).day, Local::new(now).day);
    match (today - day, age(then, now).as_str()) {
        (0, "now") => "just now".into(),
        (0, age) => format!("{age} ago"),
        (1, _) => "yesterday".into(),
        _ => format!("on {}", day_name(day, today)),
    }
}

/// How long something still has, in a sentence: `in a moment`, `in 41 minutes`, `in 6 hours`.
pub fn left(until: Millis, now: Millis) -> String {
    let some = |number: i64, unit: &str| match number {
        1 => format!("in 1 {unit}"),
        number => format!("in {number} {unit}s"),
    };
    // Rounded, so that a day that has just begun is still a day.
    match (until - now + MINUTE / 2) / MINUTE {
        ..1 => "in a moment".into(),
        minutes @ 1..90 => some(minutes, "minute"),
        minutes @ 90..2_160 => some((minutes + 30) / 60, "hour"),
        minutes => some((minutes + 720) / 1_440, "day"),
    }
}

/// The day and the time: `Today, 14:36`.
pub fn exact(then: Millis, now: Millis) -> String {
    let (local, today) = (Local::new(then), Local::new(now).day);
    format!("{}, {}", day_name(local.day, today), local.clock())
}

/// How long ago something was, for a narrow column: `now`, `9 min`, `6 h`.
fn age(then: Millis, now: Millis) -> String {
    match (now - then) / MINUTE {
        ..1 => "now".into(),
        minutes @ 1..60 => format!("{minutes} min"),
        minutes => format!("{} h", minutes / 60),
    }
}

/// The day as a headline: `Today`, `Yesterday`, `Monday`, `12 December`.
pub fn day_name(day: i64, today: i64) -> String {
    match today - day {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        2..7 => weekday(day).into(),
        _ => {
            let date = Date::of(day);
            let month = MONTHS[date.month];
            if date.year == Date::of(today).year {
                format!("{} {month}", date.day)
            } else {
                format!("{} {month} {}", date.day, date.year)
            }
        }
    }
}

/// The day for a narrow column: `Thu`, `12 Dec`, `Dec 2025`.
fn short_day(day: i64, today: i64) -> String {
    if (0..7).contains(&(today - day)) {
        return weekday(day)[..3].into();
    }
    let date = Date::of(day);
    let month = &MONTHS[date.month][..3];
    if date.year == Date::of(today).year {
        format!("{} {month}", date.day)
    } else {
        format!("{month} {}", date.year)
    }
}

fn weekday(day: i64) -> &'static str {
    // 1 January 1970 was a Thursday.
    WEEKDAYS[(day + 3).rem_euclid(7) as usize]
}

fn clock_text(minute: i64, is_24_hour: bool) -> String {
    let (hour, minute) = (minute / 60, minute % 60);
    if is_24_hour {
        return format!("{hour:02}:{minute:02}");
    }
    let half = if hour < 12 { "AM" } else { "PM" };
    format!("{}:{minute:02} {half}", (hour + 11) % 12 + 1)
}

struct Date {
    year: i64,
    /// Starting at 0.
    month: usize,
    day: i64,
}

impl Date {
    /// Howard Hinnant's algorithm. Its years begin in March, so a leap day comes last.
    fn of(day: i64) -> Date {
        let shifted = day + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let month = (5 * day_of_year + 2) / 153;
        let year = year_of_era + era * 400 + i64::from(month >= 10);
        Date { year, month: ((month + 2) % 12) as usize, day: day_of_year - (153 * month + 2) / 5 + 1 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday, 25 December 2026.
    const TODAY: i64 = 20_812;

    #[test]
    fn dates_are_right() {
        for (day, year, month, day_of_month) in [
            (0, 1970, 0, 1),
            (11_016, 2000, 1, 29),
            (11_017, 2000, 2, 1),
            (TODAY, 2026, 11, 25),
            (-1, 1969, 11, 31),
        ] {
            let date = Date::of(day);
            assert_eq!((date.year, date.month, date.day), (year, month, day_of_month), "{day}");
        }
    }

    #[test]
    fn days_have_names() {
        let names = [0, 1, 2, 6, 7, 24, 358, 359].map(|ago| day_name(TODAY - ago, TODAY));
        assert_eq!(
            names,
            [
                "Today",
                "Yesterday",
                "Wednesday",
                "Saturday",
                "18 December",
                "1 December",
                "1 January",
                "31 December 2025"
            ]
        );
        let short = [1, 6, 7, 359].map(|ago| short_day(TODAY - ago, TODAY));
        assert_eq!(short, ["Thu", "Sat", "18 Dec", "Dec 2025"]);
    }

    #[test]
    fn ages_are_short() {
        let ages = [-5, 0, 59_999, 60_000, 59 * MINUTE, 60 * MINUTE, 23 * 60 * MINUTE];
        assert_eq!(
            ages.map(|ago| age(1_000_000_000, 1_000_000_000 + ago)),
            ["now", "now", "now", "1 min", "59 min", "1 h", "23 h"]
        );
    }

    #[test]
    fn what_is_left_is_rounded() {
        let hour = 60 * MINUTE;
        for (left_over, text) in [
            (-hour, "in a moment"),
            (MINUTE / 3, "in a moment"),
            (MINUTE, "in 1 minute"),
            (89 * MINUTE, "in 89 minutes"),
            (91 * MINUTE, "in 2 hours"),
            (24 * hour - 1, "in 24 hours"),
            (36 * hour, "in 2 days"),
            (7 * 24 * hour - MINUTE, "in 7 days"),
        ] {
            assert_eq!(left(1_000 * hour + left_over, 1_000 * hour), text);
        }
    }

    #[test]
    fn local_time_follows_the_offset() {
        let before_midnight = TODAY * DAY - MINUTE;
        assert_eq!(Local::with_offset(before_midnight, 0), Local { day: TODAY - 1, minute: 1_439 });
        assert_eq!(Local::with_offset(before_midnight, 180), Local { day: TODAY, minute: 179 });
        assert_eq!(Local::with_offset(TODAY * DAY, -300), Local { day: TODAY - 1, minute: 1_140 });
    }

    #[test]
    fn days_start_at_local_midnight() {
        let start = start_of(TODAY);
        assert_eq!(Local::new(start), Local { day: TODAY, minute: 0 });
        assert_eq!(Local::new(start - 1).day, TODAY - 1);
    }

    #[test]
    fn times_read_well_where_they_stand() {
        let noon = start_of(TODAY) + 12 * 60 * MINUTE;
        let ago_words = [0, 41 * MINUTE, DAY, 7 * DAY].map(|before| ago(noon - before, noon));
        assert_eq!(ago_words, ["just now", "41 min ago", "yesterday", "on 18 December"]);
        assert_eq!([0, DAY].map(|before| in_menu(noon - before, noon)), ["now", "Thu"]);
        assert_eq!(below_day(noon - DAY, noon), Local::new(noon).clock());
        assert_eq!(exact(noon, noon), format!("Today, {}", Local::new(noon).clock()));
    }

    #[test]
    fn both_kinds_of_clock() {
        assert_eq!([0, 725, 1_439].map(|minute| clock_text(minute, true)), ["00:00", "12:05", "23:59"]);
        assert_eq!(
            [0, 725, 1_439].map(|minute| clock_text(minute, false)),
            ["12:00 AM", "12:05 PM", "11:59 PM"]
        );
    }
}
