//! What the words of a search could mean: "link yesterday", "screenshots from last week".
//!
//! Nothing here changes a search. The interface offers what was understood, and shows it by
//! itself only when the words are found nowhere.

mod span;
mod unfinished;
mod words;

use crate::{App, AppId, Group, GroupId, KindSet, Query, Scope, search::fold_without_marks};

pub use span::{Calendar, Span};
use words::LANGUAGES;

/// One thing that was understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sense {
    Kinds(KindSet),
    Time(Span),
    App(AppId),
    Folder(GroupId),
    Pinned,
}

impl Sense {
    /// Whether a query can hold only one of the two.
    pub fn replaces(&self, other: &Sense) -> bool {
        let is_place = |sense: &Sense| matches!(sense, Sense::Folder(_) | Sense::Pinned);
        std::mem::discriminant(self) == std::mem::discriminant(other) || is_place(self) && is_place(other)
    }

    pub fn narrow(&self, query: &mut Query) {
        match self {
            Sense::Kinds(kinds) => query.kinds = *kinds,
            Sense::Time(span) => (query.since, query.until) = (span.since, span.until),
            Sense::App(app) => query.app = Some(*app),
            Sense::Folder(group) => query.scope = Scope::Group(*group),
            Sense::Pinned => query.scope = Scope::Pinned,
        }
    }
}

/// A search text, read as words that mean something.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meaning {
    /// In the order of the words, at most one for each thing a query can filter by.
    pub senses: Vec<Sense>,
    /// The words that stay to be searched for.
    pub rest: String,
}

impl Meaning {
    pub fn is_empty(&self) -> bool {
        self.senses.is_empty()
    }
}

/// Reads `input` in every language Copyard knows. Parts like `type:link` stay in the rest.
pub fn read(input: &str, apps: &[App], groups: &[Group], calendar: &Calendar) -> Meaning {
    let words: Vec<Word> = input.split_whitespace().map(Word::new).collect();
    understand(&words, apps, groups, calendar).0
}

/// Reads `input` while it is being typed, to have something to show between two words that mean
/// something. "links from yest" is as good as "links from yesterday", and in "links from last"
/// only the links are sure so far. `None` when that makes no difference.
pub fn read_unfinished(input: &str, apps: &[App], groups: &[Group], calendar: &Calendar) -> Option<Meaning> {
    let words: Vec<Word> = input.split_whitespace().map(Word::new).collect();
    let is_open = !input.ends_with(char::is_whitespace);
    unfinished::read(&words, is_open, apps, groups, |words| understand(words, apps, groups, calendar))
}

/// What the words mean, and which of them that takes.
fn understand(words: &[Word], apps: &[App], groups: &[Group], calendar: &Calendar) -> (Meaning, Vec<bool>) {
    let mut found: Vec<Found> = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match find(&words[at..], apps, groups, calendar) {
            Some((sense, length, is_weak)) => {
                found.push(Found { sense, from: at, to: at + length, is_weak });
                at += length;
            }
            None => at += 1,
        }
    }
    if found.iter().all(|found| found.is_weak) {
        found.clear();
    }

    let mut senses: Vec<Sense> = Vec::new();
    found.retain(|found| match (&found.sense, senses.iter_mut().find(|sense| found.sense.replaces(sense))) {
        (sense, None) => {
            senses.push(sense.clone());
            true
        }
        (Sense::Kinds(more), Some(Sense::Kinds(kinds))) => {
            kinds.0 |= more.0;
            true
        }
        // Of two times or two apps only the first one can count.
        _ => false,
    });
    let taken = taken(words, &found);
    let left = words.iter().zip(&taken).filter(|(_, taken)| !**taken).map(|(word, _)| word.typed);
    (Meaning { rest: left.collect::<Vec<_>>().join(" "), senses }, taken)
}

struct Found {
    sense: Sense,
    from: usize,
    to: usize,
    is_weak: bool,
}

