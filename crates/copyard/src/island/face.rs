//! What the island says: the words, and the room they need.

use std::sync::Arc;

use copyard_core::{
    AppId, ClipId, ClipRow, GroupColor, GroupId, Kind, Query, smart::Reason, store::SkipReason,
};
use gpui::{App, Font, FontWeight, SharedString, TextRun, WindowTextSystem, black, font, px};

use super::{
    motion::Size,
    place::{MAX_WIDTH, MIN_WIDTH, ROW},
};
use crate::{
    clip::{Item, item::Piece, kind_icon, words},
    model::{
        Model,
        stack::{Entry, Stack, Then},
    },
    ui::{ENTER, FONT, Icon, MONO, shortcut_label},
};

/// The space around the parts of a row, and the size of its picture.
pub const INSET: f32 = 8.;
pub const LEAD: f32 = 22.;
pub const GAP: f32 = 9.;
pub const POCKET: f32 = 24.;
/// Right of the pocket. Its corners are round, so it needs a little more than a circle.
pub const POCKET_INSET: f32 = 11.;
/// The button that ends a stack.
pub const BUTTON: f32 = 28.;

pub const TEXT: f32 = 13.;
pub const CODE: f32 = 12.;
pub const QUIET: f32 = 12.;
pub const LINE: f32 = 18.;
/// Between the text and the quiet words after it.
pub const TAIL_GAP: f32 = 8.;

/// Between two words.
const WORD_GAP: f32 = 3.;

/// A message gets no longer than this many lines.
const MESSAGE_LINES: usize = 3;

pub const CHIP: f32 = 28.;
pub const CHIP_GAP: f32 = 6.;
pub const CHIP_PAD: f32 = 9.;
pub const CHIP_ICON: f32 = 16.;
pub const CHIP_TEXT: f32 = 12.5;
/// A folder's name gets no wider than this on a chip.
const CHIP_NAME: f32 = 124.;
const CHIP_REASON: f32 = 92.;
/// What comes next on a stack is cut off here.
const STEP_WORDS: f32 = 96.;
/// The last one that is shown can be shorter, but not than this.
const FEWEST_WORDS: f32 = 40.;
/// Around the words of the keys at the end of a stack's second row.
pub const KEY_PAD: f32 = 8.;
pub const KEY_GAP: f32 = 4.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Receipt(ClipId),
    /// A clip found its folder or was pinned.
    Done,
    Stack,
    Problem,
}

/// What stands at the left end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lead {
    App(Option<AppId>, Icon),
    Picture(ClipId),
    Swatch(gpui::Hsla),
    Secret,
    Folder(GroupColor),
    Pin,
    Problem,
    /// The pocket stands there itself.
    Pocket,
}

impl Lead {
    /// Whether the two look the same. An app's icon does, whatever was copied from it.
    pub fn looks_like(&self, other: &Lead) -> bool {
        match (self, other) {
            (Lead::App(Some(app), _), Lead::App(Some(other), _)) => app == other,
            _ => self == other,
        }
    }
}

/// What a card in the pocket is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Holds {
    #[default]
    Paper,
    Picture(ClipId),
    Color(gpui::Hsla),
}

/// The quiet part after the text.
#[derive(Clone, Debug, PartialEq)]
pub enum Tail {
    Nothing,
    Words(SharedString),
    /// The clip is in this folder.
    Folder(SharedString, GroupColor),
    /// The clip would fit into this folder.
    Question(SharedString, GroupColor),
}

/// The folder in front of its name, and the space around the two in a question.
const FOLDER: f32 = 19.;
pub const QUESTION_PAD: f32 = 8.;

/// What the island shows, except for the second row.
#[derive(Clone, Debug)]
pub struct Face {
    pub subject: Subject,
    pub lead: Lead,
    /// The number of clips on a stack. It stands before the text and rolls on its own.
    pub count: Option<SharedString>,
    pub text: Piece,
    pub code: bool,
    pub tail: Tail,
    /// With the space after it.
    pub count_width: f32,
    /// The width of the text when nothing is cut off.
    pub text_width: f32,
    pub tail_width: f32,
    /// How many lines the text has. Only messages have more than one.
    pub lines: usize,
    /// Cards that lie in the pocket, for the stack.
    pub cards: usize,
}

