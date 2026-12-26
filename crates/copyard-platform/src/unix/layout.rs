//! Which key of a keyboard types what.

use std::iter;

/// The symbols of all keys. Each key has a row with two columns for each layout: what it
/// types alone and what it types with Shift.
pub struct Layout {
    first_code: u8,
    layouts: usize,
    columns: usize,
    /// Characters as their code point. X11 has numbers above those for the other keys.
    symbols: Vec<u32>,
}

impl Layout {
    /// `columns` is the length of a row, which can have more columns than the layouts need.
    pub fn new(first_code: u8, layouts: usize, columns: u8, symbols: Vec<u32>) -> Layout {
        Layout { first_code, layouts, columns: usize::from(columns).max(1), symbols }
    }

    /// The key of a letter or digit, looked up in the layout `active` first.
    ///
    /// Letters are found by what they type with Shift: on a Turkish keyboard `I` belongs to
    /// the key of `ı`. Digits need Shift on a French keyboard and none elsewhere.
    pub fn code_of_char(&self, char: char, active: usize) -> Option<u8> {
        self.in_order(active).find_map(|layout| {
            let shifted = self.find(layout, |_, shifted| shifted == u32::from(char));
            let plain = || self.find(layout, |plain, _| plain == u32::from(char));
            let raised = || self.find(layout, |plain, _| upper_case(plain) == Some(char));
            shifted.or_else(plain).or_else(raised)
        })
    }

    /// The key with this symbol, looked up in the layout `active` first.
    pub fn code_of_symbol(&self, symbol: u32, active: usize) -> Option<u8> {
        self.in_order(active).find_map(|layout| self.find(layout, |plain, _| plain == symbol))
    }

    fn in_order(&self, active: usize) -> impl Iterator<Item = usize> {
        let others = (0..self.layouts).filter(move |layout| *layout != active);
        iter::once(active).chain(others)
    }

    fn find(&self, layout: usize, wanted: impl Fn(u32, u32) -> bool) -> Option<u8> {
        let column = layout * 2;
        self.rows()
            .find(|(_, row)| {
                let symbol = |column: usize| row.get(column).copied().unwrap_or(0);
                wanted(symbol(column), symbol(column + 1))
            })
            .map(|(code, _)| code)
    }

    /// The code of each key and its symbols.
    pub fn rows(&self) -> impl Iterator<Item = (u8, &[u32])> {
        (self.first_code..=u8::MAX).zip(self.symbols.chunks(self.columns))
    }
}

fn upper_case(symbol: u32) -> Option<char> {
    char::from_u32(symbol)?.to_uppercase().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A keyboard from the characters of its layouts, each with a plain and a Shift row for
    /// the same keys from code 10 on. A blank is a key without a symbol.
    fn keyboard(layouts: &[[&str; 2]]) -> Layout {
        let rows: Vec<Vec<char>> = layouts.iter().flatten().map(|row| row.chars().collect()).collect();
        let keys = rows[0].len();
        let symbols = (0..keys).flat_map(|key| {
            rows.iter()
                .map(move |row| row[key])
                .map(|char| if char == ' ' { 0 } else { u32::from(char) })
                .collect::<Vec<u32>>()
        });
        Layout::new(10, layouts.len(), rows.len() as u8, symbols.collect())
    }

    #[test]
    fn letters_and_digits() {
        let us = keyboard(&[["1av/", "!AV?"]]);
        assert_eq!(us.code_of_char('1', 0), Some(10));
        assert_eq!(us.code_of_char('V', 0), Some(12));
        assert_eq!(us.code_of_symbol(u32::from('/'), 0), Some(13));
        let french = keyboard(&[["&qv", "1QV"]]);
        assert_eq!(french.code_of_char('1', 0), Some(10));
    }

    #[test]
    fn the_two_turkish_i() {
        let turkish = keyboard(&[["iış", "İIŞ"]]);
        assert_eq!(turkish.code_of_char('İ', 0), Some(10));
        assert_eq!(turkish.code_of_char('I', 0), Some(11));
        assert_eq!(turkish.code_of_char('Ş', 0), Some(12));
        // Without the second key the first one has to do.
        assert_eq!(keyboard(&[["i", "İ"]]).code_of_char('I', 0), Some(10));
    }

    #[test]
    fn the_layout_in_use_comes_first() {
        let both = keyboard(&[["vo", "VO"], ["ov", "OV"]]);
        assert_eq!(both.code_of_char('V', 0), Some(10));
        assert_eq!(both.code_of_char('V', 1), Some(11));
        // A Russian layout has no V, so the Latin one next to it counts.
        let russian = keyboard(&[["av", "AV"], ["фм", "ФМ"]]);
        assert_eq!(russian.code_of_char('V', 1), Some(11));
        assert_eq!(russian.code_of_char('М', 1), Some(11));
        assert_eq!(russian.code_of_char('V', 7), Some(11));
        assert_eq!(russian.code_of_char('Ş', 0), None);
    }

    #[test]
    fn odd_tables_do_no_harm() {
        assert_eq!(Layout::new(8, 2, 0, Vec::new()).code_of_char('V', 0), None);
        let many = Layout::new(250, 2, 1, vec![u32::from('v'); 40]);
        assert_eq!(many.code_of_char('V', 0), Some(250));
        assert_eq!(many.rows().count(), 6);
    }
}