/// Which words belong to `found`, with the small ones that only connect it.
fn taken(words: &[Word], found: &[Found]) -> Vec<bool> {
    let mut taken = vec![false; words.len()];
    for found in found {
        taken[found.from..found.to].fill(true);
        let before =
            words[..found.from].iter().rev().take_while(|word| word.is_in(|language| language.before));
        taken[found.from - before.count()..found.from].fill(true);
        let after = words[found.to..].iter().take_while(|word| word.is_in(|language| language.after));
        taken[found.to..found.to + after.count()].fill(true);
    }
    taken
}

/// One typed word.
#[derive(Clone)]
struct Word<'a> {
    typed: &'a str,
    folded: String,
    /// The word, and what is left of it without endings like "s".
    stems: Vec<String>,
}

impl Word<'_> {
    fn new(typed: &str) -> Word<'_> {
        let folded =
            fold_without_marks(typed.trim_matches(['"', '“', '”', ',', ';', '.', '?', '!', '(', ')']));
        let mut stems = vec![folded.clone()];
        // "today's" and "Slack's" say themselves where the ending begins.
        if let Some((stem, _)) = folded.split_once(['\'', '’'])
            && !stem.is_empty()
        {
            stems.push(stem.to_owned());
        }
        // Up to two endings, because Turkish puts one behind the other.
        let mut done = 0;
        for _ in 0..2 {
            let known = std::mem::replace(&mut done, stems.len());
            for at in known..stems.len() {
                for ending in LANGUAGES.iter().flat_map(|language| language.endings) {
                    let stem = stems[at].strip_suffix(ending).filter(|stem| stem.chars().nth(1).is_some());
                    if let Some(stem) = stem.filter(|stem| stems.iter().all(|known| known != stem)) {
                        let stem = stem.to_owned();
                        stems.push(stem);
                    }
                }
            }
        }
        Word { typed, folded, stems }
    }

    /// Whether this is `word`, with or without an ending.
    fn is(&self, word: &str) -> bool {
        self.stems.iter().any(|stem| stem == word)
    }

    /// Whether this can be the number in "3 days ago" or "12 december".
    fn is_count(&self) -> bool {
        self.folded.len() <= 2 && self.folded.bytes().all(|digit| digit.is_ascii_digit())
    }

    /// Whether this is `word` once more of it is typed, with or without an ending.
    fn begins(&self, word: &str) -> bool {
        let has_ending = || {
            let ending = self.folded.strip_prefix(word).map(|ending| ending.trim_start_matches(['\'', '’']));
            ending.is_some_and(|ending| begins_ending(ending, 2))
        };
        !self.folded.is_empty() && word.starts_with(&self.folded) || has_ending()
    }

    fn is_in(&self, list: impl Fn(&words::Language) -> &'static [&'static str]) -> bool {
        LANGUAGES.iter().any(|language| list(language).contains(&&*self.folded))
    }
}

/// Whether `text` is the beginning of so many endings.
fn begins_ending(text: &str, endings: usize) -> bool {
    LANGUAGES.iter().flat_map(|language| language.endings).any(|ending| {
        let has_more = |more| endings > 1 && begins_ending(more, endings - 1);
        ending.starts_with(text) || text.strip_prefix(ending).is_some_and(has_more)
    })
}

/// How many of the first words are `phrase`. Only its last word may have an ending.
fn starts_with(words: &[Word], phrase: &str) -> Option<usize> {
    let mut parts = phrase.split(' ').peekable();
    let mut length = 0;
    while let Some(part) = parts.next() {
        let word = words.get(length)?;
        let fits = if parts.peek().is_some() { word.folded == part } else { word.is(part) };
        if !fits {
            return None;
        }
        length += 1;
    }
    Some(length)
}

/// The value of the longest phrase the words start with, and its length.
fn longest<T: Copy>(words: &[Word], table: &[(&str, T)]) -> Option<(T, usize)> {
    let fits = |(phrase, value): &(&str, T)| Some((*value, starts_with(words, phrase)?));
    table.iter().filter_map(fits).max_by_key(|(_, length)| *length)
}

