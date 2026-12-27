//! Times in words: "yesterday morning", "3 days ago", "last week", "12 dec".

use super::{
    Word, longest,
    words::{LANGUAGES, Language, Part, Unit, When},
};
use crate::{Millis, lang::uncapitalized, t, time, tn};

const MINUTE: Millis = 60 * 1000;
const HOUR: Millis = 60 * MINUTE;

/// What the user's clock and calendar say. This crate knows no time zones.
#[derive(Clone, Copy, Debug)]
pub struct Calendar {
    pub now: Millis,
    /// The local day of `now`, counted from 1 January 1970.
    pub today: i64,
    /// The first moment of a local day.
    pub start_of: fn(i64) -> Millis,
}

/// A stretch of time with its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub since: Option<Millis>,
    pub until: Option<Millis>,
    /// On its own: "Yesterday", "Last week", "12 December".
    pub name: String,
}

impl Span {
    /// In the middle of a sentence, after "from": "yesterday", "the last 3 days", "Monday".
    pub fn in_words(&self) -> String {
        let names = (0..7).map(time::weekday_name).chain((0..12).map(time::month_name));
        if names.into_iter().any(|name| self.name.contains(name)) {
            return self.name.clone();
        }
        let words = uncapitalized(&self.name);
        // "last week" and "last night" stand alone, "the last 3 days" does not.
        let counts =
            words.strip_prefix("last ").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        if counts || matches!(&*words, "last hour" | "last minute") { format!("the {words}") } else { words }
    }
}

impl Calendar {
    fn days(&self, from: i64, to: i64, name: impl Into<String>) -> Span {
        // A span that is not over yet has no end, so that clips keep coming in.
        let until = (to <= self.today).then(|| (self.start_of)(to));
        Span { since: Some((self.start_of)(from)), until, name: name.into() }
    }

    fn day(&self, day: i64, name: impl Into<String>) -> Span {
        self.days(day, day + 1, name)
    }

    fn when(&self, when: When) -> Span {
        match when {
            When::Day(0) => self.day(self.today, t!("Today")),
            When::Day(1) => self.day(self.today - 1, t!("Yesterday")),
            When::Day(ago) => self.day(self.today - ago, some_ago(ago, Unit::Day)),
            When::Part(ago, part) => self.part(self.today - ago, part, ago),
            When::Week(ago) => {
                let monday = self.today - time::weekday(self.today) as i64 - 7 * ago;
                self.days(monday, monday + 7, some_ago(ago, Unit::Week))
            }
            When::Month(ago) => {
                let (year, month, _) = time::date(self.today);
                self.month(year * 12 + month as i64 - ago, some_ago(ago, Unit::Month))
            }
            When::Year(ago) => {
                let january = (time::date(self.today).0 - ago) * 12;
                let (from, to) = (first_of(january), first_of(january + 12));
                self.days(from, to, some_ago(ago, Unit::Year))
            }
            When::Weekend => {
                let since_saturday = (time::weekday(self.today) as i64 - 5).rem_euclid(7);
                let saturday = self.today - since_saturday;
                self.days(
                    saturday,
                    saturday + 2,
                    if since_saturday < 2 { t!("This weekend") } else { t!("Last weekend") },
                )
            }
            When::Moment => self.last(15, Unit::Minute),
        }
    }

    /// Months are counted from the year 0.
    fn month(&self, month: i64, name: String) -> Span {
        self.days(first_of(month), first_of(month + 1), name)
    }

