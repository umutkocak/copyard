//! The `HTML Format` of the Windows clipboard: a small header with byte offsets, then a
//! page with the copied part marked in it.

/// What was copied, taken out of the page around it.
#[derive(Debug, PartialEq, Eq)]
pub struct Parsed {
    /// Begins with the `<style>` elements of the page, if it has any.
    pub fragment: String,
    /// The address of the page, when it is one on the web.
    pub source_url: Option<String>,
}

const START_MARK: &[u8] = b"<!--StartFragment";
const END_MARK: &[u8] = b"<!--EndFragment";

const STYLE: &str = "<style";
const STYLE_END: &str = "</style>";

/// Reads the format. Programs often get the offsets wrong, for example by counting
/// characters, so the comments that mark the fragment count first and the offsets second.
pub fn parse(data: &[u8]) -> Option<Parsed> {
    let data = data.split(|byte| *byte == 0).next()?;
    let header = Header::read(data);
    let start = after_start_mark(data)
        .or(header.offset("StartFragment").filter(|start| is_position(data, *start, header.length)))
        .unwrap_or(header.length);
    let end = find_last(data, END_MARK)
        .or(header.offset("EndFragment").filter(|end| is_position(data, *end, header.length)))
        .filter(|end| *end >= start)
        .unwrap_or(data.len());

    let fragment = String::from_utf8_lossy(&data[start..end]).trim().to_owned();
    if fragment.is_empty() {
        return None;
    }
    let source_url = header
        .value("SourceURL")
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
        .map(str::to_owned);
    let before = &data[..start];
    Some(Parsed { fragment: styles(before) + &with_table(fragment, before), source_url })
}

struct Header<'a> {
    fields: Vec<(&'a str, &'a str)>,
    /// Bytes until the page begins.
    length: usize,
}

impl<'a> Header<'a> {
    fn read(data: &'a [u8]) -> Header<'a> {
        const NAMES: [&str; 8] = [
            "Version",
            "StartHTML",
            "EndHTML",
            "StartFragment",
            "EndFragment",
            "StartSelection",
            "EndSelection",
            "SourceURL",
        ];
        let mut fields = Vec::new();
        let mut length = 0;
        for line in data.split_inclusive(|byte| *byte == b'\n') {
            let field = std::str::from_utf8(line).ok().and_then(|line| line.split_once(':'));
            let Some((name, value)) = field.filter(|(name, _)| NAMES.contains(name)) else {
                break;
            };
            fields.push((name, value.trim()));
            length += line.len();
        }
        Header { fields, length }
    }

    fn value(&self, name: &str) -> Option<&'a str> {
        self.fields.iter().find(|(field, _)| *field == name).map(|(_, value)| *value)
    }

    fn offset(&self, name: &str) -> Option<usize> {
        self.value(name)?.parse().ok()
    }
}

/// Whether an offset lies in the page and not inside a character.
fn is_position(data: &[u8], offset: usize, page: usize) -> bool {
    let inside_character = data.get(offset).is_some_and(|byte| byte & 0xc0 == 0x80);
    (page..=data.len()).contains(&offset) && !inside_character
}

fn after_start_mark(data: &[u8]) -> Option<usize> {
    let mark = find(data, START_MARK)? + START_MARK.len();
    Some(mark + find(&data[mark..], b"-->")? + 3)
}

fn find(data: &[u8], wanted: &[u8]) -> Option<usize> {
    data.windows(wanted.len()).position(|window| window == wanted)
}

fn find_last(data: &[u8], wanted: &[u8]) -> Option<usize> {
    data.windows(wanted.len()).rposition(|window| window == wanted)
}

/// Excel puts the start mark behind the `<table>` tag, so its fragment is a loose set of
/// rows that no program would read as a table. This puts the tag back.
fn with_table(fragment: String, before: &[u8]) -> String {
    const PARTS: [&str; 9] = ["caption", "col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr"];
    let first_tag = fragment.strip_prefix('<').unwrap_or_default();
    let end = first_tag.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(first_tag.len());
    if !PARTS.contains(&first_tag[..end].to_ascii_lowercase().as_str()) {
        return fragment;
    }
    let table = find_last(before, b"<table")
        .and_then(|start| before[start..].split_inclusive(|byte| *byte == b'>').next())
        .and_then(|tag| std::str::from_utf8(tag).ok())
        .filter(|tag| tag.ends_with('>'))
        .unwrap_or("<table>");
    format!("{table}{fragment}</table>")
}

