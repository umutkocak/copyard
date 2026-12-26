//! The words Copyard understands in a search, one table for each language.
//!
//! Everything is written the way [`crate::search::fold`] leaves it: lower case, without
//! accents. The last word of a phrase may carry one of the `endings`.

use crate::Kind;

/// A time that needs no number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum When {
    /// So many days ago.
    Day(i64),
    /// A part of the day so many days ago.
    Part(i64, Part),
    /// So many calendar weeks, months or years ago.
    Week(i64),
    Month(i64),
    Year(i64),
    /// The newest Saturday and Sunday.
    Weekend,
    /// The last few minutes.
    Moment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Morning,
    Afternoon,
    Evening,
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unit {
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

pub(super) struct Language {
    pub kinds: &'static [(&'static str, &'static [Kind])],
    pub pinned: &'static [&'static str],
    pub times: &'static [(&'static str, When)],
    /// After a day: "yesterday morning".
    pub parts: &'static [(&'static str, Part)],
    /// Monday first.
    pub weekdays: [&'static str; 7],
    pub months: [&'static str; 12],
    /// Short names count only next to something else that was understood, those of months
    /// only next to a number. Empty where the short name is an everyday word.
    pub short_weekdays: [&'static str; 7],
    pub short_months: [&'static str; 12],
    pub numbers: &'static [(&'static str, i64)],
    pub units: &'static [(&'static str, Unit)],
    /// "last 3 days", "last friday".
    pub last: &'static [&'static str],
    /// "3 days ago", and for languages that say "ago 3 days".
    pub ago: &'static [&'static str],
    pub ago_first: &'static [&'static str],
    /// Small words that belong to what comes after them, as in "from yesterday".
    pub before: &'static [&'static str],
    /// Small words that belong to what comes before them. Turkish has them where English says "from".
    pub after: &'static [&'static str],
    pub endings: &'static [&'static str],
}

pub(super) const LANGUAGES: [&Language; 2] = [&ENGLISH, &TURKISH];

const ENGLISH: Language = Language {
    kinds: &[
        ("text", &[Kind::Text]),
        ("link", &[Kind::Link]),
        ("url", &[Kind::Link]),
        ("website", &[Kind::Link]),
        ("web page", &[Kind::Link]),
        ("webpage", &[Kind::Link]),
        ("web address", &[Kind::Link]),
        ("email", &[Kind::Email]),
        ("e-mail", &[Kind::Email]),
        ("mail", &[Kind::Email]),
        ("email address", &[Kind::Email]),
        ("email addresses", &[Kind::Email]),
        ("mail address", &[Kind::Email]),
        ("address", &[Kind::Link, Kind::Email]),
        ("addresses", &[Kind::Link, Kind::Email]),
        ("phone", &[Kind::Phone]),
        ("phone number", &[Kind::Phone]),
        ("color", &[Kind::Color]),
        ("colour", &[Kind::Color]),
        ("code", &[Kind::Code]),
        ("snippet", &[Kind::Code]),
        ("code snippet", &[Kind::Code]),
        ("image", &[Kind::Image]),
        ("picture", &[Kind::Image]),
        ("photo", &[Kind::Image]),
        ("screenshot", &[Kind::Image]),
        ("screen shot", &[Kind::Image]),
        ("file", &[Kind::Files]),
        ("folder", &[Kind::Files]),
        ("document", &[Kind::Files]),
    ],
    pinned: &["pinned", "pin"],
    times: &[
        ("today", When::Day(0)),
        ("yesterday", When::Day(1)),
        ("day before yesterday", When::Day(2)),
        ("this morning", When::Part(0, Part::Morning)),
        ("this afternoon", When::Part(0, Part::Afternoon)),
        ("this evening", When::Part(0, Part::Evening)),
        ("tonight", When::Part(0, Part::Evening)),
        ("last night", When::Part(1, Part::Night)),
        ("last evening", When::Part(1, Part::Evening)),
        ("this week", When::Week(0)),
        ("last week", When::Week(1)),
        ("previous week", When::Week(1)),
        ("this month", When::Month(0)),
        ("last month", When::Month(1)),
        ("previous month", When::Month(1)),
        ("this year", When::Year(0)),
        ("last year", When::Year(1)),
        ("weekend", When::Weekend),
        ("this weekend", When::Weekend),
        ("last weekend", When::Weekend),
        ("just now", When::Moment),
        ("a moment ago", When::Moment),
    ],
    parts: &[
        ("morning", Part::Morning),
        ("afternoon", Part::Afternoon),
        ("evening", Part::Evening),
        ("night", Part::Night),
    ],
    weekdays: ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"],
    months: [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ],
    short_weekdays: ["mon", "tue", "wed", "thu", "fri", "sat", "sun"],
    short_months: ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"],
    numbers: &[
        ("a", 1),
        ("an", 1),
        ("one", 1),
        ("two", 2),
        ("a couple of", 2),
        ("three", 3),
        ("a few", 3),
        ("four", 4),
        ("five", 5),
        ("six", 6),
        ("seven", 7),
        ("eight", 8),
        ("nine", 9),
        ("ten", 10),
    ],
    units: &[
        ("minute", Unit::Minute),
        ("min", Unit::Minute),
        ("hour", Unit::Hour),
        ("day", Unit::Day),
        ("week", Unit::Week),
        ("month", Unit::Month),
        ("year", Unit::Year),
    ],
    last: &["last", "past", "previous"],
    ago: &["ago"],
    ago_first: &[],
    before: &[
        "a", "an", "and", "at", "by", "copied", "from", "i", "in", "it", "my", "of", "on", "that", "the",
        "was", "were", "which", "with",
    ],
    after: &[],
    endings: &["s"],
};

