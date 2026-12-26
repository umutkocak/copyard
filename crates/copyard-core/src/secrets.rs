//! Spots text that should not lie around in plain sight.

use crate::classify;

/// Why a text counts as sensitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Secret {
    /// A key or token with a known shape, such as a GitHub or AWS key.
    Key,
    /// A PEM private key.
    PrivateKey,
    /// A payment card number that passes the Luhn check.
    Card,
    /// A JSON web token.
    Token,
    /// A single word that looks machine-made, like a generated password.
    Password,
}

/// How far into a long text keys and card numbers are looked for.
const SEARCHED_BYTES: usize = 256 * 1024;

/// How far behind a name or a header its key is looked for.
const KEY_BYTES: usize = 500;

/// Prefers missing a secret over hiding ordinary text.
pub fn detect(text: &str) -> Option<Secret> {
    let text = &text[..text.floor_char_boundary(SEARCHED_BYTES)];
    if has_private_key(text) {
        return Some(Secret::PrivateKey);
    }
    let words = || text.split(|c: char| !is_token_char(c)).map(|word| word.trim_end_matches(['.', '-', '_']));
    if words().any(is_web_token) {
        return Some(Secret::Token);
    }
    if words().any(is_key) || has_named_key(text) {
        return Some(Secret::Key);
    }
    if has_card(text) {
        return Some(Secret::Card);
    }
    is_password(text.trim()).then_some(Secret::Password)
}

/// A PEM block for a private key of any type, with the key in it.
fn has_private_key(text: &str) -> bool {
    let is_line_of_key = |line: &str| line.len() >= 40;
    all_behind(text, "-----BEGIN ").any(|block| {
        block.split_once("PRIVATE KEY").is_some_and(|(kind, key)| {
            !kind.contains('\n') && key.split(|c: char| !is_base64(c)).any(is_line_of_key)
        })
    })
}

/// What stands behind each `start` in the text, no more of it than a key can take up.
fn all_behind<'a>(text: &'a str, start: &'a str) -> impl Iterator<Item = &'a str> {
    text.match_indices(start).map(move |(at, _)| {
        let from = at + start.len();
        &text[from..text.floor_char_boundary(from + KEY_BYTES)]
    })
}

fn is_base64(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '+' | '/')
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')
}

/// Header, content and signature, the first two being JSON: `{"` is `eyJ` in Base64.
fn is_web_token(word: &str) -> bool {
    if !word.starts_with("eyJ") {
        return false;
    }
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() == 3 && parts[1].starts_with("eyJ") && parts.iter().all(|part| part.len() > 9)
}

/// How keys start and how many characters follow at least.
const KEY_STARTS: &[(&str, usize)] = &[
    // GitHub and GitLab
    ("ghp_", 36),
    ("gho_", 36),
    ("ghu_", 36),
    ("ghs_", 36),
    ("ghr_", 36),
    ("github_pat_", 60),
    ("glpat-", 20),
    ("glrt-", 20),
    ("gldt-", 20),
    // AWS and Google
    ("AKIA", 16),
    ("ASIA", 16),
    ("AIza", 35),
    ("GOCSPX-", 28),
    ("ya29.", 60),
    // Slack
    ("xoxb-", 40),
    ("xoxp-", 40),
    ("xoxa-", 40),
    ("xoxr-", 40),
    ("xoxs-", 40),
    ("xapp-", 40),
    // Stripe
    ("sk_live_", 24),
    ("sk_test_", 24),
    ("rk_live_", 24),
    ("rk_test_", 24),
    ("whsec_", 32),
    // OpenAI, Anthropic and others that followed
    ("sk-proj-", 40),
    ("sk-svcacct-", 40),
    ("sk-admin-", 40),
    ("sk-ant-", 40),
    ("sk-or-", 40),
    ("sk-", 48),
    ("gsk_", 48),
    ("xai-", 60),
    ("hf_", 34),
    // Registries and hosts
    ("npm_", 36),
    ("pypi-", 60),
    ("dckr_pat_", 27),
    ("dop_v1_", 64),
    ("shpat_", 32),
    ("figd_", 40),
    ("SG.", 60),
];

