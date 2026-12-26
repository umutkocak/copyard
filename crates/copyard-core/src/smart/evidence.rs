//! Weighs what a new clip has in common with each group.
//!
//! Every piece of evidence is a natural logarithm: how many times more often it is seen
//! when a clip belongs to the group than when it belongs to none. Pieces add up, and below
//! zero they speak against the group.

use std::{collections::BTreeMap, sync::Arc};

use super::{
    Features, Reason, Suggestion,
    learner::{Group, Learner},
    words::{Word, Words, label_key},
};
use crate::{GroupId, Kind};

/// Filed clips a group needs before it is suggested.
const MIN_CLIPS: usize = 5;

/// How likely a group must be before it is suggested. Most suggestions are far surer than
/// this, so about nine out of ten are right.
const SURE: f64 = 2.0 / 3.0;

/// The odds that a new clip belongs to any group: three in ten do.
const ODDS_OF_ANY: f64 = 0.3 / 0.7;

/// The part of all copies that comes from one app, from the browser and from one site.
/// The learner only sees filed clips, so it has to assume this. The numbers are on the
/// high side: an app the user copies from all day must not decide alone.
const USUAL_APP: f64 = 0.1;
const USUAL_BROWSER: f64 = 0.5;
const USUAL_SITE: f64 = 0.01;

/// As many clips as this are needed before what a group shows outweighs what is usual.
const DOUBT: f64 = 5.0;

/// From this closeness on, shared words explain a suggestion better than its meaning.
const CLEAR_WORDS: f64 = 0.1;

/// Words shown as a reason.
const SHOWN_WORDS: usize = 3;

/// Parts of the names browsers have on Windows, macOS and Linux.
const BROWSERS: [&str; 13] = [
    "arc", "brave", "browser", "chrome", "chromium", "edge", "edgemac", "firefox", "msedge", "opera",
    "safari", "vivaldi", "zen",
];

/// A new clip, looked up in what the learner knows.
struct Lookup {
    has_words: bool,
    /// How close its words are to the groups that have any of them, from 0 to 1.
    shared: BTreeMap<GroupId, f64>,
    vector: Option<Vec<f32>>,
    app: Option<Label>,
    sites: Vec<Label>,
    kind: Label,
}

/// An app, a site or a type, with the filed clips that have it.
struct Label {
    usual: f64,
    clips: BTreeMap<GroupId, u32>,
}

/// What speaks for one group.
struct Evidence<'a> {
    id: GroupId,
    group: &'a Group,
    shared: f64,
    /// How close the meaning of the clip is to the group, when both have one.
    meaning: Option<f64>,
    text: f64,
    app: f64,
    site: f64,
    kind: f64,
}

impl Learner {
    /// The best group for a new clip, or `None` when no group is clearly right.
    pub fn suggest(&self, features: &Features) -> Option<Suggestion> {
        let clip = self.look_up(features);
        let groups = self.groups.iter();
        let evidence: Vec<Evidence> = groups.map(|(id, group)| self.weigh(&clip, *id, group)).collect();
        let odds = |evidence: &Evidence| {
            let sum = evidence.text + evidence.app + evidence.site + evidence.kind;
            sum.exp() * ODDS_OF_ANY / self.groups.len() as f64
        };
        let best = evidence
            .iter()
            .filter(|evidence| evidence.group.clips.len() >= MIN_CLIPS)
            .max_by(|a, b| odds(a).total_cmp(&odds(b)))?;
        let all: f64 = evidence.iter().map(odds).sum();
        let confidence = odds(best) / (1.0 + all);
        if confidence < SURE {
            return None;
        }
        Some(Suggestion {
            group: best.id,
            confidence: confidence as f32,
            reason: self.reason(features, &clip, best)?,
        })
    }

