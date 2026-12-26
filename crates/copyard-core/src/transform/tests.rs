use super::*;

/// Asserts what an action makes of each text.
fn check(action: Transform, samples: &[(&str, &str)]) {
    for (text, expected) in samples {
        assert_eq!(action.apply(text).as_deref(), Ok(*expected), "{action:?} of {text:?}");
    }
}

fn check_errors(action: Transform, error: TransformError, texts: &[&str]) {
    for text in texts {
        assert_eq!(action.apply(text).as_ref(), Err(&error), "{action:?} of {text:?}");
    }
}

/// Asserts which of the actions a menu offers for a text.
fn check_menu(text: &str, expected: &[Transform]) {
    let offered: Vec<_> = Transform::ALL.iter().copied().filter(|action| action.suits(text)).collect();
    assert_eq!(offered, expected, "for {text:?}");
}

#[test]
fn the_menu_has_every_action_once() {
    let actions: HashSet<_> = Transform::ALL.iter().collect();
    // The last action of the enum, counted from zero.
    assert_eq!(actions.len(), Transform::StripTracking as usize + 1);
    assert_eq!(actions.len(), Transform::ALL.len());

    let labels: HashSet<_> = Transform::ALL.iter().map(|action| action.label()).collect();
    assert_eq!(labels.len(), Transform::ALL.len());
    for label in labels {
        let small = |word: &str| word == word.to_lowercase() || matches!(word, "JSON" | "Base64" | "URL");
        assert!(label.starts_with(char::is_uppercase) && label.split(' ').skip(1).all(small), "{label}");
    }

    let mut sections: Vec<_> = Transform::ALL.iter().map(|action| action.section()).collect();
    sections.dedup();
    assert_eq!(sections, ["Case", "Lines", "Clean up", "Convert"]);
}

#[test]
fn upper_and_lower_case() {
    check(
        Transform::Upper,
        &[
            ("", ""),
            ("Hello, World 1!", "HELLO, WORLD 1!"),
            ("title in english", "TITLE IN ENGLISH"),
            ("istanbul ığdır", "İSTANBUL IĞDIR"),
            ("ne güzel bir gün", "NE GÜZEL BİR GÜN"),
            ("için", "İÇİN"),
            ("şimdi", "ŞİMDİ"),
            ("für immer", "FÜR IMMER"),
            ("Grüße aus Köln in die Türkei", "GRÜSSE AUS KÖLN IN DIE TÜRKEI"),
            ("ça va bien, merci", "ÇA VA BIEN, MERCI"),
            ("serviço rápido", "SERVIÇO RÁPIDO"),
            ("çilek", "ÇİLEK"),
            ("güncel bilgi", "GÜNCEL BİLGİ"),
            ("ştiinţă", "ŞTIINŢĂ"),
            ("straße", "STRASSE"),
            ("élan 😀", "ÉLAN 😀"),
        ],
    );
    check(
        Transform::Lower,
        &[
            ("", ""),
            ("Hello, World 1!", "hello, world 1!"),
            ("FILE I/O", "file i/o"),
            ("IŞIK", "ışık"),
            ("DİYARBAKIR", "diyarbakır"),
            ("BÜTÜN İNSANLAR", "bütün insanlar"),
            ("KIRMIZI ÇİZGİ", "kırmızı çizgi"),
            ("BÜYÜK KAPI", "büyük kapı"),
            ("ÜBER MICH", "über mich"),
            ("ΟΔΟΣ", "οδο\u{3c2}"),
        ],
    );
}

#[test]
fn title_case_in_english_and_turkish() {
    check(
        Transform::Title,
        &[
            ("", ""),
            ("the lord of the rings", "The Lord of the Rings"),
            ("THE QUICK BROWN FOX", "The Quick Brown Fox"),
            ("what are you waiting for", "What Are You Waiting For"),
            ("how NASA uses iPhone apps", "How NASA Uses iPhone Apps"),
            ("dune: the movie", "Dune: The Movie"),
            ("state-of-the-art design", "State-of-the-Art Design"),
            ("visit https://example.com/a today", "Visit https://example.com/a Today"),
            ("an introduction to node.js and rust", "An Introduction to node.js and Rust"),
            ("don’t stop me now", "Don’t Stop Me Now"),
            ("“the end”", "“The End”"),
            ("élan vital", "Élan Vital"),
            ("1st place", "1st Place"),
            ("  two  spaces ", "  Two  Spaces "),
            ("one of us\ntwo of them", "One of Us\nTwo of Them"),
            ("savaş ve barış", "Savaş ve Barış"),
            ("istanbul'da ılık bir akşam", "İstanbul'da Ilık Bir Akşam"),
            ("İSTANBUL'UN İNCİSİ", "İstanbul'un İncisi"),
            ("sen de mi brütüs, öyle mi", "Sen de mi Brütüs, Öyle mi"),
        ],
    );
}