const TURKISH: Language = Language {
    kinds: &[
        ("metin", &[Kind::Text]),
        ("yazi", &[Kind::Text]),
        ("baglanti", &[Kind::Link]),
        ("site", &[Kind::Link]),
        ("web sitesi", &[Kind::Link]),
        ("web adresi", &[Kind::Link]),
        ("e-posta", &[Kind::Email]),
        ("eposta", &[Kind::Email]),
        ("posta", &[Kind::Email]),
        ("mail adresi", &[Kind::Email]),
        ("e-posta adresi", &[Kind::Email]),
        ("adres", &[Kind::Link, Kind::Email]),
        ("telefon", &[Kind::Phone]),
        ("telefon numarasi", &[Kind::Phone]),
        ("numara", &[Kind::Phone]),
        ("renk", &[Kind::Color]),
        ("rengi", &[Kind::Color]),
        ("kod", &[Kind::Code]),
        ("resim", &[Kind::Image]),
        ("resmi", &[Kind::Image]),
        ("gorsel", &[Kind::Image]),
        ("foto", &[Kind::Image]),
        ("fotograf", &[Kind::Image]),
        ("ekran goruntu", &[Kind::Image]),
        ("ekran resmi", &[Kind::Image]),
        ("dosya", &[Kind::Files]),
        ("klasor", &[Kind::Files]),
        ("belge", &[Kind::Files]),
    ],
    pinned: &["sabit", "sabitlenmis", "sabitlenen", "sabitledigim", "igneli"],
    times: &[
        ("bugun", When::Day(0)),
        ("dun", When::Day(1)),
        ("evvelsi gun", When::Day(2)),
        ("onceki gun", When::Day(2)),
        ("bu sabah", When::Part(0, Part::Morning)),
        ("bu ogleden sonra", When::Part(0, Part::Afternoon)),
        ("bu aksam", When::Part(0, Part::Evening)),
        ("bu gece", When::Part(0, Part::Evening)),
        ("bu hafta", When::Week(0)),
        ("gecen hafta", When::Week(1)),
        ("onceki hafta", When::Week(1)),
        ("bu ay", When::Month(0)),
        ("gecen ay", When::Month(1)),
        ("onceki ay", When::Month(1)),
        ("bu yil", When::Year(0)),
        ("bu sene", When::Year(0)),
        ("gecen yil", When::Year(1)),
        ("gecen sene", When::Year(1)),
        ("hafta sonu", When::Weekend),
        ("gecen hafta sonu", When::Weekend),
        ("az once", When::Moment),
        ("biraz once", When::Moment),
        ("demin", When::Moment),
    ],
    parts: &[
        ("sabah", Part::Morning),
        ("ogleden sonra", Part::Afternoon),
        ("aksam", Part::Evening),
        ("gece", Part::Night),
    ],
    weekdays: ["pazartesi", "sali", "carsamba", "persembe", "cuma", "cumartesi", "pazar"],
    months: [
        "ocak", "subat", "mart", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim",
        "aralik",
    ],
    short_weekdays: ["pzt", "", "", "", "", "cmt", ""],
    short_months: ["oca", "sub", "mar", "nis", "may", "haz", "tem", "agu", "eyl", "eki", "kas", "ara"],
    numbers: &[
        ("bir", 1),
        ("iki", 2),
        ("birkac", 3),
        ("uc", 3),
        ("dort", 4),
        ("bes", 5),
        ("alti", 6),
        ("yedi", 7),
        ("sekiz", 8),
        ("dokuz", 9),
        ("on", 10),
    ],
    units: &[
        ("dakika", Unit::Minute),
        ("dk", Unit::Minute),
        ("saat", Unit::Hour),
        ("gun", Unit::Day),
        ("hafta", Unit::Week),
        ("ay", Unit::Month),
        ("yil", Unit::Year),
        ("sene", Unit::Year),
    ],
    last: &["son", "gecen"],
    ago: &["once", "evvel"],
    ago_first: &[],
    before: &["bu", "o", "su", "ve"],
    after: &[
        "ait",
        "alinan",
        "daki",
        "dan",
        "deki",
        "den",
        "gelen",
        "gunu",
        "icindeki",
        "ki",
        "kopyaladigim",
        "kopyalanan",
        "olan",
        "taki",
        "tan",
        "teki",
        "ten",
    ],
    endings: &[
        "daki", "dan", "deki", "den", "i", "im", "ki", "ku", "lar", "lari", "ler", "leri", "ndaki", "ndan",
        "ndeki", "nden", "si", "su", "taki", "tan", "teki", "ten", "u", "um",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::fold;

    #[test]
    fn every_word_is_written_the_way_it_is_compared() {
        for language in LANGUAGES {
            let words = [language.pinned, language.last, language.ago, language.ago_first]
                .into_iter()
                .chain([language.before, language.after, language.endings])
                .flatten()
                .chain(language.kinds.iter().map(|(word, _)| word))
                .chain(language.times.iter().map(|(word, _)| word))
                .chain(language.parts.iter().map(|(word, _)| word))
                .chain(language.numbers.iter().map(|(word, _)| word))
                .chain(language.units.iter().map(|(word, _)| word))
                .chain(&language.weekdays)
                .chain(&language.months)
                .chain(&language.short_weekdays)
                .chain(&language.short_months);
            for word in words {
                assert_eq!(fold(word), *word);
                assert_eq!(word.trim(), *word);
            }
        }
    }
}