    fn part(&self, day: i64, part: Part, ago: i64) -> Span {
        let (from, to) = match part {
            Part::Morning => (5, 12),
            Part::Afternoon => (12, 18),
            Part::Evening => (18, 24),
            Part::Night => (20, 29),
        };
        let of_day = |day: String| match part {
            Part::Morning => t!("{day} morning", day),
            Part::Afternoon => t!("{day} afternoon", day),
            Part::Evening => t!("{day} evening", day),
            Part::Night => t!("{day} night", day),
        };
        let name = match (ago, part) {
            (0, Part::Morning) => t!("This morning").to_owned(),
            (0, Part::Afternoon) => t!("This afternoon").to_owned(),
            (0, Part::Evening) => t!("This evening").to_owned(),
            (0, Part::Night) => t!("This night").to_owned(),
            (1, Part::Morning) => t!("Yesterday morning").to_owned(),
            (1, Part::Afternoon) => t!("Yesterday afternoon").to_owned(),
            (1, Part::Evening) => t!("Yesterday evening").to_owned(),
            (1, Part::Night) => t!("Last night").to_owned(),
            (2..7, _) => of_day(time::weekday_name(time::weekday(day)).to_owned()),
            _ => of_day(self.date_name(day)),
        };
        let start = (self.start_of)(day);
        let until = start + to * HOUR;
        Span { since: Some(start + from * HOUR), until: (until <= self.now).then_some(until), name }
    }

    /// "last 3 days" with today as the third, "last 2 hours".
    fn last(&self, count: i64, unit: Unit) -> Span {
        let days = |days: i64| (self.start_of)(self.today - days);
        let number = count as u32;
        let (since, name) = match unit {
            Unit::Minute => (self.now - count * MINUTE, tn!(number, "Last minute", "Last {n} minutes")),
            Unit::Hour => (self.now - count * HOUR, tn!(number, "Last hour", "Last {n} hours")),
            Unit::Day => (days(count - 1), tn!(number, "Last day", "Last {n} days")),
            Unit::Week => (days(7 * count - 1), tn!(number, "Last week", "Last {n} weeks")),
            Unit::Month => {
                (days(self.today - self.months_back(count)), tn!(number, "Last month", "Last {n} months"))
            }
            Unit::Year => {
                (days(self.today - self.months_back(12 * count)), tn!(number, "Last year", "Last {n} years"))
            }
        };
        Span { since: Some(since), until: None, name }
    }

    /// "3 days ago" is that day. Nobody counts hours that exactly, so there it is the time
    /// around it.
    fn ago(&self, count: i64, unit: Unit) -> Span {
        let around = |length: Millis| {
            let (at, slack) = (self.now - count * length, (count * length / 4).max(length));
            let until = (at + slack < self.now).then_some(at + slack);
            Span { since: Some(at - slack), until, name: some_ago(count, unit) }
        };
        match unit {
            Unit::Minute => around(MINUTE),
            Unit::Hour => around(HOUR),
            Unit::Day => self.when(When::Day(count)),
            Unit::Week => self.when(When::Week(count)),
            Unit::Month => self.when(When::Month(count)),
            Unit::Year => self.when(When::Year(count)),
        }
    }

    /// The same day of an earlier month, or its last day.
    fn months_back(&self, count: i64) -> i64 {
        let (year, month, number) = time::date(self.today);
        let month = year * 12 + month as i64 - count;
        (first_of(month) + number - 1).min(first_of(month + 1) - 1)
    }

    /// The newest such weekday before today.
    fn weekday(&self, weekday: usize) -> i64 {
        self.today - (time::weekday(self.today) as i64 - weekday as i64 - 1).rem_euclid(7) - 1
    }

    fn named_month(&self, month: usize, year: Option<i64>, is_past: bool) -> Option<Span> {
        let (this_year, this_month, _) = time::date(self.today);
        let is_ahead = month > this_month || is_past && month == this_month;
        let year = year.unwrap_or(this_year - i64::from(is_ahead));
        let name = match year == this_year {
            true => time::month_name(month).to_owned(),
            false => time::long_month(month, year),
        };
        (year * 12 + month as i64 <= this_year * 12 + this_month as i64)
            .then(|| self.month(year * 12 + month as i64, name))
    }

    /// Without a year the newest such day that has come.
    fn date(&self, number: i64, month: usize, year: Option<i64>) -> Option<Span> {
        let day = match year {
            Some(year) => time::day_of(year, month, number)?,
            None => {
                let this_year = time::date(self.today).0;
                // 29 February can be up to eight years ago.
                let days = (0..=8).filter_map(|ago| time::day_of(this_year - ago, month, number));
                days.into_iter().find(|day| *day <= self.today)?
            }
        };
        (day <= self.today).then(|| self.day(day, self.date_name(day)))
    }

