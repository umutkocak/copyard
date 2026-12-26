//! The downloadable table that gives words a meaning.
//!
//! A word is cut into pieces the table knows, longest first, and the meaning of a text is
//! the average of the rows of its pieces. No model runs here: it is a lookup and a sum.
//!
//! # The file
//!
//! Numbers are little-endian and there is no padding. [`WordVectors::encode`] writes it.
//!
//! | bytes  | content                                                                 |
//! |--------|-------------------------------------------------------------------------|
//! | 8      | the letters `CYWORDS` and a zero                                        |
//! | 4      | version of the format                                                   |
//! | 4      | numbers per row                                                         |
//! | 4      | rows for pieces that start a word                                       |
//! | 4      | rows for pieces inside a word                                           |
//! | 4      | other spellings: pieces that share the row of another piece             |
//! | 4      | bytes of all pieces together                                            |
//! | 32     | BLAKE3 hash of everything before and after these 32 bytes               |
//! | 1 each | length of each piece in bytes: starts, insides, other spellings         |
//! |        | the pieces, UTF-8                                                       |
//! | 4 each | the row that each other spelling uses                                   |
//! |        | the rows: one byte for the scale, then two numbers a byte, low half first |
//!
//! A stored number `n` from 0 to 15 stands for `(n - 7.5) * scale`.

use std::{cmp::Ordering, fs, path::Path};

use super::{
    beginning,
    words::{HASH_START, hash, is_accent, key},
};
use crate::search::fold;

pub(super) const MAGIC: &[u8; 8] = b"CYWORDS\0";
pub(super) const VERSION: u32 = 1;
pub(super) const HASH_AT: usize = 32;
pub(super) const HEADER: usize = 64;

/// Far more than any table Copyard offers. Larger files are not even read.
const MAX_BYTES: u64 = 64 << 20;

/// Longer words are hashes or encoded data.
const LONGEST_WORD: usize = 40;