#[test]
fn sentence_case_in_english_and_turkish() {
    check(
        Transform::Sentence,
        &[
            ("", ""),
            ("HELLO WORLD. HOW ARE YOU?", "Hello world. How are you?"),
            ("This Is Me And i think i'm right", "This is me and I think I'm right"),
            ("NASA launched it. nobody saw.", "NASA launched it. Nobody saw."),
            ("she met dr. Who at 5 p.m. yesterday", "She met dr. who at 5 p.m. yesterday"),
            ("wait... what? no!", "Wait... what? No!"),
            ("“hello,” She Said", "“Hello,” she said"),
            ("iPhone sales are up", "iPhone sales are up"),
            ("first line\nsecond line", "First line\nSecond line"),
            ("merhaba dünya. ışık açık. istanbul'dayım!", "Merhaba dünya. Işık açık. İstanbul'dayım!"),
            ("BUGÜN HAVA ÇOK GÜZEL. İYİ GÜNLER!", "Bugün hava çok güzel. İyi günler!"),
            ("see https://example.com. it is good", "See https://example.com. It is good"),
        ],
    );
}

#[test]
fn names_for_code() {
    for (text, camel, snake) in [
        ("", "", ""),
        ("!!!", "!!!", "!!!"),
        ("hello world", "helloWorld", "hello_world"),
        ("  spaced   out  ", "spacedOut", "spaced_out"),
        ("HelloWorld", "helloWorld", "hello_world"),
        ("getElementById", "getElementById", "get_element_by_id"),
        ("HTTPServer error", "httpServerError", "http_server_error"),
        ("parseHTML5Document", "parseHtml5Document", "parse_html5_document"),
        ("user-id2 name", "userId2Name", "user_id2_name"),
        ("utf8String", "utf8String", "utf8_string"),
        ("MAX_RETRY_COUNT", "maxRetryCount", "max_retry_count"),
        ("Don't panic!", "dontPanic", "dont_panic"),
        ("price (EUR) / item", "priceEurItem", "price_eur_item"),
        ("version 2.0", "version20", "version_2_0"),
        ("naïve café", "naïveCafé", "naïve_café"),
        ("e\u{301}cole libre", "e\u{301}coleLibre", "e\u{301}cole_libre"),
        ("Günlük Satış Raporu", "günlükSatışRaporu", "günlük_satış_raporu"),
        ("Iğdır İl Merkezi", "ığdırİlMerkezi", "ığdır_il_merkezi"),
        ("first line\nsecond line", "firstLine\nsecondLine", "first_line\nsecond_line"),
    ] {
        check(Transform::Camel, &[(text, camel)]);
        check(Transform::Snake, &[(text, snake)]);
        check(Transform::Kebab, &[(text, &snake.replace('_', "-"))]);
    }
}

#[test]
fn spaces_and_empty_lines() {
    check(Transform::Trim, &[("", ""), ("  a b \n", "a b"), ("\t\n ", ""), ("\u{a0}x\u{3000}", "x")]);
    check(
        Transform::CollapseSpaces,
        &[
            ("", ""),
            ("  a   b \n\n\tc \t d ", "a b\n\nc d"),
            ("one line\n", "one line\n"),
            ("a\u{a0}\u{a0}b", "a b"),
        ],
    );
    check(
        Transform::RemoveEmptyLines,
        &[("", ""), ("a\n\n  \nb\n", "a\nb\n"), ("\n\n", ""), ("a\n\nb", "a\nb")],
    );
    check(
        Transform::JoinLines,
        &[("", ""), ("a\n  b\n\nc\n", "a b c"), ("ilk satır\nson satır", "ilk satır son satır")],
    );
}