    fn date_name(&self, day: i64) -> String {
        let (year, month, number) = time::date(day);
        let is_this_year = year == time::date(self.today).0;
        time::long_date(number, month, (!is_this_year).then_some(year))
    }
}

/// The first day of a month, which is counted from the year 0.
fn first_of(month: i64) -> i64 {
    time::day_of(month.div_euclid(12), month.rem_euclid(12) as usize, 1).unwrap_or(0)
}

fn some_ago(ago: i64, unit: Unit) -> String {
    let number = ago as u32;
    match (unit, ago) {
        (Unit::Week, 0) => t!("This week").to_owned(),
        (Unit::Week, 1) => t!("Last week").to_owned(),
        (Unit::Month, 0) => t!("This month").to_owned(),
        (Unit::Month, 1) => t!("Last month").to_owned(),
        (Unit::Year, 0) => t!("This year").to_owned(),
        (Unit::Year, 1) => t!("Last year").to_owned(),
        (Unit::Minute, _) => tn!(number, "{n} minute ago", "{n} minutes ago"),
        (Unit::Hour, _) => tn!(number, "{n} hour ago", "{n} hours ago"),
        (Unit::Day, _) => tn!(number, "{n} day ago", "{n} days ago"),
        (Unit::Week, _) => tn!(number, "{n} week ago", "{n} weeks ago"),
        (Unit::Month, _) => tn!(number, "{n} month ago", "{n} months ago"),
        (Unit::Year, _) => tn!(number, "{n} year ago", "{n} years ago"),
    }
}

/// The time the first words name, how many words that are, and whether it is only a guess.
pub(super) fn find(words: &[Word], calendar: &Calendar) -> Option<(Span, usize, bool)> {
    let in_language = |language: &&Language| {
        [
            counted(words, language, calendar),
            weekday(words, language, calendar),
            month(words, language, calendar),
            named(words, language, calendar),
        ]
        .into_iter()
        .flatten()
        .max_by_key(|(_, length, _)| *length)
    };
    let exact = date_in_numbers(words[0].stems.iter(), calendar).map(|span| (span, 1, false));
    exact.or_else(|| LANGUAGES.iter().filter_map(in_language).max_by_key(|(_, length, _)| *length))
}

fn named(words: &[Word], language: &Language, calendar: &Calendar) -> Option<(Span, usize, bool)> {
    let (when, length) = longest(words, language.times)?;
    if let When::Day(ago) = when
        && let Some((part, more)) = longest(&words[length..], language.parts)
    {
        return Some((calendar.part(calendar.today - ago, part, ago), length + more, false));
    }
    Some((calendar.when(when), length, false))
}

/// "3 days ago" and "last 3 days".
fn counted(words: &[Word], language: &Language, calendar: &Calendar) -> Option<(Span, usize, bool)> {
    let one_of =
        |at: usize, list: &[&str]| words.get(at).is_some_and(|word| list.iter().any(|one| word.is(one)));
    let (is_last, is_ago) = (one_of(0, language.last), one_of(0, language.ago_first));
    let start = usize::from(is_last || is_ago);
    let (count, length) = number(&words[start..], language).unwrap_or((1, 0));
    let unit_at = start + length;
    let (unit, _) = longest(words.get(unit_at..)?, language.units)?;
    if is_ago && length > 0 {
        return Some((calendar.ago(count, unit), unit_at + 1, false));
    }
    if length > 0 && one_of(unit_at + 1, language.ago) {
        return Some((calendar.ago(count, unit), unit_at + 2, false));
    }
    // "last week" is the week before this one, but "last hour" is this one.
    let is_short = matches!(unit, Unit::Minute | Unit::Hour);
    (is_last && (length > 0 || is_short)).then(|| (calendar.last(count, unit), unit_at + 1, false))
}

