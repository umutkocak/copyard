use super::{Rgba, classify, link_host, parse_color};
use crate::Kind;

/// Checks a table and names all wrong lines at once.
fn check<'a>(samples: impl IntoIterator<Item = (Kind, Option<&'a str>, &'a str)>) {
    let mut wrong = String::new();
    for (kind, language, sample) in samples {
        let found = classify(sample);
        if found.kind != kind || found.language != language {
            wrong += &format!("{:?} {:?}, not {kind:?} {language:?}: {sample}\n", found.kind, found.language);
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

fn check_all(kind: Kind, samples: &[&str]) {
    check(samples.iter().map(|sample| (kind, None, *sample)));
}

/// Samples of code with their language, which is empty when it cannot be told.
fn check_code(samples: &[(&str, &str)]) {
    check(
        samples
            .iter()
            .map(|(name, sample)| (Kind::Code, Some(*name).filter(|name| !name.is_empty()), *sample)),
    );
}

#[test]
fn everyday_text_stays_text() {
    check_all(
        Kind::Text,
        &[
            "",
            " \n\t ",
            "Hello",
            "hello world",
            "Thanks, see you tomorrow at 10!",
            "Merhaba, nasılsın?",
            "tamam",
            "ok",
            "red",
            "tomato",
            "Meeting notes:\n- budget\n- hiring\n- next steps",
            "Atatürk Mah. Çiçek Sok. No: 5/3, 34758 Ataşehir/İstanbul",
            "221B Baker Street, London NW1 6XE",
            "1600 Example Avenue, Springfield, CA 94043",
            "Have a look at https://example.com/pricing before the call.",
            "Şuna bak: https://example.com/fiyatlar çok ucuz",
            "Our site is github.com/x, thanks",
            "Write to info@example.com for details",
            "Bana ali@example.com adresinden yaz",
            "Call me at +90 532 000 00 00 please",
            "Tel: 0212 000 00 00",
            "The roses are red;\nthe violets blue;\nthe night is quiet,\nand so are you.",
            "Bugün hava çok güzel; parkta yürüdük {uzun uzun} ve sonra eve döndük; akşam yemeği hazırdı.",
            "Sepetim (3 ürün); toplam {ödenecek} tutar: 1.250,00 TL;",
            "if you need help, call me;",
            "return the book;",
            "import the file from your computer",
            "Import duties, class of goods and function of the device",
            "select a file from the list",
            "Select one option from the menu below",
            "SELECT YOUR SIZE FROM THE LIST",
            "Update your profile and set a password",
            "Create table reservations for your guests",
            "Delete from your phone;",
            "With regards, as always",
            "for example: apples, pears and plums",
            "while waiting:",
            "try again later",
            "let me know if that works",
            "class starts at 9:00, room 12",
            "From Monday: new opening hours",
            "Use the force, Luke.",
            "echo of the past",
            "cat and dog",
            "find out more",
            "make it so",
            "go get some milk",
            "go run a mile",
            "git artık başımdan",
            "git push nedir",
            "git merge conflict",
            "npm install hatası alıyorum",
            "Docker nedir, ne işe yarar?",
            "Run this:\nnpm install",
            "şu hatayı alıyorum:\nconsole.log(x)\nne yapmalıyım?",
            "The function foo(bar) returns a list, and `x = 5;` sets the value.",
            "To install it, run `cargo install ripgrep` in your terminal.",
            "Rust is fast. Python is easy. Go is simple.",
            "Dear John,\n\nplease find the invoice attached.\n\nKind regards,\nJane",
            "Sayın Ahmet Bey,\n\nfaturanız ektedir.\n\nSaygılarımla",
            "internal server error",
            "raise awareness",
            "rescue dogs",
            "end",
            "done\ndone\npending",
            "[x] milk\n[ ] bread",
            "[1]\n[2]",
            "[OK]",
            "Ali: selam\nVeli: naber",
            "ali: selam\nveli: naber",
            "Name: Jane Doe\nPhone: 555 0100\nEmail: jane@example.com",
            "un: 2 su bardağı\nşeker: 1\nyumurta: 3",
            "ram: 16\nssd: 512\nfiyat: 25000",
            "malzemeler:\n  - un\n  - su\n  - tuz",
            "To: sales\nSubject: offer\nDate: Monday",
            "A -> B -> C",
            "elma => apple\narmut => pear",
            "x = 5",
            "E = mc^2",
            "2 + 2 = 4",
            "a := b",
            "Version 2.0 is out!",
            "3 > 2 && 2 > 1",
            "<3",
            "<3 seni seviyorum",
            "<Ahmet> merhaba millet",
            "<jane@example.com>",
            "<p> etiketi nedir?",
            "{uzun} bir {metin}",
            "{}",
            "[]",
            "[1, 2, 3]",
            "(see page 4)",
            "Hello {name}, your order {id} is on its way!",
            "Hello ${name}!",
            "50% off everything!!!",
            "#hashtag #follow",
            "# Kurulum",
            "// TODO: fix this",
            "-- \nJane Doe",
            "@jane can you look at this?",
            "Q: Why?\nA: Because.",
            "10:15 Jane: are we still on?\n10:16 John: yes",
            "Error: something went wrong",
            "2026-12-24 10:00:01 INFO server started on port 8080",
            "2026-12-24 10:00:01 ERROR Request failed: timeout (id #{42})\n2026-12-24 10:00:02 INFO retry",
            "a,b,c\n1,2,3\n4,5,6",
            "Ürün\tAdet\tFiyat\nKalem\t3\t15,00",
            "def leppard",
            "fi",
            "null",
            "undefined",
            "nullptr",
            "Wow!(that was close)",
            "f(x) = 2x + 1",
            "Aşk; bir (sonsuz) yolculuktur;",
            "Read the README.md first",
            "Open main.rs and look for the bug",
            "It's a $5 coffee, or $4.50 with the card",
            "**bold** and _italic_",
            "- [ ] call the bank\n- [x] pay the rent",
            "“Quoted” text – with dashes…",
            "👍🎉",
            "日本語のテキストです。",
            "Привет, как дела?",
        ],
    );
}

#[test]
fn numbers_names_and_paths_stay_text() {
    check_all(
        Kind::Text,
        &[
            "42",
            "3.14",
            "1.250,00 TL",
            "$1,299.99",
            "1.250.000",
            "12.05.2026",
            "2026-12-24",
            "2026.12.24",
            "24/12/2026",
            "2026-12-24 18:30",
            "2026-12-24T18:30:00Z",
            "12:30",
            "09.00 - 17.30",
            "10-12-2026",
            "TR33 0006 1005 1978 6457 8413 26",
            "DE89 3704 0044 0532 0130 00",
            "4111 1111 1111 1111",
            "4111-1111-1111-1111",
            "123456789012",
            "5550100",
            "05320000000",
            "10000000146",
            "#1234",
            "#12345678",
            "#1234 numaralı sipariş",
            "ORD-2026-000123",
            "PO-4711",
            "SKU 88-1234-56",
            "978-3-16-148410-0",
            "192.168.1.1",
            "192.168.1.1:8080",
            "10.0.0.0/24",
            "00:1A:2B:3C:4D:5E",
            "550e8400-e29b-41d4-a716-446655440000",
            "9f86d081884c7d659a2feaa0c55ad015",
            "1920x1080",
            "v1.2.3",
            "1.2.3-beta.4",
            "3 - 5 - 7",
            "07 12 23 34 41 48",
            "1234-5678-9012",
            "0123-4567-8901",
            "100 200 300",
            "34 ABC 123",
            "report.pdf",
            "document.pdf",
            "document.final.v2.pdf",
            "main.rs",
            "readme.md",
            "index.html",
            "IMG_2041.jpg",
            "logo@2x.png",
            "C:\\Users\\jane\\Documents\\report.docx",
            "/usr/local/bin",
            "~/.ssh/config",
            "./script.sh",
            "src/main.rs",
            "\\\\server\\share\\file.txt",
            "getUserName",
            "user_name",
            "MAX_LENGTH",
            "user.name",
            "this.state",
            "com.example.app",
            "System.IO",
            "ASP.NET",
            "Node.js",
            "e.g.",
            "vs.",
            "etc.",
            "3.Sokak",
            "www",
            "@jane",
            "jane@",
            "@example.com",
            "jane@localhost",
            "rgb",
            "#ggg",
            "#12",
            "rgb(1, 2)",
            "background red",
        ],
    );
}

#[test]
fn links() {
    check_all(
        Kind::Link,
        &[
            "https://example.com",
            "http://example.com/a/b?c=d&e=f#g",
            "HTTPS://EXAMPLE.COM",
            "  https://example.com/path  \n",
            "https://example.com,",
            "https://user:secret@example.com:8080/x",
            "http://localhost:3000",
            "http://192.168.1.1/admin",
            "https://tr.wikipedia.org/wiki/İstanbul",
            "https://örnek.com",
            "github.com/x",
            "github.com",
            "GitHub.com",
            "www.example.com",
            "www.example.net/a",
            "example.com.tr",
            "docs.rs/serde",
            "example.co.uk/shop",
            "example.com:8080/a",
            "ftp://example.com/file.zip",
            "file:///C:/Users/jane/report.pdf",
            "vscode://file/c:/x",
            "magnet:?xt=urn:btih:0123456789abcdef",
            "https://example.com/a\nhttps://example.com/b\nexample.com/c",
            "https://example.com/a https://example.com/b",
        ],
    );
}

#[test]
fn hosts_of_links() {
    for (text, host) in [
        ("https://example.com", "example.com"),
        ("https://www.example.com/path?q=1#part", "example.com"),
        ("HTTPS://WWW.Example.com/", "Example.com"),
        ("http://name:secret@example.com:8080/a@b", "example.com"),
        ("https://blog.example.co.uk/yazı", "blog.example.co.uk"),
        ("https://türkiye.example.com/", "türkiye.example.com"),
        ("http://localhost:3000/login", "localhost"),
        ("http://192.168.1.1/admin", "192.168.1.1"),
        ("http://[::1]:8080/", "[::1]"),
        ("ftp://files.example.com/a.zip", "files.example.com"),
        ("wss://live.example.com/feed", "live.example.com"),
        ("github.com/rust-lang/rust", "github.com"),
        ("www.example.com", "example.com"),
        ("https://www.com/", "www.com"),
        ("  https://example.com/one\nhttps://example.org/two\n", "example.com"),
    ] {
        assert_eq!(link_host(text), Some(host), "{text}");
    }
    for text in [
        "",
        "hello",
        "Look at https://example.com",
        "file:///C:/Users",
        "magnet:?xt=urn:btih:abc",
        "main.rs",
        "https://",
    ] {
        assert_eq!(link_host(text), None, "{text}");
    }
}

#[test]
fn addresses() {
    check_all(
        Kind::Email,
        &[
            "jane@example.com",
            "jane.doe+news@mail.example.co.uk",
            " jane@example.com ",
            "mailto:jane@example.com",
            "mailto:jane@example.com?subject=Hi",
            "jane@example.com, john@example.org",
            "jane@example.com; john@example.org;",
            "jane@example.com\njohn@example.org",
            "müşteri@örnek.com",
            "o'neil@example.com",
        ],
    );
}

#[test]
fn phone_numbers() {
    check_all(
        Kind::Phone,
        &[
            "+90 532 000 00 00",
            "+905320000000",
            "+90 (532) 000 00 00",
            "+90-532-000-0000",
            "+1 415 555 0132",
            "+1 (415) 555-0132",
            "+44 20 7946 0958",
            "+49 30 23125000",
            "+33 1 99 00 12 34",
            "0090 532 000 00 00",
            "tel:+905320000000",
            "0532 000 00 00",
            "0 532 000 00 00",
            "0(532) 000 00 00",
            "(0212) 000 00 00",
            "(212) 000 00 00",
            "532 000 00 00",
            "0212-000-0000",
            "444 0 123",
            "(415) 555-0132",
            "415-555-0132",
            "415.555.0132",
            "1-800-555-0199",
            "1 (800) 555-0199",
            "020 7946 0958",
            "030 901820",
            "01 23 45 67 89",
            "138 1234 5678",
            "11 91234-5678",
            "\u{202a}+90 532 000 00 00\u{202c}",
            "0532 000 00 00\n0533 000 00 00",
        ],
    );
}

#[test]
fn colors() {
    check_all(
        Kind::Color,
        &[
            "#fff",
            "#FFF",
            "#333",
            "#1e90ff",
            "#1E90FFcc",
            "#123456",
            " #0a0b0c\n",
            "rgb(30, 144, 255)",
            "rgb(30 144 255)",
            "rgba(30, 144, 255, 0.5)",
            "rgb(30 144 255 / 50%)",
            "RGB(10%, 20%, 30%)",
            "hsl(210, 100%, 56%)",
            "hsl(210deg 100% 56% / .5)",
            "hsla(0.5turn, 50%, 50%, 1)",
            "oklch(0.7 0.15 250)",
            "oklch(70% 0.15 250deg / 0.9)",
        ],
    );
}

#[test]
fn color_values() {
    let same = [
        ("#f80", [255, 136, 0, 255]),
        ("#1A2b3C", [26, 43, 60, 255]),
        ("#1a2b3c80", [26, 43, 60, 128]),
        ("  #000000\n", [0, 0, 0, 255]),
        ("rgb(255, 136, 0)", [255, 136, 0, 255]),
        ("rgb(255 136 0)", [255, 136, 0, 255]),
        ("rgb(255 136 0 / 0.5)", [255, 136, 0, 128]),
        ("rgb(100% 50% 0% / 50%)", [255, 128, 0, 128]),
        ("rgba(255,136,0,.25)", [255, 136, 0, 64]),
        ("rgba(255, 136, 0, 25%)", [255, 136, 0, 64]),
        ("RGB(none 0 300)", [0, 0, 255, 255]),
        ("rgb(-20, 12.4, 12.6)", [0, 12, 13, 255]),
        ("hsl(0, 100%, 50%)", [255, 0, 0, 255]),
        ("hsl(120deg 100% 25%)", [0, 128, 0, 255]),
        ("hsl(210 50% 40% / 80%)", [51, 102, 153, 204]),
        ("hsl(210 50 40)", [51, 102, 153, 255]),
        ("hsla(359, 90%, 61%, 1)", [245, 66, 69, 255]),
        ("hsl(-30, 100%, 50%)", [255, 0, 128, 255]),
        ("hsl(400 30% 70%)", [201, 186, 156, 255]),
        ("hsl(0.5turn 100% 50%)", [0, 255, 255, 255]),
        ("hsl(200grad 100% 50%)", [0, 255, 255, 255]),
        ("hsl(3.14159265rad 100% 50%)", [0, 255, 255, 255]),
        // Made with the matrices of the CSS specification in double precision.
        ("oklch(1 0 0)", [255, 255, 255, 255]),
        ("oklch(0% 0 0)", [0, 0, 0, 255]),
        ("oklch(0.5999 1e-6 none)", [128, 128, 128, 255]),
        ("oklch(62.7955% 0.2576833 29.2338851)", [255, 0, 0, 255]),
        ("oklch(0.8664396 0.2948272 142.4953389)", [0, 255, 0, 255]),
        ("oklch(45.20137% 0.3132144 264.0520206)", [0, 0, 255, 255]),
        ("oklch(0.7 0.1 200deg)", [64, 177, 183, 255]),
        ("oklch(0.7 25% 90)", [183, 156, 81, 255]),
        ("oklch(62.3% 0.214 259.815 / 0.5)", [43, 127, 255, 128]),
    ];
    for (text, expected) in same {
        let Some(Rgba { r, g, b, a }) = parse_color(text) else {
            panic!("{text} is a colour");
        };
        let is_close =
            [r, g, b, a].iter().zip(expected).all(|(value, expected)| value.abs_diff(expected) < 2);
        assert!(is_close, "{text}: {:?} instead of {expected:?}", [r, g, b, a]);
    }
}

#[test]
fn words_and_half_colors_have_no_value() {
    for text in [
        "",
        "#",
        "#12",
        "#1234",
        "#12345",
        "#1234567",
        "#123456789",
        "#ggg",
        "#+12",
        "#ﬀﬀﬀ",
        "1a2b3c",
        "red",
        "rgb",
        "rgb()",
        "rgb(1, 2)",
        "rgb(1, 2, 3",
        "rgb(1, 2, 3, 4, 5)",
        "rgb(1 2 3 4)",
        "rgb(1, 2, x)",
        "rgb(1, 2, inf)",
        "rgb(1, 2, NaN)",
        "rgb(1, 2, 3) none",
        "hsl(red, 10%, 10%)",
        "hsv(1, 2%, 3%)",
        "print(1, 2, 3)",
        "(1, 2, 3)",
    ] {
        assert_eq!(parse_color(text), None, "{text}");
    }
}

#[test]
fn single_lines_of_code() {
    check_code(&[
        ("JavaScript", "const total = items.length"),
        ("JavaScript", "console.log(\"hello\")"),
        ("JavaScript", "import React from 'react';"),
        ("JavaScript", "document.getElementById(\"menu\").remove();"),
        ("JavaScript", "const [open, setOpen] = useState(false);"),
        ("JavaScript", "items.map((item) => item.id)"),
        ("JavaScript", "export default App;"),
        ("JavaScript", "<Button onClick={() => save()} className=\"wide\" />"),
        ("TypeScript", "type Id = string | number;"),
        ("TypeScript", "export interface Props { title: string }"),
        ("TypeScript", "const [user, setUser] = useState<User | null>(null);"),
        ("Python", "print(\"hello\")"),
        ("Python", "import numpy as np"),
        ("Python", "from collections import defaultdict"),
        ("Python", "def area(width, height):"),
        ("Python", "squares = [n * n for n in range(10)]"),
        ("Python", "if __name__ == \"__main__\":"),
        ("Rust", "let mut count = 0;"),
        ("Rust", "println!(\"{name} is {age}\");"),
        ("Rust", "use std::collections::HashMap;"),
        ("Rust", "#[derive(Clone, Debug)]"),
        ("Rust", "pub fn new(name: &str) -> Self {"),
        ("Go", "if err != nil {"),
        ("Go", "users, err := db.List(ctx)"),
        ("Go", "fmt.Println(\"hello\")"),
        ("Java", "System.out.println(\"hello\");"),
        ("Java", "public static void main(String[] args) {"),
        ("Java", "import java.util.List;"),
        ("Kotlin", "val names = listOf(\"Ada\", \"Alan\")"),
        ("Kotlin", "fun main() {"),
        ("Swift", "import SwiftUI"),
        ("Swift", "guard let user = user else { return }"),
        ("C", "#include <stdio.h>"),
        ("C", "printf(\"%d\\n\", count);"),
        ("C++", "std::cout << \"hello\" << std::endl;"),
        ("C++", "#include <vector>"),
        ("C#", "Console.WriteLine(\"hello\");"),
        ("C#", "using System.Linq;"),
        ("C#", "public string Name { get; set; }"),
        ("PHP", "<?php echo 'hello'; ?>"),
        ("PHP", "$total = $price * $count;"),
        ("Ruby", "users.each do |user|"),
        ("Ruby", "require 'json'"),
        ("Ruby", "attr_accessor :name, :age"),
        ("SQL", "SELECT * FROM users WHERE id = 1"),
        ("SQL", "SELECT name FROM users;"),
        ("SQL", "select id, name from users where age > 18"),
        ("SQL", "INSERT INTO users (name) VALUES ('Ada');"),
        ("SQL", "UPDATE users SET name = 'Ada' WHERE id = 1;"),
        ("SQL", "DELETE FROM sessions WHERE expires < NOW()"),
        ("SQL", "DROP TABLE IF EXISTS users;"),
        ("SQL", "ALTER TABLE users ADD COLUMN age INT;"),
        ("HTML", "<div class=\"card\">Hello</div>"),
        ("HTML", "<br>"),
        ("HTML", "<a href=\"https://example.com\">link</a>"),
        ("HTML", "<!DOCTYPE html>"),
        ("CSS", "color: red;"),
        ("CSS", ".card { padding: 8px; }"),
        ("CSS", "body{margin:0;padding:0}"),
        ("CSS", "@media (max-width: 600px) {"),
        ("JSON", "{\"name\": \"Ada\", \"age\": 36}"),
        ("JSON", "[\"a\", \"b\"]"),
        ("XML", "<?xml version=\"1.0\" encoding=\"UTF-8\"?>"),
        ("XML", "<note><to>Ada</to></note>"),
        ("TOML", "serde = { version = \"1\", features = [\"derive\"] }"),
        ("TOML", "serde = \"1.0\""),
        ("Shell", "git commit -m \"fix the build\""),
        ("Shell", "git status"),
        ("Shell", "git checkout main"),
        ("Shell", "npm install react"),
        ("Shell", "npm run dev"),
        ("Shell", "cargo build --release"),
        ("Shell", "pip install -r requirements.txt"),
        ("Shell", "sudo apt install curl"),
        ("Shell", "docker run -it ubuntu bash"),
        ("Shell", "docker compose up -d"),
        ("Shell", "ls -la"),
        ("Shell", "cd ~/projects"),
        ("Shell", "rm -rf node_modules"),
        ("Shell", "mkdir -p src/components"),
        ("Shell", "curl -X POST https://example.com/api"),
        ("Shell", "ps aux | grep node"),
        ("Shell", "python app.py"),
        ("Shell", "ssh root@192.168.1.10"),
        ("Shell", "chmod +x build.sh && ./build.sh"),
        ("Shell", "$ brew install ripgrep"),
        ("Shell", "export PATH=\"$HOME/bin:$PATH\""),
        ("Shell", "echo \"hello\" > out.txt"),
        ("Shell", "NODE_ENV=production node server.js"),
        ("Shell", "winget install Git.Git"),
        ("PowerShell", "Get-ChildItem -Recurse -Filter *.log"),
        ("PowerShell", "Get-Process | Where-Object { $_.CPU -gt 100 }"),
        ("PowerShell", "$env:PATH += \";C:\\tools\""),
        ("PowerShell", "Write-Host \"Done\""),
        ("Dockerfile", "FROM node:22-alpine"),
        ("Dockerfile", "RUN apt-get update && apt-get install -y curl"),
        ("Dockerfile", "CMD [\"node\", \"server.js\"]"),
        ("Diff", "@@ -1,4 +1,5 @@"),
        ("JavaScript", "getUser(id).then(show);"),
        ("", "renderer.draw(scene);"),
        ("", "user.setName(\"Ada\");"),
        ("", "if (a > b) { return a; }"),
    ]);
}

#[test]
fn pieces_of_code() {
    check_code(&[
        ("JavaScript", "function add(a, b) {\n  // both are numbers\n  return a + b;\n}"),
        (
            "JavaScript",
            "app.get('/users/:id', async (req, res) => {\n  const user = await User.findById(req.params.id);\n  res.json(user);\n});",
        ),
        ("JavaScript", "$('#menu').on('click', function () {\n  $(this).toggleClass('open');\n});"),
        ("TypeScript", "interface User {\n  id: number;\n  name: string;\n  email?: string;\n}"),
        (
            "TypeScript",
            "export async function load(id: string): Promise<User> {\n  const answer = await fetch(`/api/${id}`);\n  return answer.json();\n}",
        ),
        (
            "Python",
            "class Stack:\n    def __init__(self):\n        self.items = []\n\n    def push(self, item):\n        self.items.append(item)",
        ),
        (
            "Python",
            "for index, name in enumerate(names):\n    if name is None:\n        continue\n    print(index, name)",
        ),
        ("Python", "try:\n    value = int(text)\nexcept ValueError:\n    value = 0"),
        (
            "Rust",
            "impl Shape for Circle {\n    /// The area in square metres.\n    fn area(&self) -> f64 {\n        std::f64::consts::PI * self.radius * self.radius\n    }\n}",
        ),
        ("Rust", "match value {\n    Some(x) if x > 0 => x,\n    Some(_) | None => 0,\n}"),
        ("Rust", "let total: i32 = prices.iter().sum();\nlet average = total / prices.len() as i32;"),
        ("Go", "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"hello\")\n}"),
        (
            "Go",
            "func (s *Server) Close() error {\n\ts.mu.Lock()\n\tdefer s.mu.Unlock()\n\treturn s.listener.Close()\n}",
        ),
        (
            "Java",
            "public class User {\n    private final String name;\n\n    public User(String name) {\n        this.name = name;\n    }\n\n    @Override\n    public String toString() {\n        return name;\n    }\n}",
        ),
        (
            "Kotlin",
            "data class User(val id: Int, val name: String)\n\nfun greet(user: User) = println(\"Hello ${user.name}\")",
        ),
        (
            "Kotlin",
            "@Composable\nfun Greeting(name: String) {\n    Text(text = \"Hello $name\", modifier = Modifier.padding(8.dp))\n}",
        ),
        (
            "Swift",
            "struct ContentView: View {\n    @State private var count = 0\n\n    var body: some View {\n        Button(\"Tapped \\(count)\") { count += 1 }\n    }\n}",
        ),
        (
            "C",
            "int main(void) {\n    int *numbers = malloc(10 * sizeof(int));\n    if (numbers == NULL) {\n        return 1;\n    }\n    free(numbers);\n    return 0;\n}",
        ),
        (
            "C++",
            "template <typename T>\nT largest(const std::vector<T>& items) {\n    return *std::max_element(items.begin(), items.end());\n}",
        ),
        (
            "C++",
            "class Dog : public Animal {\npublic:\n    void speak() const override;\nprivate:\n    std::string name_;\n};",
        ),
        (
            "C#",
            "public async Task<User> GetUserAsync(int id)\n{\n    var user = await _context.Users.FindAsync(id);\n    return user ?? throw new KeyNotFoundException();\n}",
        ),
        (
            "C#",
            "using UnityEngine;\n\npublic class Player : MonoBehaviour\n{\n    [SerializeField] private float speed = 5f;\n\n    void Update()\n    {\n        transform.Translate(Vector3.forward * speed * Time.deltaTime);\n    }\n}",
        ),
        (
            "PHP",
            "public function show($id)\n{\n    $user = User::find($id);\n    return view('user', ['user' => $user]);\n}",
        ),
        (
            "Ruby",
            "class User < ApplicationRecord\n  has_many :posts\n  validates :name, presence: true\n\n  def full_name\n    \"#{first_name} #{last_name}\"\n  end\nend",
        ),
        (
            "SQL",
            "-- active users\nSELECT u.id, u.name, COUNT(o.id) AS orders\nFROM users u\nLEFT JOIN orders o ON o.user_id = u.id\nGROUP BY u.id, u.name\nORDER BY orders DESC\nLIMIT 10;",
        ),
        (
            "SQL",
            "CREATE TABLE users (\n  id SERIAL PRIMARY KEY,\n  name VARCHAR(100) NOT NULL,\n  created_at TIMESTAMP DEFAULT NOW()\n);",
        ),
        ("SQL", "select\n  id,\n  email\nfrom customers\nwhere country = 'TR'\norder by created_at"),
        (
            "HTML",
            "<!-- menu -->\n<ul class=\"menu\">\n  <li><a href=\"/\">Home</a></li>\n  <li><a href=\"/about\">About</a></li>\n</ul>",
        ),
        ("HTML", "</div>\n<p>Welcome to our little shop</p>\n<div class=\"footer\">"),
        (
            "CSS",
            ".button {\n  display: inline-flex;\n  background-color: #1e90ff;\n  border-radius: 6px;\n}\n\n.button:hover {\n  opacity: 0.9;\n}",
        ),
        ("CSS", ":root {\n  --accent: #1e90ff;\n  --gap: 8px;\n}"),
        (
            "JSON",
            "{\n  \"name\": \"copyard\",\n  \"private\": true,\n  \"scripts\": {\n    \"dev\": \"vite\"\n  }\n}",
        ),
        ("JSON", "\"dependencies\": {\n  \"react\": \"^19.0.0\",\n  \"vite\": \"^7.0.0\"\n},"),
        ("JSON", "{\"level\":\"info\",\"msg\":\"up\"}\n{\"level\":\"info\",\"msg\":\"down\"}"),
        ("YAML", "services:\n  web:\n    image: nginx:latest\n    ports:\n      - \"8080:80\""),
        (
            "YAML",
            "name: CI\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v5\n      - run: cargo test",
        ),
        ("YAML", "apiVersion: v1\nkind: Service\nmetadata:\n  name: web\nspec:\n  ports:\n    - port: 80"),
        (
            "TOML",
            "[package]\nname = \"copyard\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }",
        ),
        ("", "[Unit]\nDescription=My service\n\n[Service]\nExecStart=/usr/bin/my-service\nRestart=always"),
        (
            "XML",
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>com.example</groupId>\n</project>",
        ),
        ("Shell", "#!/usr/bin/env bash\nset -euo pipefail\n\nfor file in *.txt; do\n  echo \"$file\"\ndone"),
        ("Shell", "# get the code\ngit clone https://example.com/repo.git\ncd repo\nnpm install"),
        ("Shell", "DB_HOST=localhost\nDB_PORT=5432\nDB_NAME=shop"),
        (
            "PowerShell",
            "param (\n    [string]$Path = \".\"\n)\n\nGet-ChildItem $Path | ForEach-Object {\n    Write-Host $_.FullName\n}",
        ),
        (
            "Dockerfile",
            "FROM rust:1.90 AS build\nWORKDIR /app\nCOPY . .\nRUN cargo build --release\n\nFROM debian:bookworm-slim\nCOPY --from=build /app/target/release/app /usr/local/bin/app\nCMD [\"app\"]",
        ),
        (
            "Diff",
            "diff --git a/src/main.rs b/src/main.rs\nindex 83db48f..bf2a3c1 100644\n--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1,3 +1,3 @@\n-let a = 1;\n+let a = 2;",
        ),
    ]);
}

#[test]
fn documents_with_code_stay_text() {
    check_all(
        Kind::Text,
        &[
            "# Install\n\n```sh\nnpm install\n```\n\nThen run it.",
            "First open the settings.\nThen add this line:\nlet x = 5;\nSave the file and restart the app.",
            "Önce ayarları aç.\nSonra şu satırı ekle:\nlet x = 5;\nDosyayı kaydet ve uygulamayı yeniden başlat.",
            "Traceback (most recent call last):\n  File \"app.py\", line 3, in <module>\nValueError: invalid literal",
            "Changes in this version:\n- faster search\n- fixed a crash in `parse()`\n- new icons",
        ],
    );
}

#[test]
fn only_the_beginning_counts() {
    let prose = "Bir varmış, bir yokmuş; evvel zaman içinde. ".repeat(20_000);
    assert_eq!(classify(&prose).kind, Kind::Text);
    let rows: Vec<String> = (0..5_000).map(|id| format!("{{\"id\": {id}, \"name\": \"ü{id}\"}}")).collect();
    let json = format!("[\n{}\n]", rows.join(",\n"));
    assert_eq!(classify(&json).language, Some("JSON"));
    let code = "let mut total = 0;\n".repeat(10_000);
    assert_eq!(classify(&code).language, Some("Rust"));
    // One word that never ends is cut inside of it.
    assert_eq!(classify(&"ş".repeat(100_000)).kind, Kind::Text);
    assert_eq!(classify(&format!("https://example.com/{}", "a".repeat(100_000))).kind, Kind::Link);
    let numbers = "0532 000 00 00\n".repeat(2_000);
    assert_eq!(classify(&numbers).kind, Kind::Text);
}

/// `cargo test --release -p copyard-core speed -- --ignored --nocapture`
#[test]
#[ignore = "measures, does not check"]
fn speed() {
    let paragraph = "Toplantı yarın saat onda başlıyor, lütfen raporu yanınızda getirin. ";
    let function = "fn area(&self) -> f64 {\n    let radius = self.radius;\n    std::f64::consts::PI * radius * radius\n}\n";
    let samples = [
        ("a word", "hello".to_owned()),
        ("a link", "https://example.com/a/b?c=d".to_owned()),
        ("a sentence", paragraph.to_owned()),
        ("a paragraph", paragraph.repeat(8)),
        ("a function", function.to_owned()),
        ("8 KB of prose", format!("{}\n", paragraph.repeat(3)).repeat(40)),
        ("8 KB of code", function.repeat(80)),
        ("1 MB of prose", paragraph.repeat(16_000)),
    ];
    for (name, sample) in &samples {
        let rounds = 2_000;
        let start = std::time::Instant::now();
        for _ in 0..rounds {
            std::hint::black_box(classify(std::hint::black_box(sample)));
        }
        println!("{name}: {:.1} microseconds", start.elapsed().as_secs_f64() * 1e6 / f64::from(rounds));
    }
}