#[test]
fn order_of_lines() {
    check(
        Transform::SortLines,
        &[
            ("", ""),
            ("b\nC\na", "a\nb\nC"),
            ("item 10\nitem 2\nItem 1\n", "Item 1\nitem 2\nitem 10\n"),
            ("v1.10.0\nv1.9.3\nv1.9.12", "v1.9.3\nv1.9.12\nv1.10.0"),
            ("8\n007\n7", "007\n7\n8"),
            ("b\n\na", "a\nb\n"),
            ("zoo\néclair\neel", "éclair\neel\nzoo"),
            (
                "şeker\nsabun\nçilek\nzeytin\nincir\nıspanak\ncadı",
                "cadı\nçilek\nıspanak\nincir\nsabun\nşeker\nzeytin",
            ),
        ],
    );
    check(Transform::ReverseLines, &[("", ""), ("a\nb\nc", "c\nb\na"), ("a\nb\n", "b\na\n")]);
    check(Transform::UniqueLines, &[("", ""), ("a\nb\na\n\n\nb\nA", "a\nb\n\n\nA"), ("a\na\n", "a\n")]);
    check(Transform::NumberLines, &[("", ""), ("süt\n\nekmek\n", "1. süt\n\n2. ekmek\n")]);
}

#[test]
fn quotes() {
    check(
        Transform::Quote,
        &[
            ("", "\"\""),
            ("hello", "\"hello\""),
            (" say \"hi\" ", r#""say \"hi\"""#),
            (r"C:\Program Files", r#""C:\Program Files""#),
        ],
    );
    check(
        Transform::Unquote,
        &[
            ("", ""),
            ("\"\"", ""),
            ("\"hello\"", "hello"),
            (" 'hello' \n", "hello"),
            ("'it's fine'", "it's fine"),
            ("“merhaba”", "merhaba"),
            ("„hallo“", "hallo"),
            ("«bonjour»", "bonjour"),
            ("`cargo test`", "cargo test"),
            (r#""say \"hi\"""#, "say \"hi\""),
            ("\"a\"\n\"b\"", "a\nb"),
            ("> one\n> two\n>\n>three", "one\ntwo\n\nthree"),
            // Nothing to remove
            ("no quotes", "no quotes"),
            ("\"", "\""),
            ("'tis the season", "'tis the season"),
            ("\"a\" and \"b\"", "\"a\" and \"b\""),
            ("'rock' 'n' 'roll'", "'rock' 'n' 'roll'"),
            ("\"a\"\nb", "\"a\"\nb"),
            ("> one\ntwo", "> one\ntwo"),
        ],
    );
}

#[test]
fn json_keeps_order_and_numbers() {
    let dense = r#"{"b":1,"a":[1.0,12345678901234567890123,1e400,-0.0],"c":{},"d":[],"e":"a, {b}: \"c\" \\","b":[{"ğ":null},true]}"#;
    let pretty = r#"{
  "b": 1,
  "a": [
    1.0,
    12345678901234567890123,
    1e400,
    -0.0
  ],
  "c": {},
  "d": [],
  "e": "a, {b}: \"c\" \\",
  "b": [
    {
      "ğ": null
    },
    true
  ]
}"#;
    check(
        Transform::FormatJson,
        &[(dense, pretty), (pretty, pretty), ("[ ]", "[]"), (" 42\n", "42"), ("\"a  b\"", "\"a  b\"")],
    );
    check(
        Transform::MinifyJson,
        &[(pretty, dense), (dense, dense), ("[ 1 ,\t2\r\n]", "[1,2]"), ("{ }", "{}")],
    );

    let nested = |depth| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    for depth in [100, 10_000] {
        let pretty = Transform::FormatJson.apply(&nested(depth)).unwrap();
        assert_eq!(Transform::MinifyJson.apply(&pretty), Ok(nested(depth)));
    }

    let invalid = ["", "hello", "{a:1}", "{\"a\":1,}", "{\"a\" 1}", "[1,2", "[1] [2]", "'a'", "// no\n{}"];
    check_errors(Transform::FormatJson, TransformError::Json, &invalid);
    check_errors(Transform::MinifyJson, TransformError::Json, &invalid);
}

#[test]
fn url_encoding() {
    let pairs = [
        ("", ""),
        ("a-b_c.d~e", "a-b_c.d~e"),
        ("merhaba dünya & co?", "merhaba%20d%C3%BCnya%20%26%20co%3F"),
        ("https://a.com/?q=1+2", "https%3A%2F%2Fa.com%2F%3Fq%3D1%2B2"),
        ("100%\n😀", "100%25%0A%F0%9F%98%80"),
    ];
    for (plain, encoded) in pairs {
        check(Transform::UrlEncode, &[(plain, encoded)]);
        check(Transform::UrlDecode, &[(encoded, plain)]);
    }
    check(Transform::UrlDecode, &[("a+b/ç", "a+b/ç"), ("d%c3%bcnya", "dünya")]);
    check_errors(Transform::UrlDecode, TransformError::Url, &["100%", "%4", "%zz", "%+1", "%é1", "%E4"]);
}

#[test]
fn base64() {
    for (plain, encoded) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
        ("Merhaba dünya", "TWVyaGFiYSBkw7xueWE="),
        ("ÿ?>ÿ?", "w78/PsO/Pw=="),
    ] {
        check(Transform::Base64Encode, &[(plain, encoded)]);
        check(Transform::Base64Decode, &[(encoded, plain), (encoded.trim_end_matches('='), plain)]);
    }
    check(
        Transform::Base64Decode,
        &[("w78_PsO_Pw", "ÿ?>ÿ?"), (" TWVyaGFi\nYSBkw7xu\r\neWE=\n", "Merhaba dünya")],
    );
    // Wrong length, other characters, bytes that are no text
    check_errors(
        Transform::Base64Decode,
        TransformError::Base64,
        &["a", "Zm9vY", "#$%&", "Zm 9v", "Zg==Zg==", "/w==", "AAAA"],
    );
}

#[test]
fn html() {
    check(
        Transform::HtmlToText,
        &[
            ("", ""),
            ("no markup,\n  two lines", "no markup,\n  two lines"),
            ("<p>Merhaba&nbsp;d&uuml;nya</p>", "Merhaba dünya"),
            ("<h1>Title</h1>\n<p>One <b>bold</b>\n   word.</p><p>Two</p>", "Title\nOne bold word.\nTwo"),
            ("a<br>b<br/>c<BR />d", "a\nb\nc\nd"),
            ("<ul>\n  <li>süt</li>\n  <li>ekmek</li>\n</ul>", "süt\nekmek"),
            (
                "<html><head><title>T</title><style>p > a { color: red }</style></head><body>Hi<script>if (a < b) { x() }</script>!</body></html>",
                "Hi!",
            ),
            ("a<!-- hidden <b> -->b", "ab"),
            ("<!DOCTYPE html><p>x</p>", "x"),
            ("<a href=\"/x?a>b\" title='>'>link</a>", "link"),
            (
                "<table><tr><th>A</th><th>B</th></tr>\n<tr><td><p>1</p><p>2</p></td><td>3</td></tr></table>after",
                "A\tB\n1 2\t3\nafter",
            ),
            ("<table><tr><td>1<td>2<tr><td>3</table><p>after</p><p>end</p>", "1\t2\n3\nafter\nend"),
            ("<pre>  a\n    b</pre>c", "  a\n    b\nc"),
            ("x<pre class=\"code\">\n  a\n\n  b\n</pre>\ny", "x\n  a\n\n  b\ny"),
            ("<p>1 < 2 &amp;&amp; 3 > 2</p>", "1 < 2 && 3 > 2"),
            (
                "Mail <me@example.com> or <https://example.com>",
                "Mail <me@example.com> or <https://example.com>",
            ),
            ("<p>unfinished <b", "unfinished <b"),
            ("<p>if a <b or b <i>c</i></p>", "if a <b or b c"),
            ("<p>5\" <b>wide</b></p><p title=\"a", "5\" wide\n<p title=\"a"),
            ("kept<!-- never closed <b>", "kept"),
            ("<script>never closed", ""),
            // Entities
            ("AT&amp;T &lt;3 &#39;x&#x27; &#8217; &hellip;", "AT&T <3 'x' ’ …"),
            ("&yuml;&nbsp;&shy;&iexcl;", "ÿ\u{a0}\u{ad}¡"),
            ("&Iacute;&frac12;&times;&divide;&szlig;", "Í½×÷ß"),
            ("&#287;&inodot;&scedil; &#150; &#0; &#x110000;", "ğış – \u{fffd} \u{fffd}"),
            ("&unknown; & &; &#; &#x; &amp", "&unknown; & &; &#; &#x; &amp"),
            ("?a=1&copy=2", "?a=1&copy=2"),
        ],
    );
}

#[test]
fn tracking_leaves_links() {
    check(
        Transform::StripTracking,
        &[
            ("https://example.com/?utm_source=x&utm_medium=y", "https://example.com/"),
            ("https://example.com/a?id=5&utm_source=x#part", "https://example.com/a?id=5#part"),
            ("https://example.com/a?utm_source=x&id=5", "https://example.com/a?id=5"),
            (
                "https://example.com/p?fbclid=abc&color=red&gclid=1&mc_eid=2&size=m",
                "https://example.com/p?color=red&size=m",
            ),
            ("HTTPS://EXAMPLE.COM/?UTM_SOURCE=x&A=1", "HTTPS://EXAMPLE.COM/?A=1"),
            ("https://youtu.be/dQw4w9WgXcQ?si=AbCdEf&t=42", "https://youtu.be/dQw4w9WgXcQ?t=42"),
            (
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ&pp=ab&ab_channel=X",
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            ),
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=abc",
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC",
            ),
            ("https://www.instagram.com/p/AbC/?igshid=abc&igsh=x", "https://www.instagram.com/p/AbC/"),
            ("https://x.com/user/status/1?s=20&t=abc&ref_src=twsrc", "https://x.com/user/status/1"),
            ("https://www.amazon.com.tr/dp/B0?ref_=x&pd_rd_w=1&th=1", "https://www.amazon.com.tr/dp/B0?th=1"),
            (
                "https://www.google.com/search?q=rust&sca_esv=1&ei=2&ved=3",
                "https://www.google.com/search?q=rust",
            ),
            (
                "https://docs.google.com/document/d/abc/edit?usp=sharing",
                "https://docs.google.com/document/d/abc/edit",
            ),
            ("youtu.be/abc?si=x", "youtu.be/abc"),
            ("https://example.com/yol?ad=çalış&utm_source=x", "https://example.com/yol?ad=çalış"),
            // In the middle of something else
            (
                "Bak: https://a.com/?utm_source=x, bir de (https://b.com/?fbclid=1).\n\n  Görüşürüz ",
                "Bak: https://a.com/, bir de (https://b.com/).\n\n  Görüşürüz ",
            ),
            ("[link](https://a.com/?utm_source=x) **bold**", "[link](https://a.com/) **bold**"),
            ("https://a.com/x_(y)?utm_source=x", "https://a.com/x_(y)"),
            (
                "<a href=\"https://a.com/?x=1&amp;utm_source=x&amp;y=2\">",
                "<a href=\"https://a.com/?x=1&amp;y=2\">",
            ),
            ("<img src='https://a.com/?utm_source=x&amp;y=2'>", "<img src='https://a.com/?y=2'>"),
            ("https://a.com/?utm_x=1,https://b.com/?utm_y=2;www.c.com/?a=1", "https://a.com/,https://b.com/"),
        ],
    );
}

