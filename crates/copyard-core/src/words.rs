//! Small helpers for texts that people read.

pub use crate::lang::{capitalized, count, thousands};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_commas_and_nouns_a_plural() {
        assert_eq!(count(1, "line"), "1 line");
        assert_eq!(count(1_234_567, "line"), "1,234,567 lines");
        assert_eq!(thousands(999), "999");
        assert_eq!(count(0, "clip"), "0 clips");
    }

    #[test]
    fn a_sentence_starts_with_a_capital() {
        assert_eq!(capitalized("the disk is full"), "The disk is full");
        assert_eq!(capitalized("écrire"), "Écrire");
        assert_eq!(capitalized(""), "");
    }
}
