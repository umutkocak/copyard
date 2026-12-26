//! Text from other programs, made uniform.

const BYTE_ORDER_MARK: char = '\u{feff}';

/// Decodes text another program offered: UTF-8, UTF-16 with or without a byte order mark,
/// or Latin-1 when it is neither. NULs at the end go away; line endings stay as they are.
pub fn decode(bytes: &[u8]) -> String {
    let mut text = match utf16_order(bytes) {
        Some(order) => decode_utf16(bytes, order),
        None => decode_bytes(bytes),
    };
    text.truncate(text.trim_end_matches('\0').len());
    if text.starts_with(BYTE_ORDER_MARK) {
        text.remove(0);
    }
    text
}

/// Turns the line endings of Windows and of the old Mac OS into `\n`.
pub fn with_unix_lines(text: String) -> String {
    if !text.contains('\r') {
        return text;
    }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Whether the text is nothing but the address of something. Browsers offer the address
/// next to the picture when the user copies an image, while office programs offer a picture
/// of the text next to the text.
pub fn is_address(text: &str) -> bool {
    let text = text.trim();
    let has_scheme = ["http://", "https://", "file://", "data:image/", "blob:"]
        .iter()
        .any(|scheme| text.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme)));
    has_scheme && !text.contains(char::is_whitespace)
}

#[derive(Clone, Copy)]
enum ByteOrder {
    Little,
    Big,
}

fn utf16_order(bytes: &[u8]) -> Option<ByteOrder> {
    match bytes {
        [0xff, 0xfe, ..] => return Some(ByteOrder::Little),
        [0xfe, 0xff, ..] => return Some(ByteOrder::Big),
        _ => {}
    }
    if !bytes.len().is_multiple_of(2) {
        return None;
    }
    // Without a mark it has to start with an ASCII letter, which has a zero next to it, and
    // no byte of the other half may be zero, except for NULs at the end.
    let end = bytes.iter().rposition(|byte| *byte != 0).map_or(0, |last| (last + 2) & !1);
    let sample = &bytes[..end.min(512)];
    let zeros = |half: usize| sample.iter().skip(half).step_by(2).filter(|byte| **byte == 0).count();
    let enough = (sample.len() / 8).max(1);
    match (sample, zeros(0), zeros(1)) {
        ([_, 0, ..], 0, odd) if odd >= enough => Some(ByteOrder::Little),
        ([0, _, ..], even, 0) if even >= enough => Some(ByteOrder::Big),
        _ => None,
    }
}

fn decode_utf16(bytes: &[u8], order: ByteOrder) -> String {
    let (pairs, _) = bytes.as_chunks::<2>();
    let units = pairs.iter().map(|pair| match order {
        ByteOrder::Little => u16::from_le_bytes(*pair),
        ByteOrder::Big => u16::from_be_bytes(*pair),
    });
    char::decode_utf16(units).map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
}

fn decode_bytes(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|byte| char::from(*byte)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(text: &str, to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
        text.encode_utf16().flat_map(to_bytes).collect()
    }

    #[test]
    fn utf8_stays_as_it_is() {
        for text in ["", "a", "çalışma ĞÜŞİÖÇ ğüşıöç", "🙂 emoji", "line\nline"] {
            assert_eq!(decode(text.as_bytes()), text);
        }
        assert_eq!(decode("\u{feff}mark".as_bytes()), "mark");
    }

    #[test]
    fn nuls_at_the_end_go_away() {
        assert_eq!(decode(b"a\0"), "a");
        assert_eq!(decode(b"abc\0"), "abc");
        assert_eq!(decode(b"abc\0\0\0"), "abc");
        assert_eq!(decode(b"\0"), "");
        assert_eq!(decode(b"a\0b"), "a\0b");
    }

    #[test]
    fn reads_utf16_with_and_without_a_mark() {
        let text = "https://example.com/dış kapı 🙂";
        assert_eq!(decode(&utf16(text, u16::to_le_bytes)), text);
        assert_eq!(decode(&utf16(text, u16::to_be_bytes)), text);
        assert_eq!(decode(&utf16(&format!("\u{feff}{text}"), u16::to_le_bytes)), text);
        assert_eq!(decode(&utf16("\u{feff}şğı", u16::to_be_bytes)), "şğı");
        assert_eq!(decode(&utf16("ab\0", u16::to_le_bytes)), "ab");
    }

    #[test]
    fn broken_utf16_does_not_panic() {
        assert_eq!(decode(&[0xff, 0xfe, 0x00, 0xd8]), "\u{fffd}");
        assert_eq!(decode(&[0xff, 0xfe, 0x61]), "");
    }

    #[test]
    fn other_bytes_are_latin1() {
        assert_eq!(decode(b"caf\xe9"), "café");
    }

    #[test]
    fn line_endings_become_unix() {
        assert_eq!(with_unix_lines("a\r\nb\rc\nd\r\n\r\n".to_owned()), "a\nb\nc\nd\n\n");
        assert_eq!(with_unix_lines(String::new()), "");
    }

    #[test]
    fn only_a_single_address_counts() {
        for text in [
            "https://a.example/x.png",
            " HTTP://A.example\n",
            "file:///tmp/a.png",
            "data:image/png;base64,AA",
        ] {
            assert!(is_address(text), "{text}");
        }
        for text in
            ["", "https", "see https://a.example", "https://a.example and more", "ğüş", "data:text/plain,a"]
        {
            assert!(!is_address(text), "{text}");
        }
    }
}