/// What the first words mean, how many they are, and whether that is only a guess.
fn find(words: &[Word], apps: &[App], groups: &[Group], calendar: &Calendar) -> Option<(Sense, usize, bool)> {
    let kinds = LANGUAGES.iter().filter_map(|language| longest(words, language.kinds));
    let kinds = kinds.map(|(kinds, length)| (Sense::Kinds(KindSet::of(kinds)), length, false));
    let pinned = LANGUAGES.iter().flat_map(|language| language.pinned);
    let pinned = pinned.filter_map(|word| Some((Sense::Pinned, starts_with(words, word)?, false)));
    let time = span::find(words, calendar);
    let folders = folders(words, groups);

    // The name of a folder is the user's own word, so it goes first when it is typed exactly.
    let exact = folders.iter().find(|(_, _, is_exact)| *is_exact);
    let named = |(id, length, _): &(GroupId, usize, bool)| (Sense::Folder(*id), *length, false);
    exact
        .map(named)
        .into_iter()
        .chain(time.map(|(span, length, is_weak)| (Sense::Time(span), length, is_weak)))
        .chain(kinds)
        .chain(pinned)
        .chain(folders.first().map(named))
        .chain(app(words, apps))
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
}

/// The folders with this name, how many words that are, and whether it has no ending.
fn folders(words: &[Word], groups: &[Group]) -> Vec<(GroupId, usize, bool)> {
    let fits = |group: &Group| {
        let name = one_spaced(&group.name);
        let length = starts_with(words, &name).filter(|_| is_name(&name))?;
        Some((group.id, length, name.split(' ').next_back() == Some(&*words[length - 1].folded)))
    };
    let mut folders: Vec<_> = groups.iter().filter_map(fits).collect();
    folders.sort_by_key(|(_, length, is_exact)| (std::cmp::Reverse(*length), !is_exact));
    folders
}

/// The app with this name, or with this word in its name.
fn app(words: &[Word], apps: &[App]) -> Option<(Sense, usize, bool)> {
    let fits = |app: &App| {
        let name = one_spaced(&app.name);
        if let Some(length) = starts_with(words, &name).filter(|_| is_name(&name)) {
            return Some(((length, true, app.count), app.id));
        }
        let is_part = |part: &str| part.chars().nth(3).is_some() && words[0].is(part);
        name.split(|c: char| !c.is_alphanumeric()).any(is_part).then_some(((1, false, app.count), app.id))
    };
    let ((length, ..), id) = apps.iter().filter_map(fits).max_by_key(|(fit, _)| *fit)?;
    Some((Sense::App(id), length, false))
}