    fn look_up(&self, features: &Features) -> Lookup {
        let app = features.app.iter();
        let sites = features.sites.iter();
        Lookup {
            has_words: !features.words.list().is_empty(),
            shared: self.word_closeness(&features.words),
            vector: self.embed(features.words.text()),
            app: app.map(|app| self.label(app_key(app), usual_app(app))).next(),
            sites: sites.map(|site| self.label(site_key(site), USUAL_SITE)).collect(),
            kind: self.label(kind_key(features.kind), usual_kind(features.kind)),
        }
    }

    fn label(&self, key: u32, usual: f64) -> Label {
        let clips = self.holders(key).map(|(id, share)| (id, share.clips));
        Label { usual, clips: clips.collect() }
    }

    /// How close some words are to each group that has any of them, from 0 to 1.
    fn word_closeness(&self, words: &Words) -> BTreeMap<GroupId, f64> {
        let mut sums: BTreeMap<GroupId, f64> = BTreeMap::new();
        let mut square = 0.0;
        for key in words.keys() {
            let rarity = self.rarity(key);
            square += rarity * rarity;
            for (id, share) in self.holders(key) {
                *sums.entry(id).or_default() += rarity * f64::from(share.weight);
            }
        }
        for (id, sum) in &mut sums {
            let length = self.groups.get(id).map_or(1.0, |group| group.words.square);
            *sum = (*sum / (square * length).sqrt()).min(1.0);
        }
        sums
    }

    /// The fewer clips have a word, the more it says.
    fn rarity(&self, key: u32) -> f64 {
        let having: u32 = self.holders(key).map(|(_, share)| share.clips).sum();
        ((1 + self.clips.len()) as f64 / f64::from(1 + having)).ln() + 1.0
    }

    fn weigh<'a>(&self, clip: &Lookup, id: GroupId, group: &'a Group) -> Evidence<'a> {
        let shared = clip.shared.get(&id).copied().unwrap_or(0.0);
        let meaning = clip.vector.as_ref().and_then(|vector| group.closeness(vector));
        let text = if clip.has_words { text_evidence(group, shared, meaning) } else { 0.0 };
        let lift = |label: &Label| self.lift(label, id, group);
        Evidence {
            id,
            group,
            shared,
            meaning,
            text,
            app: clip.app.as_ref().map_or(0.0, lift).max(-1.5),
            // A site the group does not know says nothing. There are always new ones.
            site: clip.sites.iter().map(lift).fold(0.0, f64::max),
            // The type supports other evidence and never decides alone, because there is
            // no reason to show for it. The user can write a rule instead.
            kind: lift(&clip.kind).clamp(-1.0, 1.0),
        }
    }

    /// How much more common a label is in a group than everywhere else, as a logarithm.
    fn lift(&self, label: &Label, id: GroupId, group: &Group) -> f64 {
        let (inside, elsewhere) = label.split(id);
        let size = group.clips.len() as f64;
        let others = self.clips.len() as f64 - size;
        let outside = (elsewhere + DOUBT * label.usual) / (others + DOUBT);
        let outside = outside.max(label.usual);
        ((inside + DOUBT * outside) / (size + DOUBT) / outside).ln()
    }

    /// The strongest evidence that can be put into words the user can check.
    fn reason(&self, features: &Features, clip: &Lookup, best: &Evidence) -> Option<Reason> {
        let apps = features.app.iter().cloned().map(Reason::App).zip(&clip.app);
        let sites = features.sites.iter().cloned().map(Reason::Site).zip(&clip.sites);
        let labels = apps
            .chain(sites)
            .filter(|(_, label)| label.is_mostly_in(best.id))
            .map(|(reason, label)| (reason, self.lift(label, best.id, best.group)));
        let text = self.text_reason(&features.words, best).map(|reason| (reason, best.text));
        labels
            .chain(text)
            .filter(|(_, evidence)| *evidence > 0.0)
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(reason, _)| reason)
    }

    fn text_reason(&self, words: &Words, best: &Evidence) -> Option<Reason> {
        let shown = self.shared_words(words, best.id);
        if best.meaning.is_some() && (best.shared < CLEAR_WORDS || shown.is_empty()) {
            return Some(Reason::Meaning);
        }
        (!shown.is_empty()).then_some(Reason::Words(shown))
    }

    /// The words that tie a clip to a group, strongest first.
    fn shared_words(&self, words: &Words, id: GroupId) -> Vec<Arc<str>> {
        let tie = |key: &u32| -> f64 {
            let share = self.holders(*key).find(|(holder, _)| *holder == id);
            share.map_or(0.0, |(_, share)| f64::from(share.weight) * self.rarity(*key))
        };
        let mut ties: Vec<(f64, &Word)> =
            words.list().iter().map(|word| (word.keys().iter().map(tie).sum(), word)).collect();
        ties.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let strongest = ties.first().map_or(0.0, |(tie, _)| *tie);

        let mut shown: Vec<&Word> = Vec::new();
        for (tie, word) in ties {
            // "invoice" says nothing new after "invoices".
            let is_new = shown.iter().all(|other| !other.is_related(word));
            if tie > 0.0 && tie * 4.0 >= strongest && is_new && shown.len() < SHOWN_WORDS {
                shown.push(word);
            }
        }
        shown.into_iter().map(|word| words.written(word).into()).collect()
    }
}

