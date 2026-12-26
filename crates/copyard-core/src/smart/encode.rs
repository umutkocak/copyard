//! Writes the word-vector table. The app only reads it: this is for `tools/word-vectors`
//! and for tests. The format is described in the `vectors` module.

use std::collections::HashSet;

use super::vectors::{HASH_AT, HEADER, MAGIC, VERSION, VectorsError, WordVectors, checksum};
use crate::search::fold;

/// One row of a table to write.
pub struct Piece<'a> {
    /// A word or a part of one, lower case, at most 255 bytes.
    pub text: &'a str,
    /// It continues a word instead of starting one.
    pub inside: bool,
    /// As many numbers as every other piece has, an even count.
    pub vector: &'a [f32],
}

impl WordVectors {
    /// Makes the content of a table file. The most useful pieces come first: when two of
    /// them look the same without their accents, a word typed without accents means the
    /// first one.
    pub fn encode(pieces: &[Piece]) -> Result<Vec<u8>, VectorsError> {
        let dims = pieces.first().map_or(0, |piece| piece.vector.len());
        let fits = |piece: &Piece| (1..=255).contains(&piece.text.len()) && piece.vector.len() == dims;
        let largest = pieces.iter().map(|piece| peak(piece.vector)).fold(0.0, f32::max);
        if !dims.is_multiple_of(2) || largest == 0.0 || !pieces.iter().all(fits) {
            return Err(VectorsError::Format);
        }

        let mut sorted: Vec<&Piece> = pieces.iter().collect();
        sorted.sort_by_key(|piece| (piece.inside, piece.text));
        let spellings = spellings(pieces, &sorted);
        let texts: Vec<&str> = sorted
            .iter()
            .map(|piece| piece.text)
            .chain(spellings.iter().map(|(text, _)| text.as_str()))
            .collect();

        let insides = pieces.iter().filter(|piece| piece.inside).count();
        let starts = pieces.len() - insides;
        let text = texts.iter().map(|text| text.len()).sum();
        let mut bytes = MAGIC.to_vec();
        for number in [VERSION as usize, dims, starts, insides, spellings.len(), text] {
            let number = u32::try_from(number).map_err(|_| VectorsError::Format)?;
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend([0; HEADER - HASH_AT]);
        bytes.extend(texts.iter().map(|text| text.len() as u8));
        bytes.extend(texts.iter().flat_map(|text| text.bytes()));
        bytes.extend(spellings.iter().flat_map(|(_, row)| row.to_le_bytes()));
        for piece in sorted {
            pack(piece.vector, largest / 7.5 / 255.0, &mut bytes);
        }
        let checksum = checksum(&bytes);
        bytes[HASH_AT..HEADER].copy_from_slice(&checksum);
        Ok(bytes)
    }
}

/// What people type when their keyboard has no Turkish letters, with the row it means.
fn spellings(pieces: &[Piece], sorted: &[&Piece]) -> Vec<(String, u32)> {
    let mut taken: HashSet<(bool, String)> =
        pieces.iter().map(|piece| (piece.inside, piece.text.to_owned())).collect();
    let mut spellings = Vec::new();
    for piece in pieces {
        let plain = fold(piece.text);
        if taken.insert((piece.inside, plain.clone())) {
            let row = sorted.partition_point(|other| (other.inside, other.text) < (piece.inside, piece.text));
            spellings.push((plain, row as u32));
        }
    }
    spellings
}

/// Appends one row: its scale, as a multiple of `unit`, then its numbers in 16 steps.
fn pack(vector: &[f32], unit: f32, bytes: &mut Vec<u8>) {
    let step = |value: f32, scale: f32| (value / (scale * unit) + 7.5).round().clamp(0.0, 15.0);
    let loss = |scale: &f32| -> f32 {
        let error = |value: &f32| (step(*value, *scale) - 7.5) * scale * unit - value;
        vector.iter().map(|value| error(value).powi(2)).sum()
    };
    // The full scale fits the largest number. A smaller one cuts off a few large numbers
    // and leaves finer steps for all the others.
    let full = peak(vector) / 7.5 / unit;
    let scale = (4..=10)
        .map(|tenths| (full * tenths as f32 / 10.0).round().max(1.0))
        .min_by(|a, b| loss(a).total_cmp(&loss(b)))
        .unwrap_or(1.0);
    bytes.push(scale as u8);
    for pair in vector.as_chunks::<2>().0 {
        let [low, high] = pair.map(|value| step(value, scale) as u8);
        bytes.push(low | high << 4);
    }
}

/// The largest number, whatever its sign.
fn peak(vector: &[f32]) -> f32 {
    vector.iter().fold(0.0, |peak, value| value.abs().max(peak))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(texts: &[&str], vector: &[f32]) -> Result<Vec<u8>, VectorsError> {
        let piece = |text| Piece { text, inside: false, vector };
        WordVectors::encode(&texts.iter().copied().map(piece).collect::<Vec<_>>())
    }

    #[test]
    fn numbers_keep_their_direction() {
        let vector: Vec<f32> = (0..256).map(|at| ((at * at) as f32 * 0.7).sin() * 40.0).collect();
        let table = WordVectors::from_bytes(encode(&["word"], &vector).unwrap()).unwrap();
        let read = table.embed("word").unwrap();
        let length = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
        let alike: f32 = read.iter().zip(&vector).map(|(a, b)| a * b / length).sum();
        assert!(alike > 0.99, "{alike}");
    }

    #[test]
    fn the_first_of_two_words_owns_the_spelling_without_accents() {
        let (first, second) = ([5.0, 0.0], [0.0, 5.0]);
        let pieces = [("şık", &first), ("sık", &second), ("ok", &second), ("ök", &first)]
            .map(|(text, vector)| Piece { text, inside: false, vector });
        let table = WordVectors::from_bytes(WordVectors::encode(&pieces).unwrap()).unwrap();
        assert_eq!(table.embed("sik"), table.embed("şık"));
        assert_eq!(table.embed("ok"), table.embed("sık"));
        assert_ne!(table.embed("ök"), table.embed("ok"));
    }

    #[test]
    fn a_table_that_cannot_be_written_is_an_error() {
        assert!(encode(&["word"], &[1.0, 2.0]).is_ok());
        assert!(encode(&[], &[1.0, 2.0]).is_err());
        assert!(encode(&[""], &[1.0, 2.0]).is_err());
        assert!(encode(&[&"a".repeat(256)], &[1.0, 2.0]).is_err());
        assert!(encode(&["word"], &[]).is_err());
        assert!(encode(&["word"], &[1.0, 2.0, 3.0]).is_err());
        assert!(encode(&["word"], &[0.0, 0.0]).is_err());
        let uneven = [("a", vec![1.0, 2.0]), ("b", vec![1.0, 2.0, 3.0, 4.0])];
        let uneven: Vec<Piece> =
            uneven.iter().map(|(text, vector)| Piece { text, inside: false, vector }).collect();
        assert!(WordVectors::encode(&uneven).is_err());
    }
}