#[test]
fn links_without_tracking_stay_as_they_are() {
    let texts = [
        "https://example.com",
        "https://example.com/?",
        "https://example.com/??a&&b=&c#?utm_source=x",
        "https://example.com/?amp;x=1",
        "https://example.com/?s=20&t=abc&si=1&feature=2&ref=home",
        "https://notyoutube.com/?si=1",
        "https://example.com/?next=https://b.com/?a=1,2",
        "\t https://example.com/?a=1 \r\n text utm_source=x\u{a0}",
        "www.example.com, example.com/x and github.com",
    ];
    for text in texts {
        check(Transform::StripTracking, &[(text, text)]);
    }
    let without = [
        "",
        "hello",
        "What? No link here.",
        "me@example.com",
        "utm_source=x&utm_medium=y",
        "a.b?utm_source=x",
    ];
    check_errors(Transform::StripTracking, TransformError::NoLink, &without);
}

#[test]
fn menus_offer_what_makes_sense() {
    use Transform::*;
    check_menu("", &[]);
    check_menu("hello world", &[Upper, Title, Sentence, Camel, Snake, Kebab, Quote, UrlEncode, Base64Encode]);
    check_menu("HELLO", &[Lower, Title, Sentence, Camel, Snake, Kebab, Quote, Base64Encode]);
    check_menu("42", &[Quote, Base64Encode]);
    check_menu("https://example.com/?utm_source=x", &[StripTracking, Quote, UrlEncode, Base64Encode]);
    check_menu("https://example.com/a", &[Quote, UrlEncode, Base64Encode]);
    check_menu("me@example.com", &[Quote, UrlEncode, Base64Encode]);
    check_menu("[1, 2]", &[Quote, FormatJson, MinifyJson, UrlEncode, Base64Encode]);
    check_menu(
        "TWVyaGFiYSBkw7xueWE=",
        &[Upper, Lower, Camel, Snake, Kebab, Quote, UrlEncode, Base64Encode, Base64Decode],
    );
    check_menu("\"42\"", &[Unquote, UrlEncode, Base64Encode]);
    check_menu(
        "2\n1\n1\n",
        &[JoinLines, SortLines, ReverseLines, UniqueLines, NumberLines, Trim, Base64Encode],
    );
    check_menu(" 1  2\n\n", &[Trim, CollapseSpaces, RemoveEmptyLines, Quote, UrlEncode, Base64Encode]);
    assert!(HtmlToText.suits("<p>Hi</p>") && HtmlToText.suits("a<br>b") && HtmlToText.suits("AT&amp;T"));
    assert!(
        !HtmlToText.suits("Vec<String>")
            && !HtmlToText.suits("a < b && b > c")
            && !HtmlToText.suits("<me@example.com>")
    );
    assert!(UrlDecode.suits("a%20b") && !UrlDecode.suits("100% sure") && !UrlDecode.suits("%"));

    let long = "Bugün hava çok güzel, 100% güneşli. Peki ya yarın? ".repeat(1000);
    check_menu(long.trim(), &[Upper, Lower, Sentence, Base64Encode]);
    let long = "Uzun bir satır. <b>Kalın</b> https://example.com/?utm_source=x\n\n".repeat(1000);
    check_menu(
        &long,
        &[
            Upper,
            Lower,
            Sentence,
            JoinLines,
            SortLines,
            ReverseLines,
            UniqueLines,
            NumberLines,
            Trim,
            RemoveEmptyLines,
            StripTracking,
            Base64Encode,
            HtmlToText,
        ],
    );
}