/// Office describes the look of cells and paragraphs in the head of the page, and the copied
/// part only names these descriptions. Nothing else of the head is kept: it tells where the
/// document lies on the disk.
fn styles(before: &[u8]) -> String {
    let mut styles = String::new();
    let mut rest = before;
    while let Some(start) = find_tag(rest, STYLE) {
        let Some(length) = find_tag(&rest[start..], STYLE_END) else {
            break;
        };
        let end = start + length + STYLE_END.len();
        styles.push_str(&String::from_utf8_lossy(&rest[start..end]));
        rest = &rest[end..];
    }
    styles
}

/// Separates what [`styles`] put in front of the fragment.
fn split_styles(html: &str) -> (&str, &str) {
    let mut fragment = html;
    while find_tag(fragment.as_bytes(), STYLE) == Some(0)
        && let Some(end) = find_tag(fragment.as_bytes(), STYLE_END)
    {
        fragment = &fragment[end + STYLE_END.len()..];
    }
    html.split_at(html.len() - fragment.len())
}

/// Tags can be written in capital letters.
fn find_tag(data: &[u8], tag: &str) -> Option<usize> {
    data.windows(tag.len()).position(|window| window.eq_ignore_ascii_case(tag.as_bytes()))
}

/// Wraps a fragment for the clipboard.
pub fn build(html: &str) -> Vec<u8> {
    const AFTER: &str = "<!--EndFragment-->\r\n</body>\r\n</html>";
    let (styles, fragment) = split_styles(html);
    let head = match styles {
        "" => String::new(),
        styles => format!("<head>\r\n{styles}\r\n</head>\r\n"),
    };
    let before = format!("<html>\r\n{head}<body>\r\n<!--StartFragment-->");
    let header = |start_html: usize| {
        let start = start_html + before.len();
        let end = start + fragment.len();
        format!(
            "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{:010}\r\n\
             StartFragment:{start:010}\r\nEndFragment:{end:010}\r\n",
            end + AFTER.len(),
        )
    };
    // The numbers have a fixed width, so the first try tells how long the header is.
    let header = header(header(0).len());
    [&header, &before, fragment, AFTER, "\0"].concat().into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fragment(data: &str) -> Option<String> {
        parse(data.as_bytes()).map(|parsed| parsed.fragment)
    }

    #[test]
    fn reads_what_a_browser_writes() {
        let data = "Version:0.9\r\nStartHTML:0000000152\r\nEndHTML:0000000260\r\n\
            StartFragment:0000000188\r\nEndFragment:0000000224\r\n\
            SourceURL:https://example.org/a?b=c:d\r\n<html>\r\n<body>\r\n\
            <!--StartFragment--><b>çok güzel</b><!--EndFragment-->\r\n</body>\r\n</html>\0garbage";
        let parsed = parse(data.as_bytes()).unwrap();
        assert_eq!(parsed.fragment, "<b>çok güzel</b>");
        assert_eq!(parsed.source_url.as_deref(), Some("https://example.org/a?b=c:d"));
    }

    #[test]
    fn what_is_built_reads_back() {
        for text in ["<b>x</b>", "ğüşiöç 🙂", "a\r\nb", "<p>one</p><p>two</p>"] {
            let data = build(text);
            let header = Header::read(&data);
            let (start, end) =
                (header.offset("StartFragment").unwrap(), header.offset("EndFragment").unwrap());
            assert_eq!(&data[start..end], text.as_bytes());
            let (start, end) = (header.offset("StartHTML").unwrap(), header.offset("EndHTML").unwrap());
            assert!(data[start..].starts_with(b"<html>"));
            assert!(data[..end].ends_with(b"</html>"));
            assert_eq!(end + 1, data.len());
            assert_eq!(fragment(std::str::from_utf8(&data).unwrap()).as_deref(), Some(text));
        }
    }

    #[test]
    fn offsets_help_when_the_marks_are_missing() {
        let page = "<p>one</p><p>two</p>";
        let header = |start: usize, end: usize| {
            format!("Version:0.9\r\nStartFragment:{start:04}\r\nEndFragment:{end:04}\r\n")
        };
        let page_start = header(0, 0).len();
        let data = format!("{}{page}", header(page_start + 10, page_start + 20));
        assert_eq!(fragment(&data).as_deref(), Some("<p>two</p>"));
    }

    #[test]
    fn wrong_offsets_never_panic() {
        let numbers =
            ["-1", "0", "5", "40", "999999", "18446744073709551615", "99999999999999999999", "x", ""];
        for start in numbers {
            for end in numbers {
                let data =
                    format!("Version:0.9\r\nStartFragment:{start}\r\nEndFragment:{end}\r\n<i>ışık</i>");
                for cut in 0..data.len() {
                    let _ = parse(&data.as_bytes()[..cut]);
                }
                assert!(fragment(&data).is_some(), "{start} {end}");
            }
        }
    }

    #[test]
    fn marks_win_over_offsets_that_count_characters() {
        // The offsets are too small, as if every letter took one byte.
        let data = "Version:0.9\r\nStartFragment:0000000080\r\nEndFragment:0000000090\r\n\
            <html><body>ığüşöçİ<!--StartFragment -->ığüşöçİ<!--EndFragment --></body></html>";
        assert_eq!(fragment(data).as_deref(), Some("ığüşöçİ"));
    }

    #[test]
    fn the_outermost_marks_count() {
        let data =
            "Version:0.9\r\n<!--StartFragment-->a<!--StartFragment-->b<!--EndFragment-->c<!--EndFragment-->";
        assert_eq!(fragment(data).as_deref(), Some("a<!--StartFragment-->b<!--EndFragment-->c"));
    }

    #[test]
    fn excel_rows_get_their_table_back() {
        let data = "Version:1.0\r\n<html><body><table border=0 width=64>\r\n<!--StartFragment-->\r\n \
            <col width=64>\r\n <tr><td>1</td></tr>\r\n<!--EndFragment-->\r\n</table></body></html>";
        let expected = "<table border=0 width=64><col width=64>\r\n <tr><td>1</td></tr></table>";
        assert_eq!(fragment(data).as_deref(), Some(expected));
        assert_eq!(fragment("<TR><td>1</td></TR>").as_deref(), Some("<table><TR><td>1</td></TR></table>"));
        assert_eq!(fragment("<track>").as_deref(), Some("<track>"));
    }

    #[test]
    fn cells_keep_their_styles() {
        let copied = "Version:1.0\r\n<html><head>\r\n\
            <link rel=File-List href=\"file:///C:/Users/ada/filelist.xml\">\r\n\
            <style>\r\n<!--\r\n.xl65\r\n\t{mso-number-format:\"\\@\";\r\n\tbackground:yellow;}\r\n-->\r\n</style>\r\n\
            <STYLE>td {color:red}</STYLE></head><body><table border=0>\r\n<!--StartFragment-->\r\n \
            <tr><td class=xl65>00123</td></tr>\r\n<!--EndFragment-->\r\n</table></body></html>";
        let kept = fragment(copied).unwrap();
        assert!(!kept.contains("ada"));

        let pasted = String::from_utf8(build(&kept)).unwrap();
        let (head, body) = pasted.split_once("<body>").unwrap();
        assert!(head.contains("background:yellow") && head.contains("color:red"), "{head}");
        assert_eq!(
            body.split("<!--").nth(1),
            Some("StartFragment--><table border=0><tr><td class=xl65>00123</td></tr></table>")
        );
        assert_eq!(fragment(&pasted).as_deref(), Some(kept.as_str()));
    }

    #[test]
    fn a_style_without_an_end_is_part_of_the_text() {
        assert_eq!(split_styles("<style>a"), ("", "<style>a"));
        assert_eq!(split_styles("<style></style>a"), ("<style></style>", "a"));
        assert_eq!(split_styles("a<style></style>"), ("", "a<style></style>"));
        assert_eq!(
            fragment("Version:0.9\r\n<style>a<!--StartFragment-->b<!--EndFragment-->").as_deref(),
            Some("b")
        );
    }

    #[test]
    fn only_web_addresses_are_a_source() {
        for url in ["about:blank", "file:///C:/secret.docx", "chrome://settings", ""] {
            let data = format!("Version:0.9\r\nSourceURL:{url}\r\n<b>x</b>");
            assert_eq!(parse(data.as_bytes()).unwrap().source_url, None, "{url}");
        }
    }

    #[test]
    fn nothing_copied_is_none() {
        for data in
            ["", "\0", "Version:0.9\r\n", "Version:0.9\r\n<!--StartFragment--> \r\n<!--EndFragment-->"]
        {
            assert_eq!(parse(data.as_bytes()), None, "{data}");
        }
    }

    #[test]
    fn broken_utf8_is_repaired() {
        let parsed = parse(b"Version:0.9\r\n<!--StartFragment-->a\xffb<!--EndFragment-->").unwrap();
        assert_eq!(parsed.fragment, "a\u{fffd}b");
    }
}
