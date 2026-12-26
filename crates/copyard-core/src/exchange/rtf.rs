//! The plain text inside Rich Text Format, for clips and files that have no other text.

use super::formats::western;

/// Parts that hold something else than the text of the document.
const HIDDEN: [&str; 16] = [
    "fonttbl",
    "colortbl",
    "stylesheet",
    "info",
    "pict",
    "object",
    "header",
    "footer",
    "headerf",
    "footerf",
    "listtable",
    "listoverridetable",
    "themedata",
    "colorschememapping",
    "datastore",
    "fldinst",
];

#[derive(Clone, Copy)]
struct Group {
    hidden: bool,
    /// How many characters follow a `\u` for programs that do not know it.
    fallback: usize,
}

/// Only what is needed to read and to find a text again: words, lines and tabs.
pub fn to_text(rtf: &[u8]) -> String {
    let mut reader = Reader { rtf, at: 0, text: String::new(), turkish: false, skip: 0, high: None };
    reader.read();
    reader.text.trim_end().to_owned()
}

struct Reader<'a> {
    rtf: &'a [u8],
    at: usize,
    text: String,
    /// The bytes are in the Turkish code page, which differs from the Western one in six
    /// letters.
    turkish: bool,
    /// Characters still to leave out behind a `\u`.
    skip: usize,
    /// The first half of a character that needs two.
    high: Option<u16>,
}

impl Reader<'_> {
    fn read(&mut self) {
        let mut groups = vec![];
        let mut group = Group { hidden: false, fallback: 1 };
        while let Some(byte) = self.next() {
            match byte {
                b'{' => {
                    groups.push(group);
                    self.skip = 0;
                }
                b'}' => {
                    group = groups.pop().unwrap_or(group);
                    self.skip = 0;
                }
                b'\\' => self.control(&mut group),
                b'\r' | b'\n' => {}
                byte => self.byte(byte, group),
            }
        }
    }

    fn next(&mut self) -> Option<u8> {
        let byte = *self.rtf.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    fn control(&mut self, group: &mut Group) {
        let Some(byte) = self.next() else { return };
        match byte {
            b'\'' => {
                let digits =
                    self.rtf.get(self.at..self.at + 2).and_then(|digits| std::str::from_utf8(digits).ok());
                if let Some(byte) = digits.and_then(|digits| u8::from_str_radix(digits, 16).ok()) {
                    self.at += 2;
                    self.byte(byte, *group);
                }
            }
            b'*' => group.hidden = true,
            b'~' => self.push('\u{a0}', *group),
            b'_' => self.push('-', *group),
            b'\r' | b'\n' => self.push('\n', *group),
            b'a'..=b'z' | b'A'..=b'Z' => {
                self.at -= 1;
                let (word, number) = self.word();
                self.apply(&word, number, group);
            }
            // An optional hyphen shows nothing, the others stand for themselves.
            b'-' | b':' | b'|' => {}
            byte => self.byte(byte, *group),
        }
    }

    /// A word and the number behind it. One space ends them and belongs to them.
    fn word(&mut self) -> (String, Option<i32>) {
        let rest = &self.rtf[self.at..];
        let letters = rest.iter().take_while(|byte| byte.is_ascii_alphabetic()).count();
        let sign = usize::from(rest.get(letters) == Some(&b'-'));
        let digits = rest[letters + sign..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let end = if digits == 0 { letters } else { letters + sign + digits };
        let word = String::from_utf8_lossy(&rest[..letters]).into_owned();
        let number = String::from_utf8_lossy(&rest[letters..end]).parse().ok();
        self.at += end + usize::from(rest.get(end) == Some(&b' '));
        (word, number)
    }

    fn apply(&mut self, word: &str, number: Option<i32>, group: &mut Group) {
        match word {
            "par" | "line" | "row" | "sect" | "page" => self.push('\n', *group),
            "tab" | "cell" => self.push('\t', *group),
            "emdash" => self.push('—', *group),
            "endash" => self.push('–', *group),
            "bullet" => self.push('•', *group),
            "lquote" => self.push('‘', *group),
            "rquote" => self.push('’', *group),
            "ldblquote" => self.push('“', *group),
            "rdblquote" => self.push('”', *group),
            "ansicpg" => self.turkish = number == Some(1254),
            "uc" => group.fallback = number.and_then(|count| usize::try_from(count).ok()).unwrap_or(1),
            "u" => {
                if let Some(number) = number {
                    self.unit(number as u16, *group);
                    self.skip = group.fallback;
                }
            }
            "bin" => {
                self.at = self.at.saturating_add(number.unwrap_or(0).max(0) as usize).min(self.rtf.len())
            }
            word if HIDDEN.contains(&word) => group.hidden = true,
            _ => {}
        }
    }

    /// Characters above 65,535 come as two numbers.
    fn unit(&mut self, unit: u16, group: Group) {
        let units: Vec<u16> = self.high.take().into_iter().chain([unit]).collect();
        if (0xd800..0xdc00).contains(&unit) {
            self.high = Some(unit);
            return;
        }
        self.skip = 0;
        for c in char::decode_utf16(units) {
            self.push(c.unwrap_or(char::REPLACEMENT_CHARACTER), group);
        }
    }

    fn byte(&mut self, byte: u8, group: Group) {
        if self.skip > 0 {
            self.skip -= 1;
            return;
        }
        let c = match byte {
            0xd0 if self.turkish => 'Ğ',
            0xdd if self.turkish => 'İ',
            0xde if self.turkish => 'Ş',
            0xf0 if self.turkish => 'ğ',
            0xfd if self.turkish => 'ı',
            0xfe if self.turkish => 'ş',
            byte => western(byte),
        };
        self.push(c, group);
    }

    fn push(&mut self, c: char, group: Group) {
        if !group.hidden {
            self.text.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::to_text;

    #[test]
    fn a_document_reads_like_its_text() {
        let rtf = br"{\rtf1\ansi\ansicpg1254\deff0{\fonttbl{\f0 Arial;}}{\colortbl;\red0\green0\blue0;}
{\*\generator Riched20;}\viewkind4\uc1\pard\b G\'fcnayd\'fdn\b0\par
\u350?eker \{1\}\tab 2 \'80\line end\par}";
        assert_eq!(to_text(rtf), "Günaydın\nŞeker {1}\t2 €\nend");
    }

    #[test]
    fn characters_in_two_halves_become_one() {
        assert_eq!(to_text(br"{\rtf1 a\u-10179?\u-8646?b}"), "a😺b");
        assert_eq!(to_text(br"{\rtf1{\uc2\u8364 ab}c}"), "€c");
    }

    #[test]
    fn damaged_documents_do_no_harm() {
        for rtf in
            [&b"\\"[..], b"{\\rtf1 a", b"}}}a", b"\\'", b"\\'zz", b"\\bin99999 a", b"\\u", b"\\uc-5\\u65 "]
        {
            to_text(rtf);
        }
        assert_eq!(to_text(b"}}a"), "a");
    }
}
