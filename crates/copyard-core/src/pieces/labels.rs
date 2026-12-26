//! The words in front of a value that say what it is: "Order no:", "your code is".

use super::PieceKind;
use crate::search::fold;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Label {
    Code,
    Phone,
    /// An order, an invoice, a ticket.
    Reference,
    /// A customer, a product: named by a number only if one is announced.
    Thing,
    /// "No:" with nothing before it that says of what.
    Number,
    Total,
    Date,
    /// A word that only stands before a time, such as "um" in German.
    Time,
    /// "at", "until": a time or anything else.
    At,
    Version,
    /// What makes the code after it one that nobody types in: "postal", "error".
    Other,
}

/// What the words so far say about the next value.
#[derive(Default)]
pub(super) struct Labels {
    last: Option<Label>,
    /// Words since the label.
    distance: u8,
    /// Whether the value may come right now, with nothing but "is" or a colon in between.
    leads: bool,
    /// Whether a number was announced: "no", "number", a colon.
    announced: bool,
    /// Whether the next word is a part of a name in a program, such as `with_code`.
    joined: bool,
}

/// After so many other words, a label says nothing about a value.
const REACH: u8 = 4;

impl Labels {
    pub fn word(&mut self, word: &str) {
        if self.joined {
            *self = Labels::default();
            return;
        }
        let folded = fold(word);
        let direct = self.distance == 0;
        if is_number_word(&folded) {
            (self.last, self.announced) = match self.last {
                Some(Label::Thing) if direct => (Some(Label::Reference), true),
                Some(Label::Reference | Label::Phone | Label::Code) => (self.last, true),
                // "No" alone is an answer more often than a number.
                _ => (Some(Label::Number), false),
            };
            (self.distance, self.leads) = (0, true);
            return;
        }
        if let Some(label) = label(&folded, word) {
            (self.last, self.announced) = match (self.last, label) {
                // "Booking code" and "product code" are references, "postal code" is neither.
                (Some(Label::Reference | Label::Thing), Label::Code) if direct => {
                    (Some(Label::Reference), true)
                }
                (Some(Label::Other), Label::Code) if direct => (None, false),
                _ => (Some(label), folded.len() > 6 && folded.ends_with("nummer")),
            };
            (self.distance, self.leads) = (0, true);
            return;
        }
        self.leads = self.last.is_some() && matches!(folded.as_str(), "is" | "ist" | "lautet" | "es" | "est");
        self.distance = self.distance.saturating_add(1);
        if self.distance > REACH {
            *self = Labels::default();
        }
    }

    /// Anything between words.
    pub fn sign(&mut self, c: char) {
        match c {
            ':' | '=' if self.last.is_some() => (self.leads, self.announced) = (true, true),
            '.' | '#' if self.lead_to(Label::Number) => self.announced = true,
            ',' | ';' => self.leads = false,
            '_' => self.joined = true,
            // Not after an abbreviation such as "no." and "Tel."
            '.' | '!' | '?' | '\n' if !self.leads => *self = Labels::default(),
            _ => {}
        }
    }

    /// A value was read. The label may still name a second one, but does not lead to it.
    pub fn value(&mut self) {
        self.leads = false;
        self.distance = self.distance.saturating_add(1);
    }

    /// Whether the value that comes now is what the label names.
    pub fn lead_to(&self, label: Label) -> bool {
        self.leads && self.last == Some(label)
    }

    pub fn announce_number(&self) -> bool {
        self.announced
    }

    pub fn last(&self) -> Option<Label> {
        self.last
    }

    /// Whether the words say that a value of this kind comes.
    pub fn name(&self, kind: PieceKind) -> bool {
        matches!(
            (kind, self.last),
            (PieceKind::Code, Some(Label::Code))
                | (PieceKind::Phone, Some(Label::Phone))
                | (PieceKind::Reference, Some(Label::Reference | Label::Number))
                | (PieceKind::Amount, Some(Label::Total))
                | (PieceKind::Date, Some(Label::Date))
        )
    }
}

fn is_number_word(folded: &str) -> bool {
    matches!(folded, "no" | "nr" | "num" | "number" | "numero" | "nummer" | "id")
        || folded.starts_with("numara")
}