fn is_key(word: &str) -> bool {
    if word.len() < 20 {
        return false;
    }
    let Some((start, least)) = KEY_STARTS.iter().find(|(start, _)| word.starts_with(start)) else {
        return false;
    };
    let key = &word[start.len()..];
    // The ones of AWS have a fixed length and no small letters.
    let is_aws = matches!(*start, "AKIA" | "ASIA");
    let fits = if is_aws {
        key.len() == *least && !key.contains(|c: char| c.is_ascii_lowercase())
    } else {
        key.len() >= *least
    };
    fits && !is_placeholder(key)
}

/// `xxxxxxxx`, `your-key-here`, `EXAMPLE`: from a manual, not a real key. The same goes for
/// names made of words, such as `npm_package_dependencies_left_pad_1`.
fn is_placeholder(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    let has_word =
        ["example", "xxxx", "your", "....", "0000000", "1234567890"].iter().any(|word| lower.contains(word));
    let longest = key.split(['-', '_', '.', '/']).max_by_key(|part| part.len()).unwrap_or(key);
    let is_random = disorder(longest) > 0 || longest.bytes().all(|byte| byte.is_ascii_hexdigit());
    has_word || !is_random || !key.contains(|c: char| c.is_ascii_digit()) || distinct(key) < 8
}

fn distinct(word: &str) -> usize {
    let mut seen = [false; 256];
    word.bytes().filter(|byte| !std::mem::replace(&mut seen[usize::from(*byte)], true)).count()
}

/// Keys without a shape of their own, by what stands in front of them.
const KEY_NAMES: &[(&str, usize)] = &[
    ("aws_secret_access_key", 40),
    ("AWS_SECRET_ACCESS_KEY", 40),
    ("hooks.slack.com/services/", 40),
    ("discord.com/api/webhooks/", 60),
    (";AccountKey=", 80),
];

fn has_named_key(text: &str) -> bool {
    KEY_NAMES.iter().any(|(name, least)| {
        all_behind(text, name).any(|behind| {
            let value = behind.trim_start_matches([' ', '=', ':', '"', '\'']);
            let end = value.find(|c: char| !is_base64(c) && !matches!(c, '-' | '_')).unwrap_or(value.len());
            end >= *least && !is_placeholder(&value[..end])
        })
    })
}

/// A card number that is the whole text, or one in groups anywhere in it. A long number in
/// a text could also be an order or a parcel.
fn has_card(text: &str) -> bool {
    let whole = text.trim();
    if whole.len() < 20 && whole.bytes().all(|byte| byte.is_ascii_digit()) {
        return is_card(whole);
    }
    let is_part = |c: char| c.is_ascii_digit() || matches!(c, ' ' | '-');
    text.split(|c: char| !is_part(c)).filter(|run| run.len() >= 16).any(|run| {
        let groups: Vec<&str> = run.split([' ', '-']).filter(|group| !group.is_empty()).collect();
        let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
        // Date and check number may follow. More groups of four would be an IBAN.
        let ends: &[usize] = match lengths.as_slice() {
            [4, 4, 4, 4, 3, ..] => &[4, 5],
            [4, 4, 4, 4] | [4, 4, 4, 4, 1..=2, ..] => &[4],
            [4, 6, 4 | 5] | [4, 6, 4 | 5, 1..=4, ..] => &[3],
            _ => &[],
        };
        ends.iter().any(|end| is_card(&groups[..*end].concat()))
    })
}

/// Whether digits are a number that Visa, Mastercard, American Express, Discover, Diners
/// Club, JCB, UnionPay or Troy could have given out.
fn is_card(digits: &str) -> bool {
    let start = |length: usize| digits.get(..length).and_then(|start| start.parse::<u32>().ok()).unwrap_or(0);
    let is_diners = matches!(start(3), 300..=305) || matches!(start(2), 36 | 38 | 39);
    let is_known = match digits.len() {
        13 | 19 => start(1) == 4 || digits.len() == 19 && start(2) == 62,
        14 => is_diners,
        15 => matches!(start(2), 34 | 37),
        16 => {
            start(1) == 4
                || is_diners
                || matches!(start(2), 51..=55 | 62 | 65)
                || matches!(start(3), 644..=649)
                || matches!(start(4), 2221..=2720 | 3528..=3589 | 6011 | 9792)
        }
        _ => false,
    };
    is_known && passes_luhn(digits) && distinct(digits) > 1
}

