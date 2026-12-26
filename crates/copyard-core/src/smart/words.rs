//! Picks the words of a text that are worth comparing.
//!
//! Words meet through hashed keys: the whole word, its first six and its first four
//! letters. Turkish puts its grammar at the end of a word, so `faturası` and `faturalar`
//! still meet at `fatura`; English plurals gain too. Keys are made from folded text, so
//! words typed without Turkish letters match as well.

use std::{collections::HashSet, sync::LazyLock};

use crate::search::fold;

/// Different words kept per clip. More would cost memory and add little.
const MAX_WORDS: usize = 64;

/// Longer runs of letters are hashes or encoded data.
const LONGEST_WORD: usize = 32;

/// Shorter numbers are amounts, dates and times, which say nothing about the subject. A
/// longer one can be a customer or an order.
const SHORTEST_NUMBER: usize = 5;

/// Lengths of the shortened keys.
const STEMS: [usize; 2] = [6, 4];

/// Words of every subject, Turkish and English, and the parts most web addresses share.
const COMMON: &str = "
    ve veya ya da de ki mi mı mu mü ile için ama fakat ancak çünkü eğer ise bile gibi kadar
    göre sonra önce daha en çok az her hiç bir bu şu o bunu şunu onu buna şuna ona bunun
    şunun onun bunlar şunlar onlar bunları onları bunların onların ben sen biz siz beni seni
    bizi sizi bana sana bize size benim senin bizim sizin var yok değil ne nasıl neden niye
    niçin hangi kim nerede nereye olan olarak oldu olur olsun olacak olduğu olduğunu olması
    etti eder ediyor etmek ettiği yapmak şey artık hem yani zaten sadece tüm bütün bazı diye
    üzere tarafından arasında üzerinde içinde evet hayır lütfen kendi aynı başka böyle şöyle
    öyle burada orada şimdi hala henüz biraz ayrıca merhaba selam teşekkür teşekkürler ederim
    iyi günler saygılar
    the a an and or but if then than that this these those there here of to in on at by for
    from with without into onto over under about as is are was were be been being am do does
    did done have has had having will would can could should shall may might must not no nor
    yes it its he she they we you i me him her them us my your his our their who whom whose
    which what when where why how all any some each every both few more most other another
    such own same so too very just only also again please now out up down off between through
    during before after above below because while until against get got let hi hello dear
    thanks thank regards
    http https www com net org html htm php tr utm ref";

static COMMON_KEYS: LazyLock<HashSet<u32>> = LazyLock::new(|| {
    fold(COMMON).split_whitespace().map(|word| key(word.chars().fold(HASH_START, hash), 0)).collect()
});

/// The words kept from one clip.
#[derive(Clone, Default)]
pub(super) struct Words {
    /// The words as they were written, in reading order, one space between them. Reading
    /// this text again gives the same words.
    text: String,
    list: Vec<Word>,
}

#[derive(Clone, Copy)]
pub(super) struct Word {
    start: u16,
    end: u16,
    keys: [u32; 1 + STEMS.len()],
    key_count: u8,
}

impl Word {
    /// The whole word first, then its stems.
    pub fn keys(&self) -> &[u32] {
        &self.keys[..usize::from(self.key_count)]
    }

    /// Whether the two words are the same or begin alike.
    pub fn is_related(&self, other: &Word) -> bool {
        self.keys().iter().any(|key| other.keys().contains(key))
    }
}