/// What a word names. Turkish words get endings, so they are known by their beginning.
fn label(folded: &str, written: &str) -> Option<Label> {
    let starts = |stems: &[&str]| stems.iter().any(|stem| folded.starts_with(stem));
    if is_code_word(folded) || written == "TAN" {
        return Some(Label::Code);
    }
    match folded {
        "tel" | "cep" | "gsm" | "cell" | "call" | "fax" | "faks" | "handy" | "movil" => {
            return Some(Label::Phone);
        }
        "order" | "case" | "ref" | "pnr" | "flight" => return Some(Label::Reference),
        "tc" | "customer" | "account" | "member" | "product" | "client" | "cliente" => {
            return Some(Label::Thing);
        }
        "total" | "tutar" | "tutari" | "betrag" | "montant" | "importe" => return Some(Label::Total),
        "date" | "datum" | "fecha" | "due" | "deadline" | "vade" => return Some(Label::Date),
        "saat" | "saati" | "um" | "gegen" => return Some(Label::Time),
        "at" | "until" | "till" | "from" | "by" | "ab" | "bis" | "las" => return Some(Label::At),
        "v" | "version" | "surum" | "release" | "build" => return Some(Label::Version),
        "postal" | "post" | "posta" | "zip" | "area" | "alan" | "country" | "ulke" | "error" | "hata"
        | "status" | "durum" | "exit" | "source" | "kaynak" | "dress" | "color" | "colour" | "renk"
        | "qr" | "response" | "swift" | "sort" | "vat" => return Some(Label::Other),
        _ => {}
    }
    if starts(&["telefon", "telephone", "phone", "mobil", "whatsapp", "rufnummer"]) {
        return Some(Label::Phone);
    }
    if starts(REFERENCES) || folded.len() > 8 && folded.ends_with("nummer") {
        return Some(Label::Reference);
    }
    if starts(THINGS) {
        return Some(Label::Thing);
    }
    if starts(&["toplam", "gesamt", "summe", "odenecek"]) {
        return Some(Label::Total);
    }
    starts(&["tarih"]).then_some(Label::Date)
}

const REFERENCES: &[&str] = &[
    "siparis",
    "fatura",
    "takip",
    "kargo",
    "talep",
    "referans",
    "rezervasyon",
    "basvuru",
    "irsaliye",
    "ucus",
    "invoice",
    "ticket",
    "booking",
    "reservation",
    "reference",
    "tracking",
    "shipment",
    "bestell",
    "auftrag",
    "rechnung",
    "sendung",
    "buchung",
    "aktenzeichen",
    "commande",
    "facture",
    "pedido",
    "factura",
    "reserva",
];

const THINGS: &[&str] = &[
    "musteri", "abone", "uyelik", "kimlik", "vergi", "seri", "hesap", "urun", "stok", "dosya", "sozlesme",
    "police", "pasaport", "passport", "contract", "policy", "article", "artikel", "kunde", "vertrag",
];

/// What stands before "code" in a word for one that is typed in. "Barcode", "opcode" and
/// "Unicode" are none.
const CODES: &[&str] = &[
    "aktion",
    "aktivierung",
    "anmelde",
    "auth",
    "bestatigung",
    "einmal",
    "freischalt",
    "gutschein",
    "login",
    "pass",
    "rabatt",
    "sicherheit",
    "verifi",
    "zugang",
];

/// Whether a word names something to type in.
pub(super) fn is_code_word(folded: &str) -> bool {
    matches!(
        folded,
        "code"
            | "codes"
            | "kod"
            | "kodu"
            | "kodun"
            | "kodum"
            | "kodunu"
            | "kodunuz"
            | "kodunuzu"
            | "pin"
            | "otp"
            | "sifre"
            | "sifreniz"
            | "sifresi"
            | "parola"
            | "parolaniz"
            | "password"
            | "codigo"
            | "clave"
            | "kupon"
            | "kuponu"
            | "coupon"
            | "voucher"
    ) || folded.ends_with("code") && CODES.iter().any(|start| folded.starts_with(start))
}
