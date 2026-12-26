//! A search while it is being typed: "links from yest" is on its way to "links from yesterday",
//! and "links from" to something that is not known yet.

use std::cmp::Ordering;

use super::{
    Meaning, Sense, Word,
    words::{LANGUAGES, Language},
};
use crate::{App, Group, search::fold_without_marks};

/// What a word that begins like the typed one could add.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Kind,
    Place,
    App,
    /// A time, or a small word. Both can go on where one is already.
    Other,
}

/// Fewer letters fit too many words.
const LETTERS: usize = 2;

/// Reads `words`, of which the last one may be only half there if it `is_open`. Every other word
/// at the end may be the beginning of something, too. `None` when that makes no difference.
///
/// `read` says what whole words mean, and which of them that takes.
pub(super) fn read(
    words: &[Word],
    is_open: bool,
    apps: &[App],
    groups: &[Group],
    read: impl Fn(&[Word]) -> (Meaning, Vec<bool>),
) -> Option<Meaning> {
    let (last, before) = words.split_last()?;
    let names = Names::new(apps, groups);
    let (known, _) = read(before);
    let (whole, taken) = read(words);
    if is_open && let Some(meaning) = completed(before, last, &known, &names, &read) {
        return Some(meaning).filter(|meaning| *meaning != whole);
    }
    let begins = |at: usize| {
        let word = &words[at];
        let fits = |known: &str| {
            if is_open && at + 1 == words.len() { word.begins(known) } else { word.is(known) }
        };
        let is_known = || names.vocabulary().any(|(class, word)| adds(class, &known) && fits(word));
        !taken[at] && (word.is_count() || is_known())
    };
    let length = words.len() - (0..words.len()).rev().take_while(|at| begins(*at)).count();
    if length == words.len() {
        return None;
    }
    Some(read(&words[..length]).0).filter(|meaning| !meaning.is_empty())
}

/// The meaning with the last word completed, if all words that begin like it lead there.
fn completed(
    before: &[Word],
    last: &Word,
    known: &Meaning,
    names: &Names,
    read: impl Fn(&[Word]) -> (Meaning, Vec<bool>),
) -> Option<Meaning> {
    if last.folded.chars().count() < LETTERS {
        return None;
    }
    let mut completions: Vec<&str> = names
        .vocabulary()
        .filter(|(class, word)| adds(*class, known) && last.begins(word))
        .map(|(_, word)| word)
        .collect();
    completions.sort_unstable();
    completions.dedup();
    // The one that leaves the fewest words over fits best: "3 days ag" is not about August.
    let mut best: Option<Meaning> = None;
    let mut is_sure = false;
    for word in completions {
        let words: Vec<Word> = before.iter().cloned().chain([Word::new(word)]).collect();
        let (meaning, taken) = read(&words);
        if !taken[words.len() - 1] || meaning.senses == known.senses {
            return None;
        }
        let left = best.as_ref().map_or(usize::MAX, |best| best.rest.len());
        match meaning.rest.len().cmp(&left) {
            Ordering::Less => (best, is_sure) = (Some(meaning), true),
            Ordering::Equal => is_sure &= best.as_ref().is_some_and(|best| best.senses == meaning.senses),
            Ordering::Greater => {}
        }
    }
    best.filter(|_| is_sure)
}

/// Whether there is room for one more of these. "links doc" asks for links with "doc" in them,
/// not for links and documents.
fn adds(class: Class, known: &Meaning) -> bool {
    !known.senses.iter().any(|sense| match sense {
        Sense::Kinds(_) => class == Class::Kind,
        Sense::App(_) => class == Class::App,
        Sense::Folder(_) | Sense::Pinned => class == Class::Place,
        Sense::Time(_) => false,
    })
}

/// The words in the names of apps and folders.
struct Names(Vec<(Class, String)>);

impl Names {
    fn new(apps: &[App], groups: &[Group]) -> Names {
        let apps = apps.iter().map(|app| (Class::App, &app.name));
        let folders = groups.iter().map(|group| (Class::Place, &group.name));
        let words = |(class, name): (Class, &std::sync::Arc<str>)| {
            let name = fold_without_marks(name);
            let words = name.split_whitespace().map(|word| (class, word.to_owned()));
            words.collect::<Vec<_>>()
        };
        Names(apps.chain(folders).flat_map(words).collect())
    }

    fn vocabulary<'a>(&'a self) -> impl Iterator<Item = (Class, &'a str)> {
        let known = LANGUAGES.iter().flat_map(|language| language_words(language));
        let known = known.map(|(class, word)| -> (Class, &'a str) { (class, word) });
        known.chain(self.0.iter().map(|(class, word)| (*class, &**word)))
    }
}

fn language_words(language: &'static Language) -> impl Iterator<Item = (Class, &'static str)> {
    fn each<T>(table: &'static [(&'static str, T)]) -> impl Iterator<Item = &'static str> {
        table.iter().flat_map(|(phrase, _)| phrase.split(' '))
    }
    let kinds = each(language.kinds).map(|word| (Class::Kind, word));
    let pinned = language.pinned.iter().map(|word| (Class::Place, *word));
    let lists = [language.last, language.ago, language.ago_first, language.before, language.after];
    let times = each(language.times).chain(each(language.parts)).chain(each(language.numbers));
    let names = language.weekdays.iter().chain(&language.months).copied();
    let other = times.chain(each(language.units)).chain(names).chain(lists.into_iter().flatten().copied());
    kinds.chain(pinned).chain(other.map(|word| (Class::Other, word)))
}