#[test]
fn odd_texts_do_not_panic() {
    let odd = [
        "\n",
        "\r\n",
        "\0",
        "İ",
        "ß",
        "ı",
        "é",
        "a\u{301}",
        "\u{301}",
        "👨‍👩‍👧",
        "密码",
        "<",
        "<a",
        "</",
        "<!--",
        "<>",
        "&",
        "&#",
        "&#x;",
        "%",
        "%é",
        "\"",
        "\"\\\"",
        "'",
        "\\",
        "?",
        "https://",
        "https://?",
        "https://a.com?",
        "http://a.com,",
        ",https://",
        "://",
        "{",
        "}",
        "[[",
        "=",
        "====",
        ">",
        "> ",
        "-",
        "--",
        ".",
        "..",
    ];
    let repeated = ["<a ", "</a", "<!", "&", "%", "\"", "> ", "[", ")", "1,", "a\n", "\n", "İı ", "aB", "-"]
        .map(|piece| piece.repeat(1000));
    for text in odd.into_iter().map(str::to_owned).chain(repeated) {
        for action in Transform::ALL {
            let _ = action.apply(&text);
            let _ = action.suits(&text);
        }
    }
}

/// Actions that look ahead must not do so again and again: this would take minutes.
#[test]
fn long_texts_take_no_longer_than_their_length() {
    let long = |piece: &str| piece.repeat(200_000 / piece.len());
    for (action, pieces) in [
        (Transform::HtmlToText, ["<a ", "</a", "<head>", "<a \"", "&"].as_slice()),
        (Transform::StripTracking, &["1,", "https://a.com,", "://", ")", "?utm_x=1&"]),
        (Transform::Unquote, &["\"", "'"]),
    ] {
        for piece in pieces {
            let _ = action.apply(&format!("https://a.com/?{}", long(piece)));
        }
    }
    // Here the only end of all these tags is at the end of the text.
    for piece in ["<a ", "</a ", "<!x ", "<!--", "<a \"<b '"] {
        for start in ["", "<script>"] {
            let text = format!("{start}{}\">", long(piece));
            let _ = Transform::HtmlToText.suits(&text);
            let _ = Transform::HtmlToText.apply(&text);
        }
    }
}