/// The downloadable word-vector table.
pub struct WordVectors {
    bytes: Vec<u8>,
    /// Numbers per row.
    dims: usize,
    /// Rows for pieces that start a word. The rows for pieces inside a word follow them.
    starts: usize,
    rows: usize,
    /// Where each piece begins in `bytes`, and where the last one ends.
    offsets: Vec<u32>,
    spellings_at: usize,
    rows_at: usize,
    /// An open hash table: the number of a piece plus one, or zero.
    slots: Vec<u32>,
    longest_piece: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum VectorsError {
    #[error("the file could not be read: {0}")]
    Io(#[from] std::io::Error),
    #[error("this is not a Copyard word-vector file")]
    Format,
}

impl WordVectors {
    pub fn load(path: &Path) -> Result<WordVectors, VectorsError> {
        if fs::metadata(path)?.len() > MAX_BYTES {
            return Err(VectorsError::Format);
        }
        WordVectors::from_bytes(fs::read(path)?)
    }

    pub fn from_bytes(bytes: Vec<u8>) -> Result<WordVectors, VectorsError> {
        WordVectors::parse(bytes).ok_or(VectorsError::Format)
    }

    /// The checksum in the file, which tells one table from another.
    pub fn checksum(&self) -> &[u8] {
        &self.bytes[HASH_AT..HEADER]
    }

    /// The meaning of a text as a unit vector. `None` when it has no known word. Only the
    /// beginning of a long text counts.
    pub fn embed(&self, text: &str) -> Option<Vec<f32>> {
        let text = beginning(text);
        let turkish = text.contains(['ğ', 'ş', 'ı', 'Ğ', 'Ş', 'İ']);
        let mut sums = vec![0; self.dims];
        for word in text.split(|c: char| !c.is_alphanumeric() && !is_accent(c)) {
            if word.chars().all(char::is_numeric) || word.chars().count() > LONGEST_WORD {
                continue;
            }
            for row in self.rows_of(word, turkish).unwrap_or_default() {
                self.add_row(row, &mut sums);
            }
        }
        let square: f64 = sums.iter().map(|sum| f64::from(*sum).powi(2)).sum();
        if square == 0.0 {
            return None;
        }
        let length = square.sqrt();
        Some(sums.iter().map(|sum| (f64::from(*sum) / length) as f32).collect())
    }

    /// Whether every word of a text is in the table as it is, not only in pieces. Hardly any
    /// word with a typing mistake is.
    pub fn knows(&self, text: &str) -> bool {
        let mut words = text.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
        let is_whole = |word: &str| self.rows_of(word, false).is_some_and(|rows| rows.len() == 1);
        words.next().is_some_and(is_whole) && words.all(is_whole)
    }

    /// The rows of the pieces of a word.
    fn rows_of(&self, word: &str, turkish: bool) -> Option<Vec<usize>> {
        let mut rows = self.split(&lower(word, 'i'));
        if word.contains('I') {
            // A capital I is an ı in Turkish and an i everywhere else. The right reading
            // gives real words, so it is the one with fewer pieces.
            let turkic = self.split(&lower(word, 'ı'));
            let pieces = |rows: &Option<Vec<usize>>| rows.as_ref().map_or(usize::MAX, Vec::len);
            match pieces(&turkic).cmp(&pieces(&rows)) {
                Ordering::Less => rows = turkic,
                Ordering::Equal if turkish => rows = turkic,
                _ => {}
            }
        }
        // Letters the table does not have, as in "crème", are worth a second try.
        rows.or_else(|| self.split(&fold(word)))
    }

    /// Cuts a lower-case word into known pieces, always taking the longest one that fits.
    fn split(&self, word: &str) -> Option<Vec<usize>> {
        let mut rows = Vec::new();
        let mut rest = word;
        while !rest.is_empty() {
            let inside = !rows.is_empty();
            let mut state = HASH_START;
            let mut longest = None;
            for (at, c) in rest.char_indices() {
                let end = at + c.len_utf8();
                if end > self.longest_piece {
                    break;
                }
                state = hash(state, c);
                if let Some(row) = self.find(&rest[..end], inside, state) {
                    longest = Some((row, end));
                }
            }
            let (row, end) = longest?;
            rows.push(row);
            rest = &rest[end..];
        }
        Some(rows)
    }

    fn find(&self, piece: &str, inside: bool, state: u64) -> Option<usize> {
        let mask = self.slots.len() - 1;
        let mut slot = key(state, usize::from(inside)) as usize & mask;
        loop {
            let number = (self.slots[slot] as usize).checked_sub(1)?;
            let row = self.row_of(number);
            if (row >= self.starts) == inside && self.piece(number) == piece.as_bytes() {
                return Some(row);
            }
            slot = (slot + 1) & mask;
        }
    }

    fn piece(&self, number: usize) -> &[u8] {
        &self.bytes[self.offsets[number] as usize..self.offsets[number + 1] as usize]
    }

    fn row_of(&self, number: usize) -> usize {
        match number.checked_sub(self.rows) {
            Some(spelling) => read_u32(&self.bytes, self.spellings_at + 4 * spelling) as usize,
            None => number,
        }
    }

    fn add_row(&self, row: usize, sums: &mut [i32]) {
        let size = 1 + self.dims / 2;
        let row = &self.bytes[self.rows_at + row * size..][..size];
        let scale = i32::from(row[0]);
        for (pair, byte) in sums.as_chunks_mut::<2>().0.iter_mut().zip(&row[1..]) {
            pair[0] += (2 * i32::from(byte & 15) - 15) * scale;
            pair[1] += (2 * i32::from(byte >> 4) - 15) * scale;
        }
    }

    fn parse(bytes: Vec<u8>) -> Option<WordVectors> {
        let size = bytes.len() as u64;
        if size < HEADER as u64 || size > MAX_BYTES || bytes[..8] != *MAGIC {
            return None;
        }
        let [version, dims, starts, insides, spellings, text] =
            [8, 12, 16, 20, 24, 28].map(|at| u64::from(read_u32(&bytes, at)));
        // All sizes have to add up to the size of the file before anything is allocated.
        // Only the product can overflow, because each number is below 2^32.
        let rows = starts + insides;
        let pieces = rows + spellings;
        let rows_at = HEADER as u64 + pieces + text + 4 * spellings;
        let expected = rows.checked_mul(1 + dims / 2)?.checked_add(rows_at)?;
        let has_rows = rows > 0 && dims > 0 && dims % 2 == 0;
        if version != u64::from(VERSION) || !has_rows || expected != size {
            return None;
        }
        if checksum(&bytes) != bytes[HASH_AT..HEADER] {
            return None;
        }

        let pieces = pieces as usize;
        let lengths = &bytes[HEADER..HEADER + pieces];
        let longest_piece = lengths.iter().copied().max()?.into();
        let mut end = HEADER + pieces;
        let mut offsets = Vec::with_capacity(pieces + 1);
        offsets.push(end as u32);
        for length in lengths {
            end += usize::from(*length);
            offsets.push(end as u32);
        }
        let mut table = WordVectors {
            bytes,
            dims: dims as usize,
            starts: starts as usize,
            rows: rows as usize,
            offsets,
            spellings_at: rows_at as usize - 4 * spellings as usize,
            rows_at: rows_at as usize,
            slots: vec![0; (pieces * 4 / 3 + 1).next_power_of_two()],
            longest_piece,
        };
        let spellings_fit = (table.rows..pieces).all(|number| table.row_of(number) < table.rows);
        if end != table.spellings_at || !spellings_fit {
            return None;
        }
        for number in 0..pieces {
            table.index(number)?;
        }
        Some(table)
    }

    /// Makes a piece findable. `None` when it is not valid text.
    fn index(&mut self, number: usize) -> Option<()> {
        let text = std::str::from_utf8(self.piece(number)).ok()?;
        let state = text.chars().fold(HASH_START, hash);
        let inside = self.row_of(number) >= self.starts;
        let mask = self.slots.len() - 1;
        let mut slot = key(state, usize::from(inside)) as usize & mask;
        while self.slots[slot] != 0 {
            slot = (slot + 1) & mask;
        }
        self.slots[slot] = number as u32 + 1;
        Some(())
    }
}

/// Lower case, with `dotless` for a capital I and without loose accents.
fn lower(word: &str, dotless: char) -> String {
    let mut lower = String::with_capacity(word.len());
    for c in word.chars().filter(|c| !is_accent(*c)) {
        match c {
            'I' => lower.push(dotless),
            'İ' => lower.push('i'),
            _ => lower.extend(c.to_lowercase()),
        }
    }
    lower
}

pub(super) fn checksum(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(&bytes[..HASH_AT]);
    hasher.update(&bytes[HEADER..]);
    hasher.finalize().into()
}

fn read_u32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::smart::Piece;

    /// Ten pieces, each with a direction of its own.
    fn file() -> Vec<u8> {
        let texts = ["ışık", "ısı", "is", "isi", "fatura", "oda", "ş", "##lar", "##sı", "##ş"];
        let vectors: Vec<Vec<f32>> = (0..texts.len())
            .map(|at| (0..texts.len()).map(|axis| if axis == at { 90.0 } else { 0.0 }).collect())
            .collect();
        let pieces: Vec<Piece> = texts
            .iter()
            .zip(&vectors)
            .map(|(text, vector)| Piece {
                text: text.trim_start_matches('#'),
                inside: text.starts_with('#'),
                vector,
            })
            .collect();
        WordVectors::encode(&pieces).unwrap()
    }

    /// The pieces a text is made of, by their place in the list above.
    fn pieces(text: &str) -> Vec<usize> {
        let vector = WordVectors::from_bytes(file()).unwrap().embed(text);
        let vector = vector.unwrap_or_default();
        (0..vector.len()).filter(|axis| vector[*axis] > 0.2).collect()
    }

    /// The file with a new checksum, so only the checks behind it can refuse it.
    fn sealed(mut bytes: Vec<u8>) -> Vec<u8> {
        let hash = checksum(&bytes);
        bytes[HASH_AT..HEADER].copy_from_slice(&hash);
        bytes
    }

    fn is_refused(bytes: Vec<u8>) -> bool {
        matches!(WordVectors::from_bytes(bytes), Err(VectorsError::Format))
    }

    #[test]
    fn a_word_is_cut_into_its_longest_pieces() {
        assert_eq!(pieces("fatura"), [4]);
        assert_eq!(pieces("faturalar"), [4, 7]);
        assert_eq!(pieces("oda, faturalar"), [4, 5, 7]);
        assert_eq!(pieces("odasılar"), [5, 7, 8]);
    }

    #[test]
    fn whole_words_are_known() {
        let table = WordVectors::from_bytes(file()).unwrap();
        for text in ["fatura", "Fatura, oda", "IŞIK", "isik"] {
            assert!(table.knows(text), "{text:?}");
        }
        for text in ["", " ", "faturalar", "fatura odalar", "fatrua", "lar"] {
            assert!(!table.knows(text), "{text:?}");
        }
    }

    #[test]
    fn a_word_with_an_unknown_part_does_not_count() {
        assert_eq!(pieces("faturax oda"), [5]);
        let table = WordVectors::from_bytes(file()).unwrap();
        for text in ["", " \n", "xyz", "lar", "12345", "漢字", "🙂"] {
            assert!(table.embed(text).is_none(), "{text:?}");
        }
    }

    #[test]
    fn a_capital_i_is_read_the_way_that_gives_words() {
        assert_eq!(pieces("IŞIK"), [0]);
        assert_eq!(pieces("IS"), [2]);
        assert_eq!(pieces("İSİ"), [3]);
        // Both readings are words. A Turkish letter elsewhere in the text decides.
        assert_eq!(pieces("ISI"), [3]);
        assert_eq!(pieces("ISI Ş"), [1, 6]);
    }

    #[test]
    fn words_match_without_their_accents() {
        assert_eq!(pieces("isik"), [0]);
        assert_eq!(pieces("odasi"), [5, 8]);
        assert_eq!(pieces("öda"), [5]);
        assert_eq!(pieces("o\u{308}da"), [5]);
    }

    #[test]
    fn a_vector_has_length_one_and_the_right_direction() {
        let table = WordVectors::from_bytes(file()).unwrap();
        let vector = table.embed("fatura").unwrap();
        let length: f32 = vector.iter().map(|value| value * value).sum();
        assert!((length - 1.0).abs() < 1e-5);
        assert!(vector[4] > 0.9);
    }

    #[test]
    fn only_the_beginning_of_a_huge_text_is_read() {
        let table = WordVectors::from_bytes(file()).unwrap();
        let text = "oda ".repeat(500) + &"fatura ".repeat(200_000);
        assert_eq!(table.embed(&text), table.embed("oda"));
        assert!(table.embed(&"ş".repeat(1_000_000)).is_none());
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let file = file();
        for length in 0..file.len() {
            assert!(is_refused(file[..length].to_vec()), "cut off at {length}");
        }
        for at in 0..file.len() {
            let mut bytes = file.clone();
            bytes[at] ^= 0x10;
            assert!(is_refused(bytes), "changed at {at}");
        }
        assert!(is_refused([file.as_slice(), b"more"].concat()));
        assert!(is_refused(b"<html>404 Not Found</html>".repeat(10)));
    }

    #[test]
    fn sizes_are_checked_even_when_the_checksum_is_right() {
        for at in (8..HASH_AT).step_by(4) {
            for size in [0u32, 1, 9, 0x7fff_ffff, 0x8000_0000, u32::MAX - 1, u32::MAX] {
                let mut bytes = file();
                bytes[at..at + 4].copy_from_slice(&size.to_le_bytes());
                if bytes != file() {
                    assert!(is_refused(sealed(bytes)), "{size} at {at}");
                }
            }
        }
        let mut bytes = file();
        bytes[12..HASH_AT].fill(0xff);
        assert!(is_refused(sealed(bytes)));
    }

    #[test]
    fn a_crafted_file_never_panics() {
        let file = file();
        let mut state = 7u64;
        let mut random = |end: usize| {
            state = state.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(0x1405_7b7e_f767_814f);
            (state >> 33) as usize % end
        };
        let mut accepted = 0;
        for _ in 0..3_000 {
            let mut bytes = file.clone();
            for _ in 0..1 + random(3) {
                let at = HEADER + random(bytes.len() - HEADER);
                bytes[at] = random(256) as u8;
            }
            if let Ok(table) = WordVectors::from_bytes(sealed(bytes)) {
                accepted += 1;
                table.embed("IŞIK faturalar odası isi ş");
            }
        }
        assert!(accepted > 0);
    }

    #[test]
    fn a_missing_or_far_too_large_file_is_an_error() {
        let path = std::env::temp_dir().join(format!("copyard-vectors-{}", std::process::id()));
        assert!(matches!(WordVectors::load(&path), Err(VectorsError::Io(_))));
        fs::write(&path, file()).unwrap();
        assert!(WordVectors::load(&path).is_ok());
        let grown = fs::File::options().write(true).open(&path).unwrap();
        grown.set_len(MAX_BYTES + 1).unwrap();
        drop(grown);
        let result = WordVectors::load(&path);
        fs::remove_file(&path).unwrap();
        assert!(matches!(result, Err(VectorsError::Format)));
    }
}