/// A folder to file the clip into.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub group: GroupId,
    pub name: SharedString,
    pub color: GroupColor,
    /// Why Copyard suggests it, in one or two words. `None` for the others.
    pub reason: Option<SharedString>,
    pub suggested: bool,
    pub name_width: f32,
    pub reason_width: f32,
}

/// Something on a stack to go on from.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// Its place in the stack.
    pub index: usize,
    pub words: SharedString,
    pub words_width: f32,
}

/// The way through a stack: the one before, those that come next, and the key after a paste.
#[derive(Clone, Debug, PartialEq)]
pub struct Steps {
    pub goes_back: bool,
    pub next: Vec<Step>,
    pub then: Then,
    /// The word before the keys, and the keys.
    pub lead: (SharedString, f32),
    pub keys: [(Then, SharedString, f32); 2],
}

/// Measures text without a window.
pub struct Ruler(WindowTextSystem);

impl Ruler {
    pub fn new(cx: &App) -> Ruler {
        Ruler(WindowTextSystem::new(cx.text_system().clone()))
    }

    fn run(text: &str, font: Font) -> TextRun {
        TextRun {
            len: text.len(),
            font,
            color: black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    fn width(&self, text: &SharedString, font: Font, size: f32) -> f32 {
        let run = Self::run(text, font);
        // Rounded up, or the last letter is cut off for a hundredth of a pixel.
        f32::from(self.0.shape_line(text.clone(), px(size), &[run], None).width()).ceil() + 1.
    }

    fn quiet(&self, text: &SharedString) -> f32 {
        self.width(text, font(FONT), QUIET)
    }

    /// How many lines `text` needs at this width.
    fn lines(&self, text: &SharedString, width: f32) -> usize {
        let run = Self::run(text, strong(FONT));
        let lines = self.0.shape_text(text.clone(), px(TEXT), &[run], Some(px(width)), None);
        lines.map_or(1, |lines| lines.iter().map(|line| line.wrap_boundaries().len() + 1).sum())
    }
}

/// The font of the text in the first row.
pub fn strong(family: &'static str) -> Font {
    Font { weight: FontWeight::MEDIUM, ..font(family) }
}

fn plain(text: impl Into<SharedString>) -> Piece {
    Piece { text: text.into(), ..Piece::default() }
}

impl Face {
    fn new(subject: Subject, lead: Lead, text: Piece, tail: Tail, ruler: &Ruler) -> Face {
        let text_width = ruler.width(&text.text, strong(FONT), TEXT);
        let tail_width = match &tail {
            Tail::Nothing => 0.,
            Tail::Words(words) => ruler.quiet(words),
            Tail::Folder(name, _) => (ruler.quiet(name) + FOLDER).min(150.),
            Tail::Question(name, _) => (ruler.quiet(name) + FOLDER + 2. * QUESTION_PAD + 2.).min(170.),
        };
        Face {
            subject,
            lead,
            count: None,
            text,
            code: false,
            tail,
            count_width: 0.,
            text_width,
            tail_width,
            lines: 1,
            cards: 1,
        }
    }

    /// Tells that a copy arrived. `again` when Copyard had it already.
    pub fn receipt(row: &ClipRow, again: bool, model: &Model, ruler: &Ruler) -> Face {
        let item = Item::new(row.clone(), "");
        let lead = match row.kind {
            _ if row.sensitive => Lead::Secret,
            Kind::Image => Lead::Picture(row.id),
            Kind::Color => match item.swatch {
                Some(color) => Lead::Swatch(color),
                None => Lead::App(row.app, kind_icon(row.kind)),
            },
            _ => Lead::App(row.app, kind_icon(row.kind)),
        };
        let folder = row.group.and_then(|group| model.group(group));
        let fits = model.suggestion(row.id).filter(|_| !again && row.group.is_none());
        let fits = fits.and_then(|suggestion| model.group(suggestion.group));
        let tail = match folder {
            None if let Some(group) = fits => Tail::Question(format!("{}?", group.name).into(), group.color),
            Some(group) if again => Tail::Words(format!("Already in {}", group.name).into()),
            None if again => Tail::Words("Already there".into()),
            Some(group) => Tail::Folder(SharedString::new(group.name.clone()), group.color),
            None => about(row).map_or(Tail::Nothing, |words| Tail::Words(words.into())),
        };
        let code = row.kind == Kind::Code && !row.sensitive && row.title.is_none();
        let text = headline(row, item);
        let mut face = Face::new(Subject::Receipt(row.id), lead, text, tail, ruler);
        if code {
            face.code = true;
            face.text_width = ruler.width(&face.text.text, strong(MONO), CODE);
        }
        face
    }

    pub fn filed(name: &str, color: GroupColor, ruler: &Ruler) -> Face {
        let text = plain(format!("Moved to {name}"));
        Face::new(Subject::Done, Lead::Folder(color), text, Tail::Nothing, ruler)
    }

    pub fn pinned(ruler: &Ruler) -> Face {
        Face::new(Subject::Done, Lead::Pin, plain("Pinned"), Tail::Nothing, ruler)
    }

    pub fn stack(stack: &Stack, model: &Model, ruler: &Ruler) -> Face {
        let left = stack.left();
        let text = match stack {
            stack if stack.is_empty() && stack.has_ended_pause() => {
                "Recording again. Copy things one after another"
            }
            stack if stack.is_empty() => "Copy things one after another",
            stack if stack.is_collecting() && left == 1 => "clip",
            stack if stack.is_collecting() => "clips",
            stack if !stack.has_begun() => "to paste",
            _ => "left",
        };
        let next = |label: &str| match stack.next() {
            Some(next) => {
                let start: String = beginning(next, model).chars().take(36).collect();
                Tail::Words(format!("{label}: {start}").into())
            }
            None => Tail::Nothing,
        };
        let tail = match stack {
            stack if stack.is_sleeping() => Tail::Words("Paused".into()),
            stack if stack.is_collecting() => Tail::Nothing,
            // Whoever does this for the first time does not know yet how it goes on.
            stack if !stack.has_begun() => next(&shortcut_label("secondary-v")),
            _ => next("Next"),
        };
        let mut face = Face::new(Subject::Stack, Lead::Pocket, plain(text), tail, ruler);
        face.tail_width = face.tail_width.min(210.);
        face.cards = left;
        if !stack.is_empty() {
            let count = SharedString::from(words::thousands(left as u32));
            face.count_width = ruler.width(&count, strong(FONT), TEXT) + WORD_GAP;
            face.count = Some(count);
        }
        face
    }

    /// Says that a copy is not in the history, unless the user knows that well enough.
    pub fn not_kept(reason: SkipReason, ruler: &Ruler) -> Option<Face> {
        let (lead, text) = match reason {
            SkipReason::Secret => (Lead::Secret, "Not kept, it looks like a password"),
            SkipReason::TooLarge => (Lead::Problem, "Not kept, it is too large"),
            SkipReason::Empty | SkipReason::TypeOff => return None,
        };
        Some(Face::new(Subject::Problem, lead, plain(text), Tail::Nothing, ruler))
    }

    pub fn problem(text: &str, ruler: &Ruler) -> Face {
        // Line breaks would leave gaps where the text wraps by itself.
        let text = plain(text.split_whitespace().collect::<Vec<_>>().join(" "));
        let mut face = Face::new(Subject::Problem, Lead::Problem, text, Tail::Nothing, ruler);
        face.lines = ruler.lines(&face.text.text, face.text_room()).clamp(1, MESSAGE_LINES);
        face
    }

    /// Whether the line looks the same.
    pub fn reads_like(&self, other: &Face) -> bool {
        (self.subject, &self.count, &self.text, &self.tail)
            == (other.subject, &other.count, &other.text, &other.tail)
    }

    /// What falls into the pocket.
    pub fn holds(&self) -> Holds {
        match self.lead {
            Lead::Picture(clip) => Holds::Picture(clip),
            Lead::Swatch(color) => Holds::Color(color),
            _ => Holds::Paper,
        }
    }

    /// Where the text begins, after the number.
    pub fn text_at(&self) -> f32 {
        let lead = match self.lead {
            Lead::Pocket => POCKET_INSET + POCKET,
            _ => INSET + LEAD,
        };
        lead + GAP + self.count_width
    }

    /// What is needed right of the words.
    fn after_words(&self) -> f32 {
        match self.subject {
            Subject::Receipt(_) | Subject::Done => GAP + 3. + POCKET + POCKET_INSET,
            Subject::Stack => GAP - 3. + BUTTON + (ROW - BUTTON) / 2.,
            Subject::Problem => 2. * INSET,
        }
    }

    /// The most the text can get.
    fn text_room(&self) -> f32 {
        let tail = if self.tail_width > 0. { self.tail_width + TAIL_GAP } else { 0. };
        MAX_WIDTH - self.text_at() - tail - self.after_words()
    }

    /// The width of the text on the island.
    pub fn text_shown(&self) -> f32 {
        self.text_width.min(self.text_room())
    }

    pub fn size(&self) -> Size {
        let tail = if self.tail_width > 0. { self.tail_width + TAIL_GAP } else { 0. };
        let width = self.text_at() + self.text_shown() + tail + self.after_words();
        Size { width: width.clamp(MIN_WIDTH, MAX_WIDTH), height: ROW + (self.lines - 1) as f32 * LINE }
    }

    pub fn clip(&self) -> Option<ClipId> {
        match self.subject {
            Subject::Receipt(clip) => Some(clip),
            _ => None,
        }
    }
}

/// The one line a clip gets.
fn headline(row: &ClipRow, item: Item) -> Piece {
    match row.kind {
        _ if row.sensitive => match &row.title {
            Some(title) => plain(SharedString::new(title.clone())),
            None => plain("Password or key"),
        },
        Kind::Image if row.title.is_none() => plain(row.kind.label()),
        // A long line was cut after its first sentence, and there is room for the rest.
        Kind::Text if row.lines <= 1 && row.title.is_none() => plain(opening_words(row)),
        _ => item.head,
    }
}

/// How a clip begins, in one line. Never anything of a secret.
fn opening_words(row: &ClipRow) -> String {
    const ENOUGH: usize = 160;
    if row.sensitive {
        return row.title.as_deref().unwrap_or("Password or key").to_owned();
    }
    let words = words::words(row);
    let text = match row.kind {
        Kind::Image if row.title.is_none() => row.kind.label().to_owned(),
        Kind::Text if row.title.is_none() => format!("{} {}", words.head, words.body),
        _ => words.head,
    };
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(ENOUGH).collect()
}

/// How something on a stack begins.
fn beginning(entry: &Entry, model: &Model) -> String {
    let words = match entry {
        Entry::Part(_, part) => part.split_whitespace().collect::<Vec<_>>().join(" "),
        Entry::Clip(clip) | Entry::Fresh(Some(clip)) => {
            model.detail(*clip).map(|clip| opening_words(&clip.row)).unwrap_or_default()
        }
        Entry::Fresh(None) => "What you just copied".into(),
    };
    if words.is_empty() { "Empty".into() } else { words }
}

/// What the line does not say about a new clip.
fn about(row: &ClipRow) -> Option<String> {
    match row.kind {
        _ if row.sensitive => Some("Hidden".into()),
        Kind::Files if row.files > 1 => Some(format!("and {} more", row.files - 1)),
        Kind::Image => words::dimensions(row),
        Kind::Text | Kind::Code if row.lines > 1 => Some(words::count(row.lines, "line")),
        _ => None,
    }
}

/// The folders for the second row: the one Copyard suggests, then those that were used last,
/// then the fullest. Only as many as fit next to each other.
pub fn choices(
    row: &ClipRow,
    model: &mut Model,
    ruler: &Ruler,
    cx: &mut gpui::Context<Model>,
) -> Vec<Choice> {
    const MOST: usize = 4;
    const RECENT: usize = 80;
    let suggestion = model.suggestion(row.id).cloned();
    let recent = model.page(&Query::default(), 0, RECENT, cx).rows;
    let mut fullest: Vec<_> = model.groups().iter().filter(|group| group.count > 0).collect();
    fullest.sort_by_key(|group| std::cmp::Reverse(group.count));
    let mut found: Vec<GroupId> = Vec::new();
    let candidates = suggestion
        .iter()
        .map(|suggestion| suggestion.group)
        .chain(recent.iter().filter_map(|row| row.group))
        .chain(fullest.iter().map(|group| group.id))
        .chain(model.groups().iter().map(|group| group.id));
    for group in candidates {
        if found.len() < MOST && row.group != Some(group) && !found.contains(&group) {
            found.push(group);
        }
    }
    let mut choices: Vec<Choice> = found
        .into_iter()
        .filter_map(|id| model.group(id))
        .map(|group| {
            let name = SharedString::new(group.name.clone());
            let suggested = suggestion.as_ref().filter(|suggestion| suggestion.group == group.id);
            let reason = suggested.and_then(|suggestion| reason(&suggestion.reason, model));
            Choice {
                group: group.id,
                name_width: ruler.width(&name, strong(FONT), CHIP_TEXT).min(CHIP_NAME),
                reason_width: reason.as_ref().map_or(0., |reason| ruler.quiet(reason).min(CHIP_REASON)),
                name,
                color: group.color,
                suggested: suggested.is_some(),
                reason,
            }
        })
        .collect();
    while choices.len() > 1 && choices_width(&choices) > MAX_WIDTH {
        choices.pop();
    }
    choices
}

impl Choice {
    #[cfg(feature = "snapshots")]
    pub fn suggest(&mut self, reason: &'static str, ruler: &Ruler) {
        let reason = SharedString::from(reason);
        (self.suggested, self.reason_width) = (true, ruler.quiet(&reason).min(CHIP_REASON));
        self.reason = Some(reason);
    }

    pub fn width(&self) -> f32 {
        let reason = if self.reason_width > 0. { self.reason_width + 5. } else { 0. };
        CHIP_PAD + CHIP_ICON + 5. + self.name_width + reason + CHIP_PAD + 2.
    }
}

impl Step {
    /// The space around the words, with the edge.
    const AROUND: f32 = 2. * CHIP_PAD + 2.;

    pub fn width(&self) -> f32 {
        self.words_width + Self::AROUND
    }
}

impl Steps {
    pub fn of(stack: &Stack, model: &Model, ruler: &Ruler) -> Steps {
        let label = |words: &'static str| {
            let words = SharedString::from(words);
            let width = ruler.width(&words, strong(FONT), CHIP_TEXT);
            (words, width)
        };
        let key = |then: Then, words: &'static str| {
            let (words, width) = label(words);
            (then, words, width + 2. * KEY_PAD + 2.)
        };
        let then = SharedString::from("then");
        let mut steps = Steps {
            goes_back: stack.can_go_back(),
            next: Vec::new(),
            then: stack.then(),
            lead: (then.clone(), ruler.quiet(&then)),
            keys: [key(Then::Tab, "Tab"), key(Then::Enter, ENTER)],
        };
        for (index, entry) in stack.waiting() {
            let words: String = beginning(entry, model).chars().take(40).collect();
            let words = SharedString::from(words);
            let words_width = ruler.width(&words, strong(FONT), CHIP_TEXT).min(STEP_WORDS);
            let room = MAX_WIDTH - steps.width() - CHIP_GAP - Step::AROUND;
            if room < words_width.min(FEWEST_WORDS) {
                break;
            }
            steps.next.push(Step { index, words, words_width: words_width.min(room) });
        }
        steps
    }

