//! HTML on the clipboard of macOS and Linux, where nothing says how it is encoded.

use super::text;

/// How much of the start is searched for a declared encoding, like browsers do it.
const HEAD: usize = 1024;

const DECLARATION: &str = r#"<meta http-equiv="content-type" content="text/html; charset=utf-8">"#;

/// Copied HTML as UTF-8, without the encoding that browsers declare in front of it. The
/// same copy has the same bytes on every system that way.
pub fn fragment(bytes: &[u8]) -> String {
    let html = text::decode(bytes);
    match declaration_len(&html) {
        0 => html,
        len => html[len..].to_owned(),
    }
}

/// The bytes to offer as HTML. Without a declared encoding many programs read it as
/// Latin-1, which breaks letters such as "ş".
pub fn with_charset(html: &str) -> Vec<u8> {
    let head = html.as_bytes().get(..HEAD).unwrap_or(html.as_bytes());
    if head.to_ascii_lowercase().windows(8).any(|part| part == b"charset=") {
        return html.as_bytes().to_vec();
    }
    [DECLARATION.as_bytes(), html.as_bytes()].concat()
}

/// Length of the `<meta>` tags at the start that say nothing but the encoding.
fn declaration_len(html: &str) -> usize {
    let mut len = 0;
    while let Some(end) = leading_charset_tag(&html[len..]) {
        len += end;
    }
    len
}

fn leading_charset_tag(html: &str) -> Option<usize> {
    let end = html.find('>')? + 1;
    let tag = html[..end].to_ascii_lowercase();
    (tag.starts_with("<meta") && tag.contains("charset")).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_what_browsers_put_in_front() {
        for start in [
            "",
            "<meta charset='utf-8'>",
            r#"<META HTTP-EQUIV="CONTENT-TYPE" CONTENT="text/html; charset=UTF-8">"#,
            "<meta charset='utf-8'><meta charset=\"utf-8\">",
        ] {
            let html = format!("{start}<b>kapı</b>");
            assert_eq!(fragment(html.as_bytes()), "<b>kapı</b>", "{start}");
        }
    }

    #[test]
    fn keeps_everything_else() {
        for html in [
            "",
            "plain",
            "<meta name='a'><b>x</b>",
            "<b>charset</b>",
            "<html><head><meta charset='utf-8'></head>x",
        ] {
            assert_eq!(fragment(html.as_bytes()), html);
        }
    }

    #[test]
    fn reads_utf16() {
        let bytes: Vec<u8> = "<i>ışık</i>".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(fragment(&bytes), "<i>ışık</i>");
    }

    #[test]
    fn declares_the_encoding_once() {
        let bytes = with_charset("<b>ş</b>");
        assert!(bytes.starts_with(b"<meta "));
        assert_eq!(fragment(&bytes), "<b>ş</b>");

        let declared = "<html><head><meta CHARSET=\"utf-8\"></head></html>";
        assert_eq!(with_charset(declared), declared.as_bytes());
        assert_eq!(with_charset(""), DECLARATION.as_bytes());
    }

    #[test]
    fn long_html_with_letters_at_the_edge_of_the_head() {
        let html = "ş".repeat(HEAD);
        assert!(with_charset(&html).len() > html.len());
    }
}
