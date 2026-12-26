//! Tests a table on labelled texts.

use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result};
use copyard_core::smart::WordVectors;

/// Examples each label starts with. About what a group holds after a few days of use.
const EXAMPLES: usize = 8;

/// Different picks of examples; the result is their average.
const ROUNDS: u64 = 10;

/// Reads lines of the form `label<TAB>text`.
pub fn read(path: &Path) -> Result<Vec<(String, String)>> {
    let file = fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let split = |line: &str| {
        line.split_once('\t')
            .map(|(label, text)| (label.into(), text.into()))
    };
    file.lines()
        .map(|line| split(line).context("a line without a tab"))
        .collect()
}

/// How many texts out of 100 find their label when each one takes the label whose
/// examples are closest on average.
pub fn accuracy(
    table: &WordVectors,
    examples: &[(String, String)],
    texts: &[(String, String)],
) -> f64 {
    let vectors = |rows: &[(String, String)]| -> Vec<Option<Vec<f32>>> {
        rows.iter().map(|(_, text)| table.embed(text)).collect()
    };
    let (known, new) = (vectors(examples), vectors(texts));
    let mut rows_of: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (at, (label, _)) in examples.iter().enumerate() {
        rows_of.entry(label).or_default().push(at);
    }

    let mut right = 0;
    for round in 0..ROUNDS {
        let mut random = Random(round);
        let centers: Vec<(&str, Vec<f32>)> = rows_of
            .iter()
            .map(|(label, rows)| {
                let mut rows = rows.clone();
                random.shuffle(&mut rows);
                let picked = rows
                    .iter()
                    .take(EXAMPLES)
                    .filter_map(|row| known[*row].as_ref());
                (*label, center(picked))
            })
            .collect();
        for ((label, _), vector) in texts.iter().zip(&new) {
            let Some(vector) = vector else { continue };
            let closest = centers
                .iter()
                .max_by(|(_, a), (_, b)| dot(a, vector).total_cmp(&dot(b, vector)));
            right += usize::from(closest.is_some_and(|(found, _)| found == label));
        }
    }
    100.0 * right as f64 / (texts.len() as f64 * ROUNDS as f64)
}

/// The average direction of some vectors, with length one.
fn center<'a>(vectors: impl Iterator<Item = &'a Vec<f32>>) -> Vec<f32> {
    let mut sum = Vec::new();
    for vector in vectors {
        sum.resize(vector.len(), 0.0);
        sum.iter_mut()
            .zip(vector)
            .for_each(|(sum, value)| *sum += value);
    }
    let length = dot(&sum, &sum).sqrt().max(f32::MIN_POSITIVE);
    sum.iter().map(|value| value / length).collect()
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// SplitMix64: the same picks on every machine.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) % end as u64) as usize
    }

    fn shuffle(&mut self, items: &mut [usize]) {
        for last in (1..items.len()).rev() {
            items.swap(last, self.below(last + 1));
        }
    }
}
