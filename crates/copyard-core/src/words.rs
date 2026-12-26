//! Small helpers for texts that people read.

/// `1 line`, `1,204 lines`.
pub fn count(number: u32, noun: &str) -> String {
    let plural = if number == 1 { "" } else { "s" };
    format!("{} {noun}{plural}", thousands(number))
}

pub fn thousands(number: u32) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

/// The words with a capital at the start. Errors begin with a small letter.
pub fn capitalized(words: &str) -> String {
    let mut letters = words.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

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
