//! Lists of files the way file managers put them on the clipboard.

/// The local files in a `text/uri-list`, or in the list of copied files that GNOME, MATE and
/// Xfce file managers use, which starts with the word `copy` or `cut`.
///
/// Links to web pages and files on other computers are left out. So are the rare paths that
/// are not UTF-8 or contain a line break, because a clip stores one path per line.
pub fn paths(list: &str) -> Vec<String> {
    list.lines().filter_map(|line| path(line.trim())).collect()
}

fn path(uri: &str) -> Option<String> {
    let rest = strip_scheme(uri)?;
    let path = match rest.strip_prefix("//") {
        Some(with_host) => {
            let (host, _) = with_host.split_once('/')?;
            if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
                return None;
            }
            &with_host[host.len()..]
        }
        None => rest,
    };
    let path = String::from_utf8(percent_decode(path)).ok()?;
    (path.starts_with('/') && !path.contains(['\n', '\r', '\0'])).then_some(path)
}

fn strip_scheme(uri: &str) -> Option<&str> {
    let (scheme, rest) = uri.split_at_checked("file:".len())?;
    scheme.eq_ignore_ascii_case("file:").then_some(rest)
}

fn percent_decode(text: &str) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        let escaped = match rest {
            [b'%', high, low, ..] => hex(*high).zip(hex(*low)),
            _ => None,
        };
        match escaped {
            Some((high, low)) => {
                decoded.push(high << 4 | low);
                rest = &rest[3..];
            }
            None => {
                decoded.push(*first);
                rest = tail;
            }
        }
    }
    decoded
}

fn hex(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).map(|value| value as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_uri_list() {
        let list = "# comment\r\nfile:///home/ada/a%20b.txt\r\nFILE://localhost/tmp/x\r\nfile:/tmp/y\r\n\r\n";
        assert_eq!(paths(list), ["/home/ada/a b.txt", "/tmp/x", "/tmp/y"]);
    }

    #[test]
    fn reads_the_list_of_a_file_manager() {
        assert_eq!(paths("copy\nfile:///tmp/1\nfile:///tmp/2"), ["/tmp/1", "/tmp/2"]);
        assert_eq!(paths("cut\nfile:///tmp/1"), ["/tmp/1"]);
    }

    #[test]
    fn leaves_out_what_is_no_local_file() {
        for list in [
            "",
            "copy",
            "https://example.com/a",
            "file://",
            "file://server",
            "file://server/share/a",
            "file:relative",
            "file:///tmp/%FF",
            "file:///tmp/a%0Ab",
            "şöyle",
        ] {
            assert_eq!(paths(list), [""; 0], "{list}");
        }
    }

    #[test]
    fn a_stray_percent_sign_stays() {
        assert_eq!(paths("file:///tmp/100%"), ["/tmp/100%"]);
        assert_eq!(paths("file:///tmp/%zz%4"), ["/tmp/%zz%4"]);
    }
}