impl Label {
    /// The number of clips with it in a group and in all others.
    fn split(&self, id: GroupId) -> (f64, f64) {
        let inside = self.clips.get(&id).copied().unwrap_or(0);
        let all: u32 = self.clips.values().sum();
        (f64::from(inside), f64::from(all - inside))
    }

    fn is_mostly_in(&self, id: GroupId) -> bool {
        let (inside, elsewhere) = self.split(id);
        inside > elsewhere
    }
}

impl Group {
    /// How close a vector is to the middle of the group. `None` when the group has none.
    fn closeness(&self, vector: &[f32]) -> Option<f64> {
        let product: f64 = vector.iter().zip(&self.direction).map(|(a, b)| f64::from(a * b)).sum();
        let length = self.meaning.square.sqrt();
        (self.meaning.clips > 0 && length > 0.0).then(|| (product / length).clamp(0.0, 1.0))
    }
}

/// How close a text is to a group, seen against how close the group's own clips are to
/// each other. The numbers were fitted on 86,000 simulated copies: short Turkish and
/// English texts on 85 subjects, filed into groups of 5 to 150 clips.
fn text_evidence(group: &Group, shared: f64, meaning: Option<f64>) -> f64 {
    let words = (shared + 0.02).ln();
    let unity = (group.words.unity(0.04) + 0.02).ln();
    let Some(meaning) = meaning else {
        return 5.27 + 2.15 * words - 0.60 * unity;
    };
    let meaning = 2.48 * (meaning + 0.05).ln() - 0.79 * group.meaning.unity(0.15).ln();
    4.98 + 0.84 * words - 0.38 * unity + meaning
}

/// The part of all copies that comes from this app.
fn usual_app(app: &str) -> f64 {
    if is_browser(app) { USUAL_BROWSER } else { USUAL_APP }
}

/// The part of all copies that has this type.
fn usual_kind(kind: Kind) -> f64 {
    match kind {
        Kind::Text => 0.5,
        Kind::Link => 0.2,
        Kind::Code | Kind::Image => 0.1,
        Kind::Files => 0.05,
        Kind::Email | Kind::Phone | Kind::Color => 0.03,
    }
}

/// The keys a group is remembered by besides its words.
pub(super) fn labels(features: &Features) -> impl Iterator<Item = u32> {
    let apps = features.app.iter().map(|app| app_key(app));
    let sites = features.sites.iter().map(|site| site_key(site));
    [kind_key(features.kind)].into_iter().chain(apps).chain(sites)
}

fn kind_key(kind: Kind) -> u32 {
    label_key("kind", kind.label())
}