fn passes_luhn(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .rev()
        .map(|byte| u32::from(byte - b'0'))
        .enumerate()
        .map(|(index, digit)| match index % 2 {
            0 => digit,
            _ => digit * 2 / 10 + digit * 2 % 10,
        })
        .sum();
    sum.is_multiple_of(10)
}

/// Whether a word looks thrown together, whatever it is for.
pub(crate) fn looks_random(word: &str) -> bool {
    disorder(word) > 4
}

/// Whether one word is mixed the way password managers and token generators do it.
fn is_password(word: &str) -> bool {
    if !(10..=64).contains(&word.len()) || !word.bytes().all(|byte| byte.is_ascii_graphic()) {
        return false;
    }
    if is_apple_password(word) {
        return true;
    }
    let has = |is_kind: fn(&u8) -> bool| word.as_bytes().iter().any(is_kind);
    let is_mark = |byte: &u8| byte.is_ascii_punctuation() && !b"-_.".contains(byte);
    let is_long = word.len() >= 12 || word.as_bytes()[1..word.len() - 1].iter().any(is_mark);
    has(u8::is_ascii_lowercase)
        && has(u8::is_ascii_uppercase)
        && is_long
        && looks_random(word)
        && !is_format(word)
}

/// `cubxi6-hibnoq-Vyfdob`: three groups of six with one capital and one digit.
fn is_apple_password(word: &str) -> bool {
    let count = |is_kind: fn(&u8) -> bool| word.bytes().filter(is_kind).count();
    let groups: Vec<&str> = word.split('-').collect();
    groups.len() == 3
        && groups
            .iter()
            .all(|group| group.len() == 6 && group.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        && count(u8::is_ascii_uppercase) == 1
        && count(u8::is_ascii_digit) == 1
}

/// How much a word looks thrown together, from what stands next to what in it. Names,
/// words and numbers in any combination stay below zero, or not far above. The points come
/// from a comparison of 90,000 words in documents and sources with random ones.
fn disorder(word: &str) -> i32 {
    let kind = |byte: u8| match byte {
        b'a'..=b'z' => 'a',
        b'A'..=b'Z' => 'A',
        b'0'..=b'9' => '0',
        b'-' | b'_' | b'.' => '-',
        _ => '!',
    };
    let points = |pair: &[u8]| match (kind(pair[0]), kind(pair[1])) {
        ('a', 'A') => 4,
        ('a' | 'A', 'a' | 'A') if is_usual_pair(pair) => -2,
        ('a' | 'A', 'a' | 'A') => 2,
        ('0', '0') => -3,
        ('0', 'a' | 'A') | ('a' | 'A', '0') => 3,
        ('-' | '!', '-' | '!') => -2,
        ('-', _) | (_, '-') => 0,
        _ => 1,
    };
    word.as_bytes().windows(2).map(points).sum()
}

/// Letters that often follow `a`, `b`, `c` and so on in English, Turkish and in names in code.
const USUAL_PAIRS: [&str; 26] = [
    "abcdfghiklmnprstuvwxyz",
    "aeilorsuy",
    "acehiklorstuy",
    "abcdeilorsu",
    "abcdefghiklmnopqrstuvwxy",
    "aefilortu",
    "aehilnorsu",
    "aeiort",
    "abcdefgklmnoprstvz",
    "ae",
    "aeilos",
    "adeilmostuy",
    "abeilmopsu",
    "acdefgiklmnopstuv",
    "abcdfgiklmnoprstuvw",
    "aehiloprstu",
    "u",
    "acdefgiklmnoprstuvy",
    "acehiklmopstuy",
    "acdefhilmoprstuy",
    "abcdeilmnprst",
    "aeio",
    "aeino",
    "pt",
    "aeimnopst",
    "aei",
];

fn is_usual_pair(letters: &[u8]) -> bool {
    let first = usize::from(letters[0].to_ascii_lowercase() - b'a');
    USUAL_PAIRS[first].as_bytes().contains(&letters[1].to_ascii_lowercase())
}

/// Things that can be as mixed as a password but have a format: links, paths, files, code,
/// ids, chemical formulas, encoded text and the like.
fn is_format(word: &str) -> bool {
    let is_file = word.rsplit_once('.').is_some_and(|(_, ending)| {
        (2..5).contains(&ending.len())
            && ending.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    });
    // Base64 has slashes too. What ends in `=` or is as long as a secret key of AWS is no path.
    let is_path = word.contains('\\') || word.contains('/') && !word.ends_with('=') && word.len() != 40;
    let is_pair = |open: char, close: char| word.find(open).is_some_and(|at| word[at..].contains(close));
    let is_code = is_pair('(', ')') || is_pair('[', ']') || is_pair('{', '}') || is_pair('<', '>');
    // Ids such as `cus_NffrFeUfNV2Hib` and values such as `color:#E0E0E0`.
    let is_named = word.split_once(['_', '=', ':']).is_some_and(|(name, _)| {
        (1..12).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_lowercase())
    });
    let has_only = |letters: &str| {
        !word.contains(|c: char| c.is_ascii_alphabetic() && !letters.contains(c.to_ascii_lowercase()))
    };
    let is_hex = has_only("abcdefx");
    let is_vector_path = has_only("mlhvcsqtaz");
    let is_formula =
        word.as_bytes().windows(2).all(|pair| !pair[1].is_ascii_lowercase() || pair[0].is_ascii_uppercase());
    // `%20` in links and `%Y-%m-%d` for dates.
    let has_escapes = word.matches('%').count() > 2;
    is_file
        || is_path
        || is_code
        || is_named
        || is_hex
        || is_vector_path
        || is_formula
        || has_escapes
        || classify::is_link(word)
        || classify::is_email(word)
        || is_encoded_text(word)
}