fn number(words: &[Word], language: &Language) -> Option<(i64, usize)> {
    let digits = &words.first()?.folded;
    if digits.len() <= 3 && digits.bytes().all(|digit| digit.is_ascii_digit()) {
        return digits.parse().ok().filter(|number| *number > 0).map(|number| (number, 1));
    }
    let fits = |(phrase, number): &(&str, i64)| {
        let length = phrase.split(' ').count();
        let is_said =
            words.len() >= length && phrase.split(' ').zip(words).all(|(part, word)| word.folded == part);
        is_said.then_some((*number, length))
    };
    language.numbers.iter().filter_map(fits).max_by_key(|(_, length)| *length)
}

fn weekday(words: &[Word], language: &Language, calendar: &Calendar) -> Option<(Span, usize, bool)> {
    let is_last = language.last.contains(&&*words[0].folded);
    let start = usize::from(is_last);
    let word = words.get(start)?;
    let place = |names: &[&str; 7]| names.iter().position(|name| word.is(name));
    let (weekday, is_short) = match place(&language.weekdays) {
        Some(weekday) => (weekday, false),
        None => (place(&language.short_weekdays)?, true),
    };
    let day = calendar.weekday(weekday);
    let length = start + 1;
    if let Some((part, more)) = longest(&words[length..], language.parts) {
        return Some((calendar.part(day, part, calendar.today - day), length + more, false));
    }
    Some((calendar.day(day, time::weekday_name(weekday)), length, is_short && !is_last))
}

/// "december", "last december", "december 2025", "12 dec", "dec 12, 2025".
fn month(words: &[Word], language: &Language, calendar: &Calendar) -> Option<(Span, usize, bool)> {
    let year = |at: usize| {
        let year = words.get(at)?.stems.iter().find_map(|stem| stem.parse::<i64>().ok())?;
        (1990..2100).contains(&year).then_some(year)
    };
    let day = |at: usize| {
        let word = &words.get(at)?.folded;
        let number = ["st", "nd", "rd", "th", "."].iter().find_map(|ending| word.strip_suffix(ending));
        number.unwrap_or(word).parse::<i64>().ok().filter(|day| (1..=31).contains(day))
    };
    let named = |at: usize| {
        let word = words.get(at)?;
        let place = |names: &[&str; 12]| names.iter().position(|name| word.is(name));
        place(&language.months)
            .map(|month| (month, false))
            .or_else(|| Some((place(&language.short_months)?, true)))
    };

    if let (Some(number), Some((month, _))) = (day(0), named(1)) {
        let year = year(2);
        return Some((calendar.date(number, month, year)?, 2 + usize::from(year.is_some()), false));
    }
    if let Some((month, is_short)) = named(0) {
        if let Some(number) = day(1) {
            let year = year(2);
            return Some((calendar.date(number, month, year)?, 2 + usize::from(year.is_some()), false));
        }
        let year = year(1);
        if is_short && year.is_none() {
            return None;
        }
        // "may" is more often not a month.
        let is_weak = language.months[month] == "may" && year.is_none();
        return Some((calendar.named_month(month, year, false)?, 1 + usize::from(year.is_some()), is_weak));
    }
    let is_last = language.last.contains(&&*words[0].folded);
    let (month, is_short) = named(1).filter(|_| is_last)?;
    (!is_short).then_some(())?;
    Some((calendar.named_month(month, None, true)?, 2, false))
}