fn site_key(site: &str) -> u32 {
    label_key("site", site)
}

/// Only the file name counts: updates move many Windows apps to a new folder.
fn app_key(app: &str) -> u32 {
    label_key("app", file_name(app))
}

fn is_browser(app: &str) -> bool {
    let name = file_name(app).to_lowercase();
    name.split(|c: char| !c.is_alphanumeric()).any(|part| BROWSERS.contains(&part))
}

fn file_name(app: &str) -> &str {
    app.rsplit(['/', '\\']).next().unwrap_or(app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ClipId,
        smart::{Piece, WordVectors},
    };

    const BILLS: GroupId = GroupId(1);
    const FOOD: GroupId = GroupId(2);

    const FIGMA: &str = r"c:\apps\figma\figma.exe";
    const CHROME: &str = r"c:\apps\chrome.exe";
    const WORD: &str = r"c:\apps\word.exe";

    fn text(text: &str) -> Features {
        Features::new(Kind::Text, text, None, None)
    }

    fn image(app: &str, url: Option<&str>) -> Features {
        Features::new(Kind::Image, "", Some(app), url)
    }

    fn teach(learner: &mut Learner, group: GroupId, clips: impl IntoIterator<Item = Features>) {
        for clip in clips {
            let id = learner.clips.last_key_value().map_or(1, |(id, _)| id.0 + 1);
            learner.learn(ClipId(id), group, clip);
        }
    }

    /// Two groups of five clips.
    fn bills_and_food() -> Learner {
        let mut learner = Learner::new();
        let bills = [
            "Elektrik faturası son ödeme tarihi 18 Ocak",
            "Doğalgaz faturanız hazır, son ödeme tarihi yarın",
            "Su faturası ödendi, dekont ektedir",
            "Telefon faturanızın ödeme günü geldi",
            "Your invoice is ready, payment due on Friday",
        ];
        let food = [
            "Mercimek çorbası için soğan ve havuç doğrayın",
            "Soğanları tereyağında kavurun, tuz ekleyin",
            "Fırını 180 dereceye ısıtın, keki pişirin",
            "Bake the cake in the oven for 30 minutes",
            "Çorbaya tuz ve karabiber ekleyin",
        ];
        teach(&mut learner, BILLS, bills.map(text));
        teach(&mut learner, FOOD, food.map(text));
        learner
    }

    fn suggested(learner: &Learner, clip: &Features) -> Option<GroupId> {
        learner.suggest(clip).map(|suggestion| suggestion.group)
    }

    #[test]
    fn shared_words_suggest_a_group_and_are_the_reason() {
        let suggestion = bills_and_food().suggest(&text("Ocak ayı elektrik faturanız ödendi"));
        let Some(Suggestion { group, confidence, reason: Reason::Words(words) }) = suggestion else {
            panic!("{suggestion:?}");
        };
        assert_eq!(group, BILLS);
        assert!((SURE as f32..1.0).contains(&confidence));
        assert_eq!(words[0].as_ref(), "faturanız");
        assert!((2..=3).contains(&words.len()), "{words:?}");
    }

    #[test]
    fn capitals_and_missing_turkish_letters_make_no_difference() {
        let learner = bills_and_food();
        let expected = learner.suggest(&text("Doğalgaz faturası, son ödeme tarihi 5 Mart"));
        assert_eq!(expected.as_ref().map(|suggestion| suggestion.group), Some(BILLS));
        for other in [
            "dogalgaz faturasi, son odeme tarihi 5 mart",
            "DOĞALGAZ FATURASI, SON ÖDEME TARİHİ 5 MART",
            "DOGALGAZ FATURASI, SON ODEME TARIHI 5 MART",
        ] {
            let found = learner.suggest(&text(other)).map(|it| (it.group, it.confidence));
            assert_eq!(found, expected.as_ref().map(|it| (it.group, it.confidence)), "{other}");
        }
    }

    #[test]
    fn unrelated_clips_get_no_suggestion() {
        let learner = bills_and_food();
        for unrelated in [
            "",
            " \n\t ",
            "🙂🙂",
            "ve için bir de",
            "Bugün hava çok güzel",
            "The quick brown fox jumps over the lazy dog",
            "9780140328721",
            "\u{301}\u{301}",
            "東京都",
        ] {
            assert_eq!(learner.suggest(&text(unrelated)), None, "{unrelated:?}");
        }
        assert_eq!(learner.suggest(&text(&"lorem ipsum ".repeat(100_000))), None);
        assert_eq!(Learner::new().suggest(&text("fatura")), None);
    }

    #[test]
    fn a_group_needs_five_clips() {
        let mut learner = bills_and_food();
        let clip = text("Elektrik faturası ödeme tarihi");
        assert_eq!(suggested(&learner, &clip), Some(BILLS));
        learner.forget(ClipId(5));
        assert_eq!(suggested(&learner, &clip), None);
    }

    #[test]
    fn a_clip_that_fits_two_groups_gets_no_suggestion() {
        let mut learner = bills_and_food();
        let clip = text("Elektrik faturası son ödeme tarihi");
        let same: Vec<Features> = (0..5).map(|_| clip.clone()).collect();
        teach(&mut learner, GroupId(3), same.clone());
        teach(&mut learner, GroupId(4), same);
        assert_eq!(suggested(&learner, &clip), None);
    }

    #[test]
    fn suggestions_follow_a_clip_that_moves() {
        let mut learner = bills_and_food();
        let clips = ["Kargo takip numarası", "Kargo yola çıktı", "Kargo teslim edildi"];
        let clips: Vec<Features> = clips.iter().cycle().take(6).map(|clip| text(clip)).collect();
        teach(&mut learner, BILLS, clips.clone());
        assert_eq!(suggested(&learner, &text("Kargo bugün teslim")), Some(BILLS));
        for (id, clip) in (11..).zip(clips) {
            learner.learn(ClipId(id), FOOD, clip);
        }
        assert_eq!(suggested(&learner, &text("Kargo bugün teslim")), Some(FOOD));
        learner.forget_group(FOOD);
        assert_eq!(suggested(&learner, &text("Kargo bugün teslim")), None);
    }

    #[test]
    fn an_app_that_belongs_to_one_group_is_a_reason() {
        let mut learner = bills_and_food();
        teach(&mut learner, GroupId(3), (0..10).map(|_| image(FIGMA, None)));
        let suggestion = learner.suggest(&image(FIGMA, None)).unwrap();
        assert_eq!(suggestion.group, GroupId(3));
        assert_eq!(suggestion.reason, Reason::App(FIGMA.into()));
        assert_eq!(learner.suggest(&image(WORD, None)), None);
    }

    #[test]
    fn an_app_is_the_same_after_an_update() {
        let mut learner = bills_and_food();
        let old = r"c:\users\ayse\appdata\local\figma\app-124.1\figma.exe";
        let new = r"c:\users\ayse\appdata\local\figma\app-125.0\figma.exe";
        teach(&mut learner, GroupId(3), (0..10).map(|_| image(old, None)));
        let suggestion = learner.suggest(&image(new, None)).unwrap();
        assert_eq!(suggestion.reason, Reason::App(new.into()));
    }

    #[test]
    fn an_app_that_is_used_for_everything_is_no_reason() {
        let mut learner = Learner::new();
        for group in 1..=3 {
            teach(&mut learner, GroupId(group), (0..10).map(|_| image(WORD, None)));
        }
        assert_eq!(learner.suggest(&image(WORD, None)), None);

        let mut learner = bills_and_food();
        teach(&mut learner, GroupId(3), (0..50).map(|_| image(CHROME, None)));
        assert_eq!(learner.suggest(&image(CHROME, None)), None);
    }

    #[test]
    fn a_site_is_a_reason() {
        let mut learner = bills_and_food();
        let page = |path| Some(["https://www.pinterest.com/pin/1", "https://pinterest.com/2"][path]);
        teach(&mut learner, GroupId(3), (0..8).map(|n| image(CHROME, page(n % 2))));
        let suggestion = learner.suggest(&image(CHROME, page(0))).unwrap();
        assert_eq!(suggestion.group, GroupId(3));
        assert_eq!(suggestion.reason, Reason::Site("pinterest.com".into()));
        assert_eq!(learner.suggest(&image(CHROME, Some("https://example.com"))), None);
    }

    #[test]
    fn a_type_alone_never_decides() {
        let mut learner = bills_and_food();
        let color = |hex| Features::new(Kind::Color, hex, Some(CHROME), None);
        teach(&mut learner, GroupId(3), (0..50).map(|_| color("#ff8800")));
        assert_eq!(learner.suggest(&color("#00ff88")), None);
    }

    #[test]
    fn browsers_are_known_on_every_system() {
        for browser in [
            r"c:\program files\google\chrome\application\chrome.exe",
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            "com.apple.Safari",
            "com.microsoft.edgemac",
            "company.thebrowser.Browser",
            "org.mozilla.firefox",
            "google-chrome",
            "/usr/bin/brave-browser",
        ] {
            assert!(is_browser(browser), "{browser}");
        }
        for other in [FIGMA, WORD, "", "com.apple.TextEdit", r"c:\chrome\setup.exe", "searchbar"] {
            assert!(!is_browser(other), "{other}");
        }
    }

    #[test]
    fn a_word_is_shown_once_in_one_form() {
        let learner = bills_and_food();
        let clip = text("Faturası faturalar FATURA: elektrik");
        let words = learner.shared_words(&clip.words, BILLS);
        assert_eq!(words.iter().map(AsRef::as_ref).collect::<Vec<_>>(), ["Faturası", "elektrik"]);
    }

    /// A table in which words of one subject point almost the same way.
    fn table(subjects: &[&[&str]]) -> Arc<WordVectors> {
        let mut rows = Vec::new();
        for (subject, words) in subjects.iter().enumerate() {
            for (at, word) in words.iter().enumerate() {
                let mut vector = vec![0.0f32; 8];
                vector[subject] = 9.0;
                vector[4 + at % 4] = 2.0;
                rows.push((*word, vector));
            }
        }
        let piece = |(text, vector)| Piece { text, inside: false, vector };
        let pieces: Vec<Piece> = rows.iter().map(|(text, vector)| piece((*text, vector))).collect();
        Arc::new(WordVectors::from_bytes(WordVectors::encode(&pieces).unwrap()).unwrap())
    }

    #[test]
    fn meaning_connects_words_that_share_no_letters() {
        let bills = ["fatura", "invoice", "ödeme", "payment", "dekont", "receipt"];
        let food = ["çorba", "soup", "ekmek", "bread", "tuz", "salt"];
        let table = table(&[&bills, &food, &["football"]]);

        let mut learner = Learner::new();
        teach(&mut learner, BILLS, bills[..5].iter().map(|word| text(word)));
        teach(&mut learner, FOOD, food[..5].iter().map(|word| text(word)));
        assert_eq!(learner.suggest(&text("receipt")), None);

        learner.set_vectors(Some(table));
        let suggestion = learner.suggest(&text("receipt")).unwrap();
        assert_eq!((suggestion.group, suggestion.reason), (BILLS, Reason::Meaning));
        assert_eq!(suggested(&learner, &text("salt")), Some(FOOD));
        assert_eq!(learner.suggest(&text("football")), None);
        assert_eq!(learner.suggest(&text("receipt salt")), None);
        let suggestion = learner.suggest(&text("fatura")).unwrap();
        assert_eq!(suggestion.reason, Reason::Words(vec!["fatura".into()]));
    }
}