    /// The whole second row.
    pub fn width(&self) -> f32 {
        let next: f32 = self.next.iter().map(|step| step.width() + CHIP_GAP).sum();
        2. * INSET + CHIP + CHIP_GAP + next + self.keys_width()
    }

    pub fn keys_width(&self) -> f32 {
        let keys: f32 = self.keys.iter().map(|(.., width)| width + KEY_GAP).sum();
        // A little air between the steps and the keys.
        6. + self.lead.1 + 2. + keys
    }
}

/// The whole second row, with the pin at its end.
pub fn choices_width(choices: &[Choice]) -> f32 {
    let chips: f32 = choices.iter().map(|choice| choice.width() + CHIP_GAP).sum();
    2. * INSET + chips + CHIP
}

/// Why Copyard thinks so, in one or two words.
fn reason(reason: &Reason, model: &Model) -> Option<SharedString> {
    match reason {
        Reason::Rule => Some("your rule".into()),
        Reason::App(key) => model.app_by_key(key).map(|app| SharedString::from(format!("from {}", app.name))),
        Reason::Site(host) => Some(host.strip_prefix("www.").unwrap_or(host).to_owned().into()),
        Reason::Words(words) => words.first().map(|word: &Arc<str>| SharedString::new(word.clone())),
        Reason::Meaning => Some("similar".into()),
    }
}
