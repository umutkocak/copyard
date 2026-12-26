//! One user, five groups, invented clips in Turkish and English.

use super::{Features, Learner};
use crate::{ClipId, GroupId, Kind, Kind::*};

/// The app, the page, the type and the text.
type Clip = (&'static str, &'static str, Kind, &'static str);

const CHROME: &str = r"c:\program files\google\chrome\application\chrome.exe";
const CODE: &str = r"c:\apps\vs code\code.exe";
const MAIL: &str = r"c:\program files\outlook\outlook.exe";
const CHAT: &str = r"c:\apps\slack\app-4.41\slack.exe";
const PHONE: &str = r"c:\apps\whatsapp\whatsapp.exe";
const NOTES: &str = r"c:\windows\notepad.exe";

const FILED: [&[Clip]; 5] = [
    // Bills
    &[
        (MAIL, "", Text, "Elektrik faturası son ödeme tarihi 18 Ocak, tutar 742,50 TL"),
        (MAIL, "", Text, "Doğalgaz faturanız hazır. Son ödeme tarihi: 22 Ocak"),
        (PHONE, "", Text, "İnternet faturası ödendi, dekont ektedir"),
        (MAIL, "", Text, "Your invoice is ready. Amount due: 49.00 USD, due date January 30"),
        (NOTES, "", Text, "Su faturası 312 TL, otomatik ödeme talimatı verildi"),
        (MAIL, "", Text, "Kredi kartı ekstresi: asgari ödeme tutarı 1.250 TL, son ödeme 5 Şubat"),
        (CHROME, "https://billing.example.com", Text, "Invoice for hosting, payment due in 14 days"),
        (PHONE, "", Text, "Telefon faturanızın tutarı 389,90 TL"),
    ],
    // Recipes
    &[
        (
            CHROME,
            "https://www.yemek.example/corba",
            Text,
            "Mercimek çorbası: 2 su bardağı kırmızı mercimek, 1 soğan, 1 havuç, 2 yemek kaşığı un",
        ),
        (CHROME, "https://www.yemek.example/kek", Text, "Fırını 180 dereceye ısıtın, keki 35 dakika pişirin"),
        (
            CHROME,
            "https://www.yemek.example/kek",
            Text,
            "1 su bardağı süt, 2 yumurta, yarım çay bardağı sıvı yağ, 1 paket kabartma tozu",
        ),
        (
            CHROME,
            "https://cooking.example.com/chicken",
            Text,
            "Preheat the oven to 200 degrees and bake the chicken for 45 minutes",
        ),
        (PHONE, "", Text, "Soğanları küçük küçük doğrayıp tereyağında kavurun, salçayı ekleyin"),
        (
            CHROME,
            "https://cooking.example.com/cookies",
            Text,
            "2 cups flour, 1 teaspoon baking powder, half a cup of butter, 2 eggs",
        ),
        (
            CHROME,
            "https://www.yemek.example/menemen",
            Text,
            "Kıymayı kavurun, üzerine doğranmış domates ve biber ekleyin, tuz ve karabiber serpin",
        ),
        (NOTES, "", Text, "Simmer the sauce for 20 minutes, then add salt, pepper and fresh basil"),
    ],
    // Code
    &[
        (CODE, "", Code, "fn parse_header(input: &str) -> Result<Header, ParseError> {"),
        (CODE, "", Code, "let user = await fetchUser(userId); if (!user) return null;"),
        (CODE, "", Code, "SELECT id, email FROM users WHERE created_at > now() - interval '7 days'"),
        (CODE, "", Text, "git rebase --onto main feature/login"),
        (CODE, "", Code, "impl Display for ParseError { fn fmt(&self, f: &mut Formatter) -> fmt::Result {"),
        (
            CHROME,
            "https://stackoverflow.com/questions/1",
            Code,
            "const response = await fetch(url, { method: 'POST', body: JSON.stringify(data) });",
        ),
        (CODE, "", Text, "error[E0382]: borrow of moved value: `config`"),
        (CODE, "", Text, "docker compose up -d --build api"),
    ],
    // Travel
    &[
        (MAIL, "", Text, "İstanbul - Londra uçuşu, kalkış 08:40, PNR: K7XM2P"),
        (
            CHROME,
            "https://www.oteller.example",
            Text,
            "Otel rezervasyonunuz onaylandı: 3 gece, 2 kişi, giriş 12 Nisan",
        ),
        (MAIL, "", Text, "Your flight to Rome departs at 14:25 from gate B12"),
        (PHONE, "", Text, "Havalimanı transferi için sürücü saat 06:00'da otelin önünde olacak"),
        (MAIL, "", Text, "Booking confirmed: double room, 2 nights, free cancellation until May 3"),
        (NOTES, "", Text, "Vize evrakları: pasaport, banka dökümü, uçak bileti, otel rezervasyonu"),
        (MAIL, "", Text, "Boarding pass: seat 14C, flight TK1981"),
        (
            CHROME,
            "https://gezi.example.com/roma",
            Text,
            "Roma'da gezilecek yerler: Kolezyum, Vatikan müzesi, Trevi çeşmesi",
        ),
    ],
    // Work
    &[
        (
            CHAT,
            "",
            Text,
            "Atlas projesi haftalık toplantı notları: tasarım onaylandı, test ortamı bekleniyor",
        ),
        (CHAT, "", Text, "Müşteri sunumu perşembe 14:00, slaytları Selin hazırlayacak"),
        (CHAT, "", Text, "Action items from the Atlas meeting: update roadmap, send budget to finance"),
        (NOTES, "", Text, "Sprint planı: giriş ekranı, bildirimler, raporlama modülü"),
        (CHAT, "", Text, "Atlas test ortamı bu akşam güncellenecek, toplantı yarına kaldı"),
        (MAIL, "", Text, "Meeting moved to 3 pm, agenda: roadmap, budget, hiring"),
        (CHAT, "", Text, "Müşteri geri bildirimi: raporlama ekranı yavaş, tasarım beğenildi"),
        (MAIL, "", Text, "Proje bütçesi için finans ekibiyle toplantı ayarla"),
    ],
];

const NEW: [&[Clip]; 5] = [
    &[
        (MAIL, "", Text, "Ocak ayı elektrik faturanız 655 TL, son ödeme tarihi 19 Ocak"),
        (PHONE, "", Text, "dogalgaz faturasi odendi mi, son odeme tarihi yarin"),
        (MAIL, "", Text, "Invoice due: please complete the payment by Friday"),
        (MAIL, "", Text, "KREDİ KARTI EKSTRENİZ HAZIR, SON ÖDEME TARİHİ 7 MART"),
        (PHONE, "", Text, "Aidat ödemesi için dekont"),
    ],
    &[
        (
            CHROME,
            "https://www.yemek.example/kek",
            Text,
            "3 yumurta, 1 su bardağı şeker, 1 su bardağı yoğurt, 2 su bardağı un",
        ),
        (PHONE, "", Text, "Domates ve biberleri doğrayıp zeytinyağında kavurun"),
        (
            CHROME,
            "https://cooking.example.com/cake",
            Text,
            "Add two eggs and a cup of flour, bake for 30 minutes",
        ),
        (PHONE, "", Text, "firini 200 dereceye isitin ve 25 dakika pisirin"),
        (
            CHROME,
            "https://www.yemek.example/tavuk",
            Text,
            "Tavukları tuz, karabiber ve kekik ile marine edin",
        ),
    ],
    &[
        (CODE, "", Code, "let header = parse_header(&line)?; return Ok(header);"),
        (CODE, "", Code, "const users = await response.json(); return users.filter(user => user.email);"),
        (CODE, "", Code, "fn load(path: &Path) -> Result<Config, ParseError> {"),
        (CODE, "", Code, "SELECT count(*) FROM users WHERE email IS NULL"),
        (CHROME, "https://docs.example.com/docker", Text, "docker compose logs -f api"),
    ],
    &[
        (PHONE, "", Text, "Uçuşunuz 2 saat rötarlı, yeni kalkış saati 10:55"),
        (MAIL, "", Text, "Otel rezervasyonu iptal edildi, 2 gece ücreti iade edilecek"),
        (MAIL, "", Text, "Flight to London: boarding starts at gate C4"),
        (PHONE, "", Text, "roma otel rezervasyonu 4 gece 2 kisi"),
        (NOTES, "", Text, "Kolezyum ve Vatikan müzesi için bilet"),
    ],
    &[
        (CHAT, "", Text, "Atlas toplantısı cuma 11:00'e alındı"),
        (CHAT, "", Text, "Raporlama modülü test ortamına yüklendi, müşteri bakacak"),
        (MAIL, "", Text, "Notes from the roadmap meeting with the Atlas team"),
        (CHAT, "", Text, "Tasarım ekibi müşteri sunumunu güncelledi"),
        (PHONE, "", Text, "atlas projesi butce toplantisi"),
    ],
];

const UNRELATED: [Clip; 30] = [
    (CHROME, "", Link, "https://www.youtube.com/watch?v=aBcDeFgHiJk"),
    (PHONE, "", Text, "Bugün hava çok güzel, parka gidelim mi?"),
    (PHONE, "", Text, "happy birthday! 🎂 wish you all the best"),
    (MAIL, "", Text, "TR00 0006 1005 1978 6457 8413 26"),
    (PHONE, "", Phone, "+90 532 000 00 00"),
    (PHONE, "", Text, "Ayşe'ye kitabı geri vermeyi unutma"),
    (CHROME, "https://colors.example.com", Color, "#ff8800"),
    (PHONE, "", Text, "Dün akşamki maçı izledin mi? Son dakikada gol geldi"),
    (CHAT, "", Text, "The new season starts next week, can't wait to watch it"),
    (NOTES, "", Text, "kedi maması 3 kg, kum 10 lt"),
    (PHONE, "", Text, "Merhaba, nasılsın? Uzun zamandır görüşemedik"),
    (NOTES, "", Text, "Ali Veli, Cumhuriyet Caddesi No: 12 Daire 5, Kadıköy"),
    (NOTES, "", Text, "correct horse battery staple"),
    (CHROME, "https://ev.example.com", Text, "Kadıköy'de kiralık 2+1 daire, 3. kat, asansörlü"),
    (CHROME, "", Text, "The quick brown fox jumps over the lazy dog"),
    (PHONE, "", Text, "Doktor randevusu pazartesi 09:30"),
    (CODE, "", Text, "Lorem ipsum dolor sit amet, consectetur adipiscing elit"),
    (CHROME, "https://books.example.com", Text, "9780140328721"),
    (MAIL, "", Text, "Sevgilerimle, Mehmet"),
    (CHROME, "https://home.example.com", Text, "How to remove a coffee stain from a white shirt"),
    (PHONE, "", Text, "Yeni telefon kılıfı ve şarj kablosu alınacak"),
    (CHROME, "https://spor.example.com", Text, "Derbi cumartesi 19:00'da, biletler tükendi"),
    (CHROME, "https://www.youtube.com", Text, "Never gonna give you up, never gonna let you down"),
    (MAIL, "", Email, "ayse@example.com"),
    (CHROME, "", Image, ""),
    (NOTES, "", Text, "Öğretmenler günü için çiçek"),
    (CHAT, "", Text, "lol 😂😂"),
    (CHROME, "https://news.example.com", Text, "Scientists discover a new species of frog in the rainforest"),
    (CHROME, "https://haber.example.com", Text, "Meteoroloji uyardı: hafta sonu kar yağışı bekleniyor"),
    (CODE, "", Text, "TODO"),
];

fn features((app, url, kind, text): Clip) -> Features {
    Features::new(kind, text, Some(app), (!url.is_empty()).then_some(url))
}

/// Suggested, right and wrong ones as text, for a readable failure.
fn replay(learner: &Learner) -> (usize, Vec<String>) {
    let mut right = 0;
    let mut wrong = Vec::new();
    let expected = NEW
        .iter()
        .enumerate()
        .flat_map(|(group, clips)| clips.iter().map(move |clip| (Some(GroupId(group as i64)), *clip)));
    for (group, clip) in expected.chain(UNRELATED.map(|clip| (None, clip))) {
        match learner.suggest(&features(clip)) {
            Some(suggestion) if Some(suggestion.group) == group => right += 1,
            Some(suggestion) => wrong.push(format!("{suggestion:?} for {}", clip.3)),
            None => {}
        }
    }
    (right, wrong)
}

fn trained() -> Learner {
    let mut learner = Learner::new();
    let filed = FILED.iter().enumerate().flat_map(|(group, clips)| clips.iter().map(move |c| (group, *c)));
    for (id, (group, clip)) in filed.enumerate() {
        learner.learn(ClipId(id as i64), GroupId(group as i64), features(clip));
    }
    learner
}

#[test]
fn nine_of_ten_suggestions_are_right() {
    let (right, wrong) = replay(&trained());
    println!("{right} right, {} wrong: {wrong:#?}", wrong.len());
    assert!(right >= 15, "only {right} of 25 clips found their group");
    assert!(right >= 9 * wrong.len(), "{right} right, wrong: {wrong:#?}");
}