fn one_spaced(name: &str) -> String {
    fold_without_marks(name).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A single letter says too little to be taken for a name.
fn is_name(name: &str) -> bool {
    name.chars().nth(1).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GroupColor, Kind, Millis};

    const DAY: Millis = 24 * 60 * 60 * 1000;
    /// Friday, 25 December 2026.
    const TODAY: i64 = 20_812;

    fn meaning(input: &str) -> Meaning {
        with_names(|apps, groups, calendar| read(input, apps, groups, calendar))
    }

    fn with_names<T>(run: impl FnOnce(&[App], &[Group], &Calendar) -> T) -> T {
        let app = |id, name: &str, count| App { id: AppId(id), key: name.into(), name: name.into(), count };
        let group = |id, name: &str| Group {
            id: GroupId(id),
            name: name.into(),
            color: GroupColor::Blue,
            parent: None,
            position: 0,
            count: 0,
            auto: false,
        };
        let apps = [
            app(1, "Google Chrome", 40),
            app(2, "Visual Studio Code", 12),
            app(3, "Slack", 9),
            app(4, "Chrome Beta", 2),
            app(5, "X", 3),
        ];
        let groups =
            [group(1, "Work"), group(2, "Client  replies"), group(3, "Addresses"), group(4, "Tarifler")];
        let calendar =
            Calendar { now: TODAY * DAY + DAY / 2, today: TODAY, start_of: |day| day * 24 * 60 * 60 * 1000 };
        run(&apps, &groups, &calendar)
    }

    /// What was understood, in short.
    fn understood(input: &str) -> String {
        in_short(&meaning(input))
    }

    /// The guide offers these, and filters turn back into the words of the interface.
    #[test]
    fn what_the_interface_says_is_understood() {
        use crate::{lang, t};
        lang::within("tr", || {
            for (text, kind, day) in [
                (t!("links from today"), "Link", t!("Today")),
                (t!("links from yesterday"), "Link", t!("Yesterday")),
                (t!("pictures from today"), "Image", t!("Today")),
                (t!("pictures from yesterday"), "Image", t!("Yesterday")),
                (t!("emails from yesterday"), "Email", t!("Yesterday")),
                (t!("colors from today"), "Color", t!("Today")),
                (t!("files from yesterday"), "Files", t!("Yesterday")),
            ] {
                let meaning = meaning(text);
                let has = |name: &str| in_short(&meaning).contains(name);
                assert!(has(kind) && has(day) && meaning.rest.is_empty(), "{text}: {}", in_short(&meaning));
            }
            for name in [t!("Links"), t!("Emails"), t!("Images"), t!("Files"), t!("Colors"), t!("Pinned")] {
                assert!(meaning(&lang::inner(name)).rest.is_empty(), "{name}");
            }
            for day in [t!("Today"), t!("Yesterday"), t!("This week"), t!("Last week"), t!("This morning")] {
                assert!(meaning(&lang::inner(day)).rest.is_empty(), "{day}");
            }
        });
    }

    /// The same for a search that is still being typed.
    fn on_its_way(input: &str) -> String {
        let meaning = with_names(|apps, groups, calendar| read_unfinished(input, apps, groups, calendar));
        meaning.map_or("nothing".into(), |meaning| in_short(&meaning))
    }

    fn in_short(meaning: &Meaning) -> String {
        let mut words: Vec<String> = meaning
            .senses
            .iter()
            .map(|sense| match sense {
                Sense::Kinds(kinds) => kinds.iter().map(Kind::label).collect::<Vec<_>>().join("+"),
                Sense::Time(span) => span.name.clone(),
                Sense::App(app) => format!("app {app}"),
                Sense::Folder(group) => format!("folder {group}"),
                Sense::Pinned => "Pinned".to_owned(),
            })
            .collect();
        if !meaning.rest.is_empty() {
            words.push(format!("“{}”", meaning.rest));
        }
        words.join(", ")
    }

    #[test]
    fn what_people_remember() {
        for (input, expected) in [
            ("link yesterday", "Link, Yesterday"),
            ("the link from yesterday", "Link, Yesterday"),
            ("that screenshot from Slack last week", "Image, app 3, Last week"),
            ("dünkü adres", "Yesterday, Link+Email"),
            ("dunku adres", "Yesterday, Link+Email"),
            ("dünkü bağlantılar", "Yesterday, Link"),
            ("geçen hafta slackten gelen ekran görüntüsü", "Last week, app 3, Image"),
            ("Slack'ten resimler", "app 3, Image"),
            ("chrome'dan dün kopyaladığım linkler", "app 1, Yesterday, Link"),
            ("3 gün önceki kod", "3 days ago, Code"),
            ("pictures and photos", "Image"),
            ("links images", "Link+Image"),
            ("sabitlenmiş renkler", "Pinned, Color"),
            ("pinned files in work", "Pinned, Files, “in work”"),
            ("emails in client replies", "Email, folder 2"),
            ("the link I copied this morning", "Link, This morning"),
            ("pazartesi günü kopyaladığım telefon numarası", "Monday, Phone"),
            ("mayıs faturası", "May, “faturası”"),
        ] {
            assert_eq!(understood(input), expected, "{input}");
        }
    }

    #[test]
    fn a_word_may_be_half_typed() {
        for (input, expected) in [
            // Small words, and words that could go on in several ways, wait.
            ("links f", "Link"),
            ("links fr", "Link"),
            ("links from", "Link"),
            ("links from ", "Link"),
            ("links from y", "Link"),
            ("links from yes", "Link, Yesterday"),
            ("links from yesterda", "Link, Yesterday"),
            ("links from las", "Link"),
            ("links from last", "Link"),
            ("links from last we", "Link"),
            ("links from this mor", "Link, This morning"),
            ("links from yesterday m", "Link, Yesterday"),
            ("links yesterday aft", "Link, Yesterday afternoon"),
            ("links 3", "Link"),
            ("links 3 da", "Link"),
            ("links 3 days", "Link"),
            ("links 3 days ag", "Link, 3 days ago"),
            ("links 12 dece", "Link, 12 December"),
            // One language has the word, the other one the ending.
            ("linkle", "Link"),
            ("dünk", "Yesterday"),
            ("dünkü linkl", "Yesterday, Link"),
            ("dünkü ekran", "Yesterday"),
            ("dünkü ekran gö", "Yesterday, Image"),
            ("geçen haf", "Last week"),
            ("geçen hafta slackt", "Last week, app 3"),
            // Names.
            ("links from chro", "Link, app 1"),
            ("emails in cli", "Email"),
            ("emails in client rep", "Email, folder 2"),
            // Other words stay where they are.
            ("invoice from yest", "Yesterday, “invoice”"),
            ("invoice links fr", "Link, “invoice”"),
        ] {
            assert_eq!(on_its_way(input), expected, "{input}");
        }
        for input in [
            "",
            " ",
            "y",
            "invoice",
            "invoice from",
            "links from yesterday",
            "geçen hafta slack'te",
            "links from paris",
            "links yesterdy",
            // Not links and documents.
            "links doc",
            "type:li",
        ] {
            assert_eq!(on_its_way(input), "nothing", "{input}");
        }
    }

    #[test]
    fn other_words_stay() {
        for (input, expected) in [
            ("invoice yesterday", "Yesterday, “invoice”"),
            ("invoice from yesterday", "Yesterday, “invoice”"),
            ("Moda Cad. from the invoice", "“Moda Cad. from the invoice”"),
            ("link from the invoice", "Link, “from the invoice”"),
            ("type:link yesterday", "Yesterday, “type:link”"),
            ("https://example.com/link", "“https://example.com/link”"),
            ("", ""),
            ("  hello   World ", "“hello World”"),
        ] {
            assert_eq!(understood(input), expected, "{input}");
        }
    }

    #[test]
    fn guesses_need_company() {
        assert_eq!(understood("may"), "“may”");
        assert_eq!(understood("thu"), "“thu”");
        assert_eq!(understood("links may"), "Link, May");
        assert_eq!(understood("thu links"), "Thursday, Link");
        // Words that are something else far more often.
        assert_eq!(understood("sat"), "“sat”");
        assert_eq!(understood("su ara"), "“su ara”");
    }

    #[test]
    fn names_of_apps_and_folders() {
        for (input, expected) in [
            ("chrome", "app 1"),
            ("google chrome", "app 1"),
            ("chrome beta", "app 4"),
            ("visual studio code", "app 2"),
            ("code", "Code"),
            ("studio", "app 2"),
            ("x", "“x”"),
            ("work", "folder 1"),
            ("Client replies", "folder 2"),
            ("replies", "“replies”"),
            // The user's own word before the word for a type.
            ("addresses", "folder 3"),
            ("address", "Link+Email"),
            ("tariflerdeki linkler", "folder 4, Link"),
        ] {
            assert_eq!(understood(input), expected, "{input}");
        }
    }

    #[test]
    fn only_one_time_and_one_place_count() {
        assert_eq!(understood("yesterday today links"), "Yesterday, Link, “today”");
        assert_eq!(understood("chrome slack"), "app 1, “slack”");
    }

    #[test]
    fn a_query_gets_narrower() {
        let base = Query { scope: Scope::Pinned, ..Query::default() };
        let mut query = base.clone();
        for sense in meaning("links yesterday chrome").senses {
            sense.narrow(&mut query);
        }
        assert_eq!(
            query,
            Query {
                kinds: KindSet::of(&[Kind::Link]),
                since: Some((TODAY - 1) * DAY),
                until: Some(TODAY * DAY),
                app: Some(AppId(1)),
                ..base
            }
        );
        assert!(Sense::Pinned.replaces(&Sense::Folder(GroupId(1))));
        assert!(!Sense::Pinned.replaces(&Sense::App(AppId(1))));
    }

    #[test]
    fn any_input_is_fine() {
        for input in
            ["'", "’’", "\" \"", "’dan", "s", "ss s", "🙂 ’🙂", "3 3 3", "last last", "ago ago", "ı İ"]
        {
            let _ = (meaning(input), on_its_way(input));
        }
    }
}