/// "2026-12-25", "25.12.2026" and "25/12/2026".
fn date_in_numbers<'a>(mut stems: impl Iterator<Item = &'a String>, calendar: &Calendar) -> Option<Span> {
    stems.find_map(|stem| {
        let mut parts = stem.split(['-', '.', '/']);
        let mut part = || parts.next()?.parse::<i64>().ok();
        let (first, second, third) = (part()?, part()?, part()?);
        if parts.next().is_some() {
            return None;
        }
        let (year, month, day) = if first > 31 { (first, second, third) } else { (third, second, first) };
        // The other order, when it can only be meant like that.
        let (month, day) = if month > 12 { (day, month) } else { (month, day) };
        calendar.date(day, usize::try_from(month - 1).ok()?, Some(year))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Millis = 24 * HOUR;
    /// Friday, 25 December 2026, 14:30, three hours ahead of UTC.
    const TODAY: i64 = 20_812;
    const OFFSET: Millis = 3 * HOUR;

    fn start(day: i64) -> Millis {
        day * DAY - OFFSET
    }

    fn calendar() -> Calendar {
        Calendar { now: start(TODAY) + 14 * HOUR + 30 * MINUTE, today: TODAY, start_of: start }
    }

    fn found(text: &str) -> Option<(Span, usize)> {
        let words: Vec<Word> = text.split_whitespace().map(Word::new).collect();
        find(&words, &calendar()).map(|(span, length, _)| (span, length))
    }

    /// The first day and the day after the last one, counted from today.
    fn days(text: &str) -> (String, i64, Option<i64>) {
        let (span, length) = found(text).unwrap_or_else(|| panic!("{text}"));
        assert_eq!(length, text.split_whitespace().count(), "{text}");
        let day = |at: Millis| {
            assert_eq!((at + OFFSET) % DAY, 0, "{text}");
            (at + OFFSET) / DAY - TODAY
        };
        (span.name, day(span.since.unwrap()), span.until.map(day))
    }

    #[test]
    fn days_and_calendar_weeks() {
        for (texts, name, since, until) in [
            (&["today", "bugün", "BUGÜNKÜ", "bugunku", "today's"][..], "Today", 0, None),
            (&["yesterday", "dün", "dünkü", "dunku", "dünden"], "Yesterday", -1, Some(0)),
            (&["evvelsi gün", "2 days ago", "iki gün önce", "2 gün önceki"], "2 days ago", -2, Some(-1)),
            (&["3 days ago", "three days ago", "3 gün önce", "üç gün önce"], "3 days ago", -3, Some(-2)),
            (
                &["monday", "last monday", "pazartesi", "geçen pazartesi", "pazartesiden"],
                "Monday",
                -4,
                Some(-3),
            ),
            (&["friday", "cuma"], "Friday", -7, Some(-6)),
            (&["thursday", "thu", "perşembe"], "Thursday", -1, Some(0)),
            (&["this week", "bu hafta", "bu haftaki"], "This week", -4, None),
            (&["last week", "geçen hafta", "gecen haftaki", "a week ago"], "Last week", -11, Some(-4)),
            (&["2 weeks ago", "iki hafta önce"], "2 weeks ago", -18, Some(-11)),
            (&["weekend", "hafta sonu", "geçen hafta sonu"], "Last weekend", -6, Some(-4)),
            (&["last 3 days", "past three days", "son 3 gün", "son üç gündeki"], "Last 3 days", -2, None),
            (&["last 7 days"], "Last 7 days", -6, None),
        ] {
            for text in texts {
                assert_eq!(days(text), (name.to_owned(), since, until), "{text}");
            }
        }
    }

    #[test]
    fn months_years_and_dates() {
        for (texts, name, since, until) in [
            (&["this month", "bu ay", "december", "aralık", "aralıktaki"][..], "", -24, None),
            (&["last month", "geçen ay", "geçen ayki", "november", "kasım"], "", -54, Some(-24)),
            (&["this year", "bu yıl", "bu sene"], "This year", -358, None),
            (&["last year", "geçen yıl"], "Last year", -723, Some(-358)),
            (
                &["last december", "geçen aralık", "december 2025", "dec 2025"],
                "December 2025",
                -389,
                Some(-358),
            ),
            (&["january", "ocak"], "January", -358, Some(-327)),
            (
                &["12 dec", "dec 12", "12 december", "12th december", "12 aralık", "12 ara"],
                "12 December",
                -13,
                Some(-12),
            ),
            (&["2026-12-12", "12.12.2026", "12/12/2026"], "12 December", -13, Some(-12)),
            (&["12/24/2026", "24.12.2026", "24 aralık 2026", "dec 24, 2026"], "24 December", -1, Some(0)),
            (&["31 dec"], "31 December 2025", -359, Some(-358)),
            (&["29 feb"], "29 February 2024", -1030, Some(-1029)),
        ] {
            for text in texts {
                let (named, from, to) = days(text);
                assert_eq!((from, to), (since, until), "{text}");
                assert!(name.is_empty() || named == name, "{text}: {named}");
            }
        }
        assert_eq!(days("december").0, "December");
        assert_eq!(days("last month").0, "Last month");
    }

    #[test]
    fn hours_are_meant_roughly() {
        let now = calendar().now;
        let span = |text| {
            let (span, _) = found(text).unwrap();
            let minutes = |at: Millis| (at - now) / MINUTE;
            (span.name.clone(), minutes(span.since.unwrap()), span.until.map(minutes))
        };
        assert_eq!(span("2 hours ago"), ("2 hours ago".to_owned(), -180, Some(-60)));
        assert_eq!(span("iki saat önce"), ("2 hours ago".to_owned(), -180, Some(-60)));
        assert_eq!(span("an hour ago"), ("1 hour ago".to_owned(), -120, None));
        assert_eq!(span("40 dakika önce"), ("40 minutes ago".to_owned(), -50, Some(-30)));
        assert_eq!(span("last hour"), ("Last hour".to_owned(), -60, None));
        assert_eq!(span("son 2 saat"), ("Last 2 hours".to_owned(), -120, None));
        assert_eq!(span("az önce"), ("Last 15 minutes".to_owned(), -15, None));
    }

    #[test]
    fn parts_of_days() {
        let span = |text| {
            let (span, _) = found(text).unwrap();
            let hours = |at: Millis| (at - start(TODAY)) / HOUR;
            (span.name.clone(), hours(span.since.unwrap()), span.until.map(hours))
        };
        assert_eq!(span("this morning"), ("This morning".to_owned(), 5, Some(12)));
        assert_eq!(span("bu sabahki"), ("This morning".to_owned(), 5, Some(12)));
        assert_eq!(span("this afternoon"), ("This afternoon".to_owned(), 12, None));
        assert_eq!(span("yesterday morning"), ("Yesterday morning".to_owned(), -19, Some(-12)));
        assert_eq!(span("dün akşam"), ("Yesterday evening".to_owned(), -6, Some(0)));
        assert_eq!(span("last night"), ("Last night".to_owned(), -4, Some(5)));
        assert_eq!(span("dün gece"), ("Last night".to_owned(), -4, Some(5)));
        assert_eq!(span("monday morning"), ("Monday morning".to_owned(), -91, Some(-84)));
    }

    #[test]
    fn what_is_no_time() {
        for text in [
            "",
            "morning",
            "3",
            "3 days",
            "0 days ago",
            "last",
            "ago",
            "dec",
            "32 dec",
            "31 feb",
            "1.2.3",
            "12.5",
            "2027-01-01",
            "tomorrow",
            "week",
            "son",
            "saat",
            "99999999 days ago",
            "2026-13-40",
        ] {
            let words: Vec<Word> = text.split_whitespace().map(Word::new).collect();
            assert!(words.is_empty() || find(&words, &calendar()).is_none(), "{text}");
        }
    }

    #[test]
    fn far_times_do_not_overflow() {
        for text in ["999 years ago", "999 months ago", "last 999 years", "999 weeks ago", "last 999 months"]
        {
            assert!(found(text).is_some(), "{text}");
        }
    }

    #[test]
    fn times_fit_into_a_sentence() {
        for (text, words) in [
            ("yesterday", "yesterday"),
            ("last week", "last week"),
            ("last 3 days", "the last 3 days"),
            ("last hour", "the last hour"),
            ("monday", "Monday"),
            ("12 dec", "12 December"),
            ("december", "December"),
            ("2 hours ago", "2 hours ago"),
        ] {
            assert_eq!(found(text).unwrap().0.in_words(), words);
        }
    }
}
