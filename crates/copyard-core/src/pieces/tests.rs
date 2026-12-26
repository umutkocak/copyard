use std::time::Instant;

use super::{PieceKind::*, *};

/// The pieces of a text, as they would be pasted.
fn found(text: &str) -> Vec<(PieceKind, String)> {
    let pieces = pieces(text);
    for piece in &pieces {
        assert_eq!(&text[piece.range.clone()], piece.text, "{text}");
    }
    pieces.into_iter().map(|piece| (piece.kind, piece.to_paste().to_owned())).collect()
}

#[track_caller]
fn check(cases: &[(&str, &[(PieceKind, &str)])]) {
    let mut wrong = Vec::new();
    for (text, expected) in cases {
        let found = found(text);
        if !found.iter().map(|(kind, text)| (*kind, text.as_str())).eq(expected.iter().copied()) {
            wrong.push(format!("{text:?}\n    expected {expected:?}\n    found    {found:?}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} are wrong\n{}", wrong.len(), cases.len(), wrong.join("\n"));
}

#[test]
fn a_message_gives_its_useful_parts() {
    let message = "Hi, the order CY-118 is ready. Could you call me on +90 532 123 45 67 or write to \
                   elif@example.com before 15 January 2027? The total is $1,250.00.";
    check(&[(
        message,
        &[
            (Phone, "+90 532 123 45 67"),
            (Email, "elif@example.com"),
            (Reference, "CY-118"),
            (Amount, "$1,250.00"),
            (Date, "15 January 2027"),
        ],
    )]);
}

#[test]
fn phone_numbers() {
    check(&[
        ("Beni 0532 123 45 67 numarasından ara", &[(Phone, "0532 123 45 67")]),
        ("Tel: 05321234567", &[(Phone, "05321234567")]),
        ("Numaram 05321234567, akşam ara", &[(Phone, "05321234567")]),
        (
            "Tel.0212 555 12 34 / Faks: 0212 555 12 35",
            &[(Phone, "0212 555 12 34"), (Phone, "0212 555 12 35")],
        ),
        (
            "Ofis (0212) 555 12 34, cep 0 532 123 45 67",
            &[(Phone, "(0212) 555 12 34"), (Phone, "0 532 123 45 67")],
        ),
        ("Call me: (415) 555-0132", &[(Phone, "(415) 555-0132")]),
        ("My phone number is 4155550132.", &[(Phone, "4155550132")]),
        ("Rufen Sie an: +49 30 12345678", &[(Phone, "+49 30 12345678")]),
        ("Tel. 030 12345678 (Büro)", &[(Phone, "030 12345678")]),
        ("Appelez le 01 23 45 67 89 avant midi", &[(Phone, "01 23 45 67 89")]),
        ("Llámame al +34 612 34 56 78", &[(Phone, "+34 612 34 56 78")]),
        ("wa: +905321234567'ye yaz", &[(Phone, "+905321234567")]),
        ("<tel:+905321234567>", &[(Phone, "+905321234567")]),
        // The same number twice
        ("0532 123 45 67 ya da +90 532 123 45 67", &[(Phone, "0532 123 45 67")]),
        // Not phone numbers
        ("The part 4155550132 is out of stock", &[]),
        ("Set 212 555 12 34 55 21 as seeds", &[]),
        ("192.168.1.10 answers, 10.0.0.15 does not", &[]),
        ("ISBN 978-3-16-148410-0 is a sample", &[]),
    ]);
}

#[test]
fn addresses_and_links() {
    check(&[
        ("Yaz: ali.veli@example.com.tr.", &[(Email, "ali.veli@example.com.tr")]),
        (
            "Elif <elif@example.com>, Can <can@example.com>",
            &[(Email, "elif@example.com"), (Email, "can@example.com")],
        ),
        ("mailto:elif@example.com?subject=Hi there", &[(Email, "elif@example.com")]),
        ("elif@example.com'a gönder", &[(Email, "elif@example.com")]),
        ("Elif@Example.com and elif@example.com", &[(Email, "Elif@Example.com")]),
        ("git clone git@example.com:team/app.git now", &[]),
        ("cc @elif and @can", &[]),
        ("It is at https://example.com/a/b?c=1#d.", &[(Link, "https://example.com/a/b?c=1#d")]),
        (
            "See (https://example.com/wiki/Clip_(paper)) for more",
            &[(Link, "https://example.com/wiki/Clip_(paper)")],
        ),
        ("[the plan](https://example.com/plan) is new", &[(Link, "https://example.com/plan")]),
        ("Siteye www.example.com.tr'den bak", &[(Link, "www.example.com.tr")]),
        ("Bak example.com/kampanya, güzel", &[(Link, "example.com/kampanya")]),
        ("https://example.com/orders/CY-118 ve başka", &[(Link, "https://example.com/orders/CY-118")]),
        ("Node.js and ASP.NET, or main.rs and read.me", &[]),
        (
            "Haritada https://maps.example.com/@41.0082,28.9784,12z işaretli",
            &[(Link, "https://maps.example.com/@41.0082,28.9784,12z")],
        ),
    ]);
}

#[test]
fn a_clip_that_is_one_piece_has_none() {
    for text in [
        "elif@example.com",
        "  https://example.com/a ",
        "0532 123 45 67",
        "+90 532 123 45 67.",
        "15 Ocak 2027",
        "₺950",
        "#1A73E8",
        "CY-118",
        "\"CY-118\"",
        "TR33 0006 1005 1978 6457 8413 26",
        "",
        "   \n",
        "Hello",
    ] {
        assert_eq!(found(text), [], "{text}");
    }
    // Two of them are worth a choice.
    assert_eq!(found("elif@example.com, can@example.com").len(), 2);
}

#[test]
fn amounts() {
    check(&[
        ("Ücret 1.250,00 TL oldu", &[(Amount, "1.250,00 TL")]),
        ("₺950 yatırdım", &[(Amount, "₺950")]),
        ("Kira 12.500 TL'ye çıktı", &[(Amount, "12.500 TL")]),
        ("950TL ver, 20 dolar al", &[(Amount, "950TL"), (Amount, "20 dolar")]),
        ("The offer is $41,200 a year", &[(Amount, "$41,200")]),
        ("It costs $41,200.50/month", &[(Amount, "$41,200.50")]),
        ("Das kostet 1.250,00 €.", &[(Amount, "1.250,00 €")]),
        ("Le prix est de 1 250,00 € net", &[(Amount, "1 250,00 €")]),
        ("Pay EUR 45.50 or CHF 48", &[(Amount, "EUR 45.50"), (Amount, "CHF 48")]),
        ("Raised $1.2M, then €30k", &[(Amount, "$1.2M"), (Amount, "€30k")]),
        ("Ciro 1,5 milyon TL", &[(Amount, "1,5 milyon TL")]),
        (
            "Kargo 50 TL, ürün 900 TL. Toplam: 950 TL",
            &[(Amount, "950 TL"), (Amount, "50 TL"), (Amount, "900 TL")],
        ),
        ("We grew 12% to 1,250 users in 2027", &[]),
        ("I try 950 times, and 3 try too", &[]),
    ]);
}

#[test]
fn dates_and_times() {
    check(&[
        ("Toplantı 15 Ocak 2027 Cuma", &[(Date, "15 Ocak 2027")]),
        ("15 ocak'ta görüşelim", &[(Date, "15 ocak")]),
        ("Son gün 15.01.2027'dir", &[(Date, "15.01.2027")]),
        ("Son gün 5/1/2027", &[(Date, "5/1/2027")]),
        ("Due on 2027-01-15.", &[(Date, "2027-01-15")]),
        ("Due on 1/15/2027", &[(Date, "1/15/2027")]),
        ("See you on January 15, 2027", &[(Date, "January 15, 2027")]),
        ("See you on Jan 15th at 2 pm", &[(Date, "Jan 15th"), (Time, "2 pm")]),
        ("Am 15. Januar 2027 um 14.30 Uhr", &[(Date, "15. Januar 2027"), (Time, "14.30 Uhr")]),
        ("Am 3. März 2027", &[(Date, "3. März 2027")]),
        ("Le 1er février 2027 à 14h30", &[(Date, "1er février 2027"), (Time, "14h30")]),
        ("El 15 de enero de 2027", &[(Date, "15 de enero de 2027")]),
        ("15-17 Ocak arası yokum", &[(Date, "15-17 Ocak")]),
        ("Saat 14:30'da", &[(Time, "14:30")]),
        ("saat 9.30 gibi", &[(Time, "9.30")]),
        ("Open 10:00–12:00 today", &[(Time, "10:00–12:00")]),
        ("Lunch at 12:45?", &[(Time, "12:45")]),
        ("We may 5 of us come, 5 may stay", &[]),
        ("In May 2027 or on 5 May", &[(Date, "5 May")]),
        ("15 Ara beni", &[]),
        ("Version 10.12.24 and 1.2.3 are out", &[]),
        ("A scale of 1:20 at 16:9", &[]),
        ("It took 1:02:33 to run", &[]),
        ("31.02.x and 45.13.2027 are nothing", &[]),
    ]);
}

#[test]
fn bank_accounts() {
    check(&[
        ("IBAN: TR33 0006 1005 1978 6457 8413 26 Elif", &[(Iban, "TR330006100519786457841326")]),
        ("tr330006100519786457841326 hesabına", &[(Iban, "TR330006100519786457841326")]),
        ("Konto DE89 3704 0044 0532 0130 00 bitte", &[(Iban, "DE89370400440532013000")]),
        ("Pay GB82WEST12345698765432.", &[(Iban, "GB82WEST12345698765432")]),
        ("FR1420041010050500013M02606 merci", &[(Iban, "FR1420041010050500013M02606")]),
        // One digit is wrong.
        ("IBAN: TR33 0006 1005 1978 6457 8413 27 Elif", &[]),
    ]);
}

#[test]
fn codes() {
    check(&[
        ("Your verification code is 482913.", &[(Code, "482913")]),
        ("482913 is your Example verification code", &[(Code, "482913")]),
        ("G-482913 is your Example verification code.", &[(Code, "482913")]),
        ("Doğrulama kodunuz: 482913. Kimseyle paylaşmayın.", &[(Code, "482913")]),
        ("482913 doğrulama kodunuz ile giriş yapın", &[(Code, "482913")]),
        ("Tek kullanımlık şifreniz 4829", &[(Code, "4829")]),
        ("Kodunuz:\n\n482 913\n", &[(Code, "482913")]),
        ("Use code SUMMER20 for 10% off", &[(Code, "SUMMER20")]),
        ("SUMMER20 is your coupon", &[(Code, "SUMMER20")]),
        ("482913 kodu ile giriş yapın", &[(Code, "482913")]),
        ("İndirim kodu: YAZ2027", &[(Code, "YAZ2027")]),
        ("The PIN is 4821", &[(Code, "4821")]),
        ("Ihr Bestätigungscode lautet 482913", &[(Code, "482913")]),
        ("Su código es 482913", &[(Code, "482913")]),
        ("Posta kodu 34710, alan kodu 0216", &[]),
        ("The postal code is 34710", &[]),
        ("Error code 1045 again", &[]),
        ("The code has 4821 lines in 2027", &[]),
        ("482913 people read the code", &[]),
    ]);
}

#[test]
fn references() {
    check(&[
        ("CY-118 numaralı kayıt", &[(Reference, "CY-118")]),
        ("Siparişiniz (2026-118) hazır", &[(Reference, "2026-118")]),
        ("Fixed in #4821, see the notes", &[(Reference, "#4821")]),
        ("Order no. 4471 has shipped", &[(Reference, "4471")]),
        ("Your order 84512963 has shipped", &[(Reference, "84512963")]),
        ("Sipariş numaranız: 84512963", &[(Reference, "84512963")]),
        ("84512 numaralı siparişiniz yolda", &[(Reference, "84512")]),
        ("Kargo takip no: 1234567890123", &[(Reference, "1234567890123")]),
        ("Rechnungsnummer 2026/0042 liegt bei", &[(Reference, "2026/0042")]),
        ("Invoice INV-2026-0042 is due", &[(Reference, "INV-2026-0042")]),
        ("Booking code: K7X9QP", &[(Reference, "K7X9QP")]),
        ("Müşteri no 48213", &[(Reference, "48213")]),
        ("Order 500 units, or order 5000 units", &[]),
        ("The case 2026 was different", &[]),
        ("UTF-16, SHA-256, COVID-19 and ISO-8859-1", &[]),
        ("Season 2026-2027 and 2026/27", &[]),
        ("Kızılay Mah. No: 12/3", &[]),
        ("There is no 48213 here", &[]),
    ]);
}

#[test]
fn colours_and_paths() {
    check(&[
        ("The blue is #1A73E8, on #fff", &[(Color, "#1A73E8"), (Color, "#fff")]),
        ("Use rgb(26, 115, 232) here", &[(Color, "rgb(26, 115, 232)")]),
        ("A #cafe with #facade", &[]),
        (r"It is in C:\Users\Ada\notes.txt now", &[(Path, r"C:\Users\Ada\notes.txt")]),
        (r"It is in C:\Program Files\App\app.exe now", &[(Path, r"C:\Program Files\App\app.exe")]),
        (r#"Open "C:\Users\Ada\Q4 report.xlsx" first"#, &[(Path, r"C:\Users\Ada\Q4 report.xlsx")]),
        (r"Ask for \\server\share\plans.", &[(Path, r"\\server\share\plans")]),
        ("Edit /etc/hosts and ~/notes.md", &[(Path, "/etc/hosts"), (Path, "~/notes.md")]),
        ("and/or, 24/7, /shrug, /api/v1", &[]),
    ]);
}

/// The kinds of pieces in a text that people do not look for one thing in.
#[test]
fn no_wall_of_pieces() {
    let table: String =
        (1..60).map(|row| format!("{row}\t{}\t{}.5\t{} 212 555\n", row * 317, row * 41, row)).collect();
    let prices: String =
        (1..60).map(|row| format!("Item {row}\t{}.00 TL\t{row}.01.2027\n", row * 41)).collect();
    let log: String = (10..59)
        .map(|second| {
            format!(
                "2026-12-26 00:34:{second},123 INFO [worker-{second}] GET https://example.com/api/{second} from \
                 10.0.0.{second}:8080 took {second}ms id=550e8400-e29b-41d4-a716-4466554400{second}\n"
            )
        })
        .collect();
    let rust = "use std::time::Duration;\n\nconst PORT: u16 = 8080;\n// Order 48213 is a test\nfn main() {\n    \
                let date = \"2027-01-15\";\n    let price = \"$41,200\";\n    let code = 482913;\n    \
                println!(\"{date} {price} {code} at 14:30\");\n}\n";
    let css = ".a { color: #1A73E8; background: #fff; margin: 0 12px 4px; }";
    let palette: String = (10..40).map(|part| format!("--c{part}: #{part}73E8;\n")).collect();
    let hashes = "d41d8cd98f00b204e9800998ecf8427e  a.zip\n5d41402abc4b2a76b9719d911017c592  b.zip\n\
                  e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  c.zip\n";
    let base64 = "TWFuIGlzIGRpc3Rpbmd1aXNoZWQsIG5vdCBvbmx5IGJ5IGhpcyByZWFzb24sIGJ1dCBieSB0aGlz".repeat(20);
    check(&[
        (&table, &[]),
        (&prices, &[]),
        (&log, &[]),
        (rust, &[]),
        (css, &[(Color, "#1A73E8"), (Color, "#fff")]),
        (&palette, &[]),
        (hashes, &[]),
        (&base64, &[]),
        ("550e8400-e29b-41d4-a716-446655440000 is the id", &[]),
        ("1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20", &[]),
        ("0101 0110 0111 0010 1111 0000 0101 0110", &[]),
        ("SELECT * FROM t WHERE a = $1 AND b = $2 AND day = '2027-01-15'", &[]),
    ]);
    // Data that programs write still has what people look for.
    let json =
        r#"{"name": "Elif", "email": "elif@example.com", "phone": "+90 532 123 45 67", "total": 1250}"#;
    check(&[(json, &[(Phone, "+90 532 123 45 67"), (Email, "elif@example.com")])]);
}

#[test]
fn never_more_than_twelve() {
    let many: String = (10..90)
        .map(|n| format!("Mail {n}@example.com or n{n}@example.com, call 0532 123 45 {n}. "))
        .collect();
    assert_eq!(found(&many), []);
    let some: String = (10..20).map(|n| format!("Mail {n}@example.com or call 0532 123 45 {n}. ")).collect();
    let found = found(&some);
    assert_eq!(found.len(), MOST);
    assert!(found[..10].iter().all(|(kind, _)| *kind == Phone));
}

#[test]
fn a_label_does_not_reach_over_many_values() {
    let mut labels = Labels::default();
    labels.word("code");
    for _ in 0..300 {
        labels.value();
    }
    labels.word("paid");
    assert_eq!(labels.last(), None);
}

#[test]
fn any_text_takes_its_length_and_no_more() {
    for bad in [
        "1",
        " ",
        "@",
        "a@",
        "a@a",
        "1 ",
        "0 ",
        "05",
        "0532 123 45 67 ",
        "(",
        ")",
        "+",
        "+9",
        "#",
        "#1",
        "/",
        "/a",
        "~/",
        "a.1",
        "a://",
        "(a://",
        "a://)",
        ":a.b",
        "$",
        "$1",
        "1,",
        "1.",
        "1:",
        "10:30-",
        "code ",
        "code 1",
        "kod:1234 ",
        "15 ",
        "15 Ocak ",
        "TR33",
        "TR3 3",
        "C:\\",
        "C:\\a ",
        "ı",
        "İ",
        "ş@",
        "\u{301}",
        "\n",
        "\u{1f600}",
        "-",
        "2027-",
    ] {
        let long = bad.repeat(1_000_000 / bad.len());
        let start = Instant::now();
        pieces(&long);
        let took = start.elapsed();
        // Far more than it takes, also without optimisation on a busy computer. A quadratic
        // rule needs minutes.
        assert!(took.as_secs() < 10, "{bad:?} took {took:?}");
        if std::env::var_os("SHOW").is_some() {
            println!("{bad:?} {took:?}");
        }
    }
}