/// Whether a word is Base64 for something that can be read.
fn is_encoded_text(word: &str) -> bool {
    let mut decoded = Vec::with_capacity(word.len());
    let (mut bits, mut count) = (0_u32, 0);
    for byte in word.trim_end_matches('=').bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return false,
        };
        bits = bits << 6 | u32::from(value);
        count += 6;
        if count >= 8 {
            count -= 8;
            decoded.push((bits >> count) as u8);
        }
    }
    std::str::from_utf8(&decoded).is_ok_and(|text| !text.contains(char::is_control))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::Transform;

    const LETTERS_AND_DIGITS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

    /// Rolls the same strings on every run. None of them is a real key.
    struct Dice(u64);

    impl Dice {
        fn below(&mut self, limit: usize) -> usize {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 33) as usize % limit
        }

        fn word(&mut self, alphabet: &str, length: usize) -> String {
            (0..length).map(|_| char::from(alphabet.as_bytes()[self.below(alphabet.len())])).collect()
        }

        /// Like a password manager: every kind of character is in it.
        fn password(&mut self, marks: &str, length: usize) -> String {
            let alphabet = format!("{LETTERS_AND_DIGITS}{marks}");
            loop {
                let word = self.word(&alphabet, length);
                let has = |is_kind: fn(&u8) -> bool| word.as_bytes().iter().any(is_kind);
                if has(u8::is_ascii_lowercase) && has(u8::is_ascii_uppercase) && has(u8::is_ascii_digit) {
                    return word;
                }
            }
        }
    }

    fn base64(text: &str) -> String {
        Transform::Base64Encode.apply(text).unwrap()
    }

    fn pem(kind: &str) -> String {
        let body = Dice(3).word(LETTERS_AND_DIGITS, 64);
        ["-----BEGIN ", kind, " KEY-----\n", &body, "\n", &body, "\n-----END ", kind, " KEY-----\n"].concat()
    }

    #[test]
    fn keys_with_a_known_shape() {
        let mut dice = Dice(1);
        for (start, least) in KEY_STARTS {
            let alphabet = if matches!(*start, "AKIA" | "ASIA") {
                "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567"
            } else {
                LETTERS_AND_DIGITS
            };
            let key = format!("{start}{}", dice.word(alphabet, *least));
            for text in [
                key.clone(),
                format!("export TOKEN=\"{key}\"\n"),
                format!("Anahtar bu: {key}. Kimseye verme!"),
            ] {
                assert_eq!(detect(&text), Some(Secret::Key), "{start}");
            }
        }
    }

    #[test]
    fn keys_known_by_their_name() {
        let mut dice = Dice(2);
        let secret = dice.word(LETTERS_AND_DIGITS, 40);
        for text in [
            format!("[default]\naws_secret_access_key = {secret}\n"),
            format!("AWS_SECRET_ACCESS_KEY=\"{secret}\""),
            format!(
                "curl -X POST https://hooks.slack.com/services/{}/{}/{secret}",
                "T01AB2CD3EF", "B04GH5IJ6KL"
            ),
            format!("https://discord.com/api/webhooks/914270365118203947/{secret}{secret}"),
            format!("AccountName=demo;AccountKey={secret}{secret}1a2b==;EndpointSuffix=core.windows.net"),
        ] {
            assert_eq!(detect(&text), Some(Secret::Key), "{text}");
        }
    }

    #[test]
    fn names_and_placeholders_are_no_keys() {
        for text in [
            "ghp_xxxxxxxxxxxxxxxxxxxx_xxxxxxxxxxxxxxx1",
            "sk-ant-your-key-goes-here-0123456789012345678901234567",
            "export GITHUB_TOKEN=ghp_YOUR_TOKEN",
            "npm_package_dependencies_typescript_eslint_parser_8",
            "sk-fading-circle sk-circle12 sk-spinner",
            "aws_secret_access_key = \"<your secret key>\"",
            "AKIA is how access keys of AWS start",
            "The prefixes are ghp_, gho_ and github_pat_.",
        ] {
            assert_eq!(detect(text), None, "{text}");
        }
        let example = format!("AWS_ACCESS_KEY_ID={}", ["AKIA", "IOSFODNN7", "EXAMPLE"].concat());
        assert_eq!(detect(&example), None);
    }

    #[test]
    fn private_keys() {
        for kind in ["PRIVATE", "RSA PRIVATE", "EC PRIVATE", "OPENSSH PRIVATE", "ENCRYPTED PRIVATE"] {
            assert_eq!(detect(&pem(kind)), Some(Secret::PrivateKey), "{kind}");
            assert_eq!(
                detect(&format!("server.key:\n\n{}\nthanks", pem(kind))),
                Some(Secret::PrivateKey),
                "{kind}"
            );
        }
        assert_eq!(detect(&pem("PUBLIC")), None);
        let header = pem("PRIVATE").lines().next().unwrap().to_owned();
        assert_eq!(detect(&format!("The file starts with {header} and is in PEM format.")), None);
        assert_eq!(detect("PRIVATE KEY"), None);
    }

    #[test]
    fn web_tokens() {
        let part = |text: &str| base64(text).trim_end_matches('=').to_owned();
        let head = part(r#"{"alg":"HS256","typ":"JWT"}"#);
        let token = format!(
            "{head}.{}.{}",
            part(r#"{"sub":"42","name":"Test"}"#),
            Dice(4).word(LETTERS_AND_DIGITS, 43)
        );
        assert_eq!(detect(&token), Some(Secret::Token));
        assert_eq!(detect(&format!("Authorization: Bearer {token}")), Some(Secret::Token));
        assert_eq!(
            detect(&format!("{{\"access_token\": \"{token}\", \"expires_in\": 3600}}")),
            Some(Secret::Token)
        );
        assert_eq!(detect(&format!("A token starts with {head} in most cases.")), None);
    }

    /// The numbers are the ones that payment services publish for tests.
    #[test]
    fn payment_cards() {
        for text in [
            "4242424242424242",
            "4111 1111 1111 1111",
            "4111-1111-1111-1111\n",
            "5555 5555 5555 4444 12/34 123",
            "Kart: 2223 0031 2200 3222, SKT 12/34",
            "3782 822463 10005",
            "378282246310005",
            "6011 1111 1111 1117",
            "3056 9300 0902 0004",
            "3622 720627 1667",
            "3566 0020 2036 0505",
            "6200 0000 0000 0005",
            "6205 5000 0000 0000 004",
            "9792 0300 0000 0000",
        ] {
            assert_eq!(detect(text), Some(Secret::Card), "{text}");
        }
        for text in [
            "4242424242424241",
            "4111 1111 1111 1112",
            "1234 5678 9012 3456",
            "0000 0000 0000 0000",
            "Order 4242424242424242 has shipped",
            "TR33 0006 1005 1978 6457 8413 26",
            "TR330006100519786457841326",
            "DE89 3704 0044 0532 0130 00",
            "490154203237518",
            "+90 532 123 45 67",
            "2026-12-25 10:30:00",
            "20261225103000",
            "8690504012345",
            "978-3-16-148410-0",
            "1111 2222 3333 4444 5555 6666",
        ] {
            assert_eq!(detect(text), None, "{text}");
        }
    }

    #[test]
    fn generated_passwords() {
        let mut dice = Dice(5);
        for (marks, length, least) in [
            ("", 14, 90),
            ("", 16, 93),
            ("", 20, 96),
            ("", 32, 99),
            ("", 64, 99),
            ("-_.:!", 15, 87),
            ("-_", 22, 94),
            ("-_", 43, 97),
            ("!@#$%^&*", 14, 88),
            ("!@#$%^&*.-_", 20, 93),
            ("!#%+:=?@!#%+:=?@", 24, 92),
        ] {
            let found =
                (0..1000).filter(|_| detect(&dice.password(marks, length)) == Some(Secret::Password)).count();
            assert!(found >= least * 10, "{found} of 1000 with {length} characters and {marks:?}");
        }
    }

    #[test]
    fn passwords_and_secrets_of_other_shapes() {
        for text in ["xK9#mQ2$vL7!pR", "  T7rWq2ZpXk9LmBv4\n", "cubxi6-hibnoq-Vyfdob"] {
            assert_eq!(detect(text), Some(Secret::Password), "{text}");
        }
        // 32 random bytes in Base64, and a secret key of AWS.
        let mut dice = Dice(8);
        let mut part = |length| dice.word(LETTERS_AND_DIGITS, length);
        for text in [
            format!("{}/{}+{}=", part(14), part(13), part(14)),
            format!("{}/{}+{}", part(12), part(13), part(13)),
        ] {
            assert_eq!(detect(&text), Some(Secret::Password), "{text}");
        }
    }

    #[test]
    fn words_with_an_order_are_no_passwords() {
        for text in [
            // Ids and hashes
            "550e8400-e29b-41d4-a716-446655440000",
            "{21EC2020-3AEA-4069-A2DD-08002B30309D}",
            "d41d8cd98f00b204e9800998ecf8427e",
            "da39a3ee5e6b4b0d3255bfef95601890afd80709",
            "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855",
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
            "00:1A:2b:3C:4d:5E",
            "2001:0db8:85a3:0000:0000:8a2e:0370:7334",
            "cus_NffrFeUfNV2Hib",
            "dQw4w9WgXcQ",
            // Versions, dates and codes
            "v2.3.1-beta.4+Build77",
            "1.96.0-nightly.2026",
            "2026-12-25T10:30:00Z",
            "2026-12-25T10:30:00.000+03:00",
            "TR330006100519786457841326",
            "TR-2024-000123456",
            "ABCDE-12345-FGHIJ-67890-KLMNO",
            "PNR:X7KQ2M",
            "UyeNo:48213Ankara",
            "SM-G991B/DS",
            "WH-1000XM5-Black",
            "MacBookPro18,3",
            "iPhone15ProMax256GB",
            "RTX4070TiSuper",
            "Win11Pro22H2-x64",
            "Dell-XPS-13-9310",
            "Core-i9-14900KS",
            "Ryzen9-7950X3D",
            "Peugeot3008GT-1.5BlueHDi",
            // Files, paths, links and addresses
            "IMG_20240315_142530.jpg",
            "Rapor_2024-03_SonHali.docx",
            "WhatsApp-Image-2024-03-15.jpeg",
            "Qt6XmlPatterns.dll",
            "x86_64-pc-windows-msvc",
            "C:\\Users\\Ayse\\AppData\\Local\\Tmp7xQ",
            "/usr/lib/x86_64-linux-gnu/libQt6Core.so.6",
            "Xk7Rm2/Qp9Zt4/Vb3Wn8",
            "https://example.com/aB3xY9zQ?id=Qk7zP2mW",
            "youtube.com/watch?v=dQw4w9WgXcQ",
            "Ayse.Yilmaz42@Example.com",
            "xQ7zT2kW9@example.com",
            "@UserName_1990",
            "#BlackFriday2024",
            // Names in code and code
            "getElementById",
            "XMLHttpRequest",
            "parseHTML5Document",
            "kCGEventSourceStateHID",
            "ID3D11DeviceContext4",
            "std::collections::HashMap",
            "Microsoft.Extensions.DependencyInjection",
            "TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256",
            "ECDHE-RSA-AES128-GCM-SHA256",
            "Vec<Option<String>>",
            "useState<string>()",
            "document.querySelector('#app')",
            "color:#E0E0E0",
            "linear-gradient(90deg,#FFaa00,#00aaFF)",
            "^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+$",
            "+%Y%m%d-%H%M%S",
            "M10,10L20,20h30v-5c2,4z",
            "Ctrl+Shift+Alt+F12",
            "glm::vec3(1.0f,2.5f,3.0f)",
            "https%3A%2F%2Fexample.com%2FcB7",
            "Merhaba%20D%C3%BCnya%21",
            // Words, sums and formulas
            "HelloWorld123456",
            "Istanbul2024!",
            "Fenerbahce1907!",
            "Rechtsschutzversicherung2024!",
            "Cekoslovakyalilastiramadiklarimizdanmisiniz",
            "Harikaaaaaaaaa!!!",
            "Hahahahahaha:D",
            "f(x)=3x^2+2x-7",
            "KDV%20:1.234,50TL",
            "Fe2O3+3H2SO4=Fe2(SO4)3+3H2O",
            "Ca2+HCO3+NaCl=NaHCO3",
            // Text in Base64
            "SGVsbG8gV29ybGQ=",
            "TWVyaGFiYSBEw7xueWEsIG5hc8SxbHPEsW4/",
            // More than one word, other letters
            "xK9#mQ2$vL7!pR is my password",
            "Şifre1234Değiştirildi!",
            "密码Xk9mQ2vL7pRt",
            "😀Xk9mQ2vL7pRt",
        ] {
            assert_eq!(detect(text), None, "{text}");
        }
    }

    #[test]
    fn short_empty_and_long_texts() {
        for text in ["", " ", "\n", "a", "Xk9#mQ2$v", "é"] {
            assert_eq!(detect(text), None, "{text:?}");
        }
        let long = "Merhaba dünya, bugün hava çok güzel. ".repeat(20_000);
        assert_eq!(detect(&long), None);
        let key = format!("{}{}", "ghp_", Dice(6).word(LETTERS_AND_DIGITS, 36));
        assert_eq!(detect(&format!("{key} {long}")), Some(Secret::Key));
        // These would take seconds if each name were compared with all the text behind it.
        for piece in ["-----BEGIN PRIVATE KEY-----", "PRIVATE KEY ", "aws_secret_access_key", "4111 1111 "] {
            assert_eq!(detect(&piece.repeat(10_000)), None, "{piece}");
        }
        assert_eq!(detect(&Dice(7).word(LETTERS_AND_DIGITS, 65)), None);
    }
}