impl Words {
    /// The different words of `text`, without the common ones. With `code` set,
    /// `getUserName` is read as three words.
    pub fn read(text: &str, code: bool) -> Words {
        let letters: Vec<Letter> = text
            .char_indices()
            .zip(fold(text).chars())
            .map(|((at, written), folded)| Letter { at, written, folded })
            .collect();
        let mut words = Words::default();
        let mut rest = letters.as_slice();
        while let Some(start) = rest.iter().position(|letter| letter.written.is_alphanumeric()) {
            rest = &rest[start..];
            let (run, after) = rest.split_at(run_length(rest, code));
            if is_unspaced(run[0].written) {
                // Chinese and Japanese have no spaces between words. Pairs of characters
                // do nearly as well.
                for pair in run.windows(run.len().min(2)) {
                    words.add(text, pair);
                }
            } else {
                words.add(text, run);
            }
            if words.list.len() >= MAX_WORDS {
                break;
            }
            rest = &after[suffix_length(run, after)..];
        }
        words
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn list(&self) -> &[Word] {
        &self.list
    }

    pub fn written(&self, word: &Word) -> &str {
        self.text.get(usize::from(word.start)..usize::from(word.end)).unwrap_or_default()
    }

    /// Every key once, in ascending order.
    pub fn keys(&self) -> Vec<u32> {
        let mut keys: Vec<u32> = self.list.iter().flat_map(|word| word.keys()).copied().collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    fn add(&mut self, text: &str, run: &[Letter]) {
        let Some((keys, key_count)) = keys_of(run) else {
            return;
        };
        if self.list.iter().any(|word| word.keys[0] == keys[0]) || self.list.len() >= MAX_WORDS {
            return;
        }
        let (Some(first), Some(last)) = (run.first(), run.last()) else {
            return;
        };
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        let start = self.text.len();
        self.text.push_str(&text[first.at..last.at + last.written.len_utf8()]);
        // At most MAX_WORDS runs of LONGEST_WORD letters: far below 65,536 bytes, unless
        // someone stacked thousands of accents on a letter.
        let (Ok(start), Ok(end)) = (u16::try_from(start), u16::try_from(self.text.len())) else {
            self.text.truncate(start);
            return;
        };
        self.list.push(Word { start, end, keys, key_count });
    }
}

#[derive(Clone, Copy)]
struct Letter {
    /// Byte position in the text.
    at: usize,
    written: char,
    folded: char,
}

/// How many letters, from the first one on, belong to one word.
fn run_length(letters: &[Letter], code: bool) -> usize {
    let goes_on = |pair: &[Letter]| {
        let (left, right) = (pair[0].written, pair[1].written);
        let new_part = code && left.is_lowercase() && right.is_uppercase();
        is_accent(right) || (right.is_alphanumeric() && !new_part && is_unspaced(left) == is_unspaced(right))
    };
    letters.windows(2).position(|pair| !goes_on(pair)).map_or(letters.len(), |last| last + 1)
}

/// The length of a suffix after an apostrophe, as in `Ankara'da` or `user's`. It is
/// grammar, not a word. After a single letter it is the word itself: `O'Brien`.
fn suffix_length(run: &[Letter], after: &[Letter]) -> usize {
    match after {
        [first, rest @ ..] if run.len() >= 2 && matches!(first.written, '\'' | '’') => {
            1 + rest.iter().take_while(|letter| letter.written.is_alphanumeric()).count()
        }
        _ => 0,
    }
}

/// The keys of a word, or `None` when it says nothing about the subject.
fn keys_of(run: &[Letter]) -> Option<([u32; 1 + STEMS.len()], u8)> {
    let mut keys = [0; 1 + STEMS.len()];
    let mut key_count = 1;
    let (mut state, mut length, mut digits, mut switches) = (HASH_START, 0, 0, 0);
    let mut after_digit = None;
    for letter in run.iter().filter(|letter| !is_accent(letter.written)) {
        state = hash(state, letter.folded);
        length += 1;
        let digit = letter.written.is_numeric();
        digits += usize::from(digit);
        switches += usize::from(after_digit.is_some_and(|before: bool| before != digit));
        after_digit = Some(digit);
        if STEMS.contains(&length) {
            keys[key_count] = key(state, length);
            key_count += 1;
        }
    }
    let number = digits == length;
    // "iphone15pro" is a word, "3e7d1f" is not.
    let random = switches > 2;
    let too_short = length < 2 && !run.iter().any(|letter| is_unspaced(letter.written));
    let too_small = digits > 0 && length < if number { SHORTEST_NUMBER } else { 3 };
    if random || too_short || too_small || length > LONGEST_WORD {
        return None;
    }
    keys[0] = key(state, 0);
    // Two numbers that only start alike have nothing in common.
    let key_count = if number { 1 } else { key_count };
    (!COMMON_KEYS.contains(&keys[0])).then_some((keys, key_count as u8))
}

/// Marks inside a word that are not letters: accents stored apart from their letter, as in
/// file names on macOS, and the signs that join letters in Indian scripts.
pub(super) fn is_accent(c: char) -> bool {
    match c {
        '\u{300}'..='\u{36f}' => true,
        '\u{900}'..='\u{dff}' => u32::from(c) & 0x7f == 0x4d,
        _ => false,
    }
}

/// Letters of scripts that write words without spaces between them.
fn is_unspaced(c: char) -> bool {
    matches!(c,
        '\u{0e00}'..='\u{0eff}' // Thai, Lao
        | '\u{1000}'..='\u{109f}' // Burmese
        | '\u{1780}'..='\u{17ff}' // Khmer
        | '\u{3040}'..='\u{30ff}' // Hiragana, Katakana
        | '\u{3400}'..='\u{4dbf}' // Han
        | '\u{4e00}'..='\u{9fff}'
        | '\u{f900}'..='\u{faff}'
        | '\u{20000}'..='\u{323af}')
}

pub(super) const HASH_START: u64 = 0xcbf2_9ce4_8422_2325;

/// One step of FNV-1a.
pub(super) fn hash(state: u64, c: char) -> u64 {
    (state ^ u64::from(u32::from(c))).wrapping_mul(0x0100_0000_01b3)
}

/// `stem` keeps the word "fatura" apart from the first six letters of "faturalar".
pub(super) fn key(state: u64, stem: usize) -> u32 {
    ((state ^ stem as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 32) as u32
}

/// A key for something that is not a word, such as an app.
pub(super) fn label_key(label: &str, value: &str) -> u32 {
    key(label.chars().chain([':']).chain(value.chars()).fold(HASH_START, hash), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Words {
        Words::read(text, false)
    }

    /// Whether two words count as the same or as forms of one word.
    fn meet(one: &str, other: &str) -> bool {
        let (one, other) = (read(one), read(other));
        one.list().iter().any(|a| other.list().iter().any(|b| a.is_related(b)))
    }

    #[test]
    fn forms_of_a_word_meet() {
        assert!(meet("faturası", "faturalar"));
        assert!(meet("evleri", "evlerimiz"));
        assert!(meet("invoice", "invoices"));
        assert!(meet("deploy", "deployment"));
        assert!(!meet("fatura", "tarif"));
        assert!(!meet("kira", "kitap"));
    }

    #[test]
    fn letters_and_capitals_do_not_matter() {
        for (one, other) in [
            ("ışık", "isik"),
            ("IŞIK", "ışık"),
            ("İSTANBUL", "istanbul"),
            ("şöför", "sofor"),
            ("cafe\u{301}", "café"),
        ] {
            assert_eq!(read(one).keys(), read(other).keys(), "{one} {other}");
        }
    }

    #[test]
    fn a_suffix_after_an_apostrophe_is_grammar() {
        assert_eq!(read("Ankara'da İzmir’in").text(), "Ankara İzmir");
        assert_eq!(read("O'Brien").text(), "Brien");
        assert_eq!(read("the user's").text(), "user");
    }

    #[test]
    fn words_without_a_subject_are_left_out() {
        assert_eq!(read("Bu fatura ve o fatura için").text(), "fatura");
        assert_eq!(read("What is the best recipe?").text(), "best recipe");
        assert_eq!(read("a 1 42 2024 10:30 1.250,00 €").text(), "");
        assert_eq!(read("9f86d081884c7d659a2f 3e7d a1b2c3").text(), "");
        assert_eq!(read("iPhone15Pro h264 b2b 3D").text(), "iPhone15Pro h264 b2b");
        assert_eq!(read(&"x".repeat(33)).text(), "");
        assert_eq!(read("https://www.example.com/?utm_source=x").text(), "example source");
    }

    #[test]
    fn a_long_number_only_matches_itself() {
        assert_eq!(read("Sipariş 1234567").text(), "Sipariş 1234567");
        assert!(meet("1234567", "no 1234567"));
        assert!(!meet("1234567", "1234599"));
    }

    #[test]
    fn code_is_read_word_by_word() {
        let words = Words::read("fn getInvoiceTotal(user_name: HTMLElement)", true);
        assert_eq!(words.text(), "fn Invoice Total user name HTMLElement");
        assert_eq!(read("getInvoiceTotal").text(), "getInvoiceTotal");
    }

    #[test]
    fn scripts_without_spaces_are_read_in_pairs() {
        assert_eq!(read("東京都庁").text(), "東京 京都 都庁");
        assert_eq!(read("茶").text(), "茶");
        assert!(meet("東京タワー", "東京駅"));
        assert_eq!(read("iPhone用ケース").text(), "iPhone 用ケ ケー ース");
    }

    #[test]
    fn only_so_many_words_are_kept() {
        let text: String = (10_000..90_000).map(|n| format!("{n} ")).collect();
        assert_eq!(read(&text).list().len(), MAX_WORDS);
        assert_eq!(read(&"şŞ ".repeat(100_000)).list().len(), 1);
    }

    #[test]
    fn a_letter_under_thousands_of_accents_is_skipped() {
        let text = format!("oda e{} masa", "\u{301}".repeat(50_000));
        assert_eq!(read(&text).text(), "oda masa");
    }

    /// Clips are kept as the text of their words, so this has to hold for any text.
    #[test]
    fn reading_the_kept_words_gives_the_same_words() {
        let parts = [
            "a", "B", "ğ", "I", "İ", "ı", "'", "’", " ", "_", "7", "42", "é", "\u{301}", "ß", "ﬁ", "東",
            "京", "カ", "ก", "ا", "ב", "ा", "्", "क", "🙂", "\n", "ǅ", "word", "Fatura", "ve", "x9",
            "\u{200d}", "Ω", "٣",
        ];
        let mut state = 11u64;
        for code in [false, true] {
            for _ in 0..4_000 {
                let mut text = String::new();
                for _ in 0..24 {
                    state = state.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e);
                    text.push_str(parts[(state >> 33) as usize % parts.len()]);
                }
                let words = Words::read(&text, code);
                let again = read(words.text());
                assert_eq!(words.text(), again.text(), "{text:?}");
                assert_eq!(words.keys(), again.keys(), "{text:?}");
            }
        }
    }
}
