//! What the island says: the words, and the room they need.

use std::sync::Arc;

use copyard_core::{
    AppId, ClipId, ClipRow, GroupColor, GroupId, Kind, Query, lang, smart::Reason, store::SkipReason, t,
};
use gpui::{App, Font, FontWeight, SharedString, TextRun, WindowTextSystem, black, font, px};

use super::{
    motion::Size,
    place::{Layout, MAX_WIDTH, MIN_WIDTH, Place},
};
use crate::{
    clip::{Item, item::Piece, kind_icon, words},
    model::{
        Model,
        stack::{Entry, Stack, Then},
    },
    ui::{ENTER, FONT, Icon, MONO, shortcut_label},
};

/// The space around the second row.
pub const INSET: f32 = 8.;
/// Between the lead and the words after it.
const GAP: f32 = 9.;
/// Beside the words that stand alone below a camera housing, away from the round corners.
const BESIDE: f32 = 20.;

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
    /// How many lines the text has. Only messages have more than one. See [`Face::fit`].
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
            Some(group) if again => Tail::Words(t!("Already in {folder}", folder = group.name).into()),
            None if again => Tail::Words(t!("Already there").into()),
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
        let text = plain(t!("Moved to {folder}", folder = name));
        Face::new(Subject::Done, Lead::Folder(color), text, Tail::Nothing, ruler)
    }

    pub fn pinned(ruler: &Ruler) -> Face {
        Face::new(Subject::Done, Lead::Pin, plain(t!("Pinned", in "a message")), Tail::Nothing, ruler)
    }

    pub fn stack(stack: &Stack, model: &Model, ruler: &Ruler) -> Face {
        let left = stack.left();
        let number = words::thousands(left as u32);
        let text = match stack {
            stack if stack.is_empty() && stack.has_ended_pause() => {
                t!("Recording again. Copy things one after another").to_owned()
            }
            stack if stack.is_empty() => t!("Copy things one after another").to_owned(),
            stack if stack.is_collecting() => words::count(left as u32, "clip"),
            stack if !stack.has_begun() => t!("{number} to paste", number),
            _ => t!("{number} left", number),
        };
        // The number rolls on its own, so the text goes on after it.
        let (count, text) = match text.strip_prefix(&number) {
            Some(rest) => (Some(SharedString::from(number)), rest.trim_start().to_owned()),
            None => (None, text),
        };
        let next = |say: fn(String) -> String| match stack.next() {
            Some(next) => Tail::Words(say(beginning(next, model).chars().take(36).collect()).into()),
            None => Tail::Nothing,
        };
        let tail = match stack {
            stack if stack.is_sleeping() => Tail::Words(t!("Paused").into()),
            stack if stack.is_collecting() => Tail::Nothing,
            // Whoever does this for the first time does not know yet how it goes on.
            stack if !stack.has_begun() => next(|clip| format!("{}: {clip}", shortcut_label("secondary-v"))),
            _ => next(|clip| t!("Next: {clip}", clip)),
        };
        let mut face = Face::new(Subject::Stack, Lead::Pocket, plain(text), tail, ruler);
        face.tail_width = face.tail_width.min(210.);
        face.cards = left;
        if let Some(count) = count {
            face.count_width = ruler.width(&count, strong(FONT), TEXT) + WORD_GAP;
            face.count = Some(count);
        }
        face
    }

    /// Says that a copy is not in the history, unless the user knows that well enough.
    pub fn not_kept(reason: SkipReason, ruler: &Ruler) -> Option<Face> {
        let (lead, text) = match reason {
            SkipReason::Secret => (Lead::Secret, t!("Not kept, it looks like a password")),
            SkipReason::TooLarge => (Lead::Problem, t!("Not kept, it is too large")),
            SkipReason::Empty | SkipReason::TypeOff => return None,
        };
        Some(Face::new(Subject::Problem, lead, plain(text), Tail::Nothing, ruler))
    }

    pub fn problem(text: &str, ruler: &Ruler) -> Face {
        // Line breaks would leave gaps where the text wraps by itself.
        let text = plain(text.split_whitespace().collect::<Vec<_>>().join(" "));
        Face::new(Subject::Problem, Lead::Problem, text, Tail::Nothing, ruler)
    }

    /// Breaks a message into lines for the place it is shown on.
    pub fn fit(&mut self, place: &Place, ruler: &Ruler) {
        if self.subject != Subject::Problem {
            return;
        }
        let (text, room) = (&self.text.text, self.text_room(&place.layout()));
        let lines = ruler.lines(text, room);
        self.lines = lines.clamp(1, MESSAGE_LINES);
        if !place.has_housing() || !(2..=MESSAGE_LINES).contains(&lines) {
            return;
        }
        // Lines in the middle look best when they are about as long as each other, so they get only as
        // much width as they need.
        let (mut narrow, mut wide) = (room / 2., room);
        while wide - narrow > 2. {
            let width = (narrow + wide) / 2.;
            if ruler.lines(text, width) > lines { narrow = width } else { wide = width }
        }
        self.text_width = (wide + 2.).ceil().min(room);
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

    /// Where the text begins, after the number, on an island of this width.
    pub fn text_at(&self, layout: &Layout, width: f32) -> f32 {
        if layout.head > 0. {
            return (width - self.words(layout)) / 2. + self.count_width;
        }
        let end = if self.lead == Lead::Pocket { layout.pocket } else { layout.lead };
        end.inset + end.side + GAP + self.count_width
    }

    /// The width of the number, the text and what stands after it.
    fn words(&self, layout: &Layout) -> f32 {
        self.count_width + self.text_shown(layout) + self.after_text()
    }

    /// The tail with the space before it.
    fn after_text(&self) -> f32 {
        if self.tail_width > 0. { self.tail_width + TAIL_GAP } else { 0. }
    }

    /// What is needed right of the words.
    fn after_words(&self, layout: &Layout) -> f32 {
        match self.subject {
            Subject::Receipt(_) | Subject::Done => GAP + 3. + layout.pocket.side + layout.pocket.inset,
            Subject::Stack => GAP - 3. + layout.button.side + layout.button.inset,
            Subject::Problem => layout.lead.inset + INSET,
        }
    }

    /// The most the text can get.
    fn text_room(&self, layout: &Layout) -> f32 {
        let around = match layout.head > 0. {
            true => 2. * BESIDE + self.count_width,
            false => self.text_at(layout, MAX_WIDTH) + self.after_words(layout),
        };
        MAX_WIDTH - around - self.after_text()
    }

    /// The width of the text on the island.
    pub fn text_shown(&self, layout: &Layout) -> f32 {
        self.text_width.min(self.text_room(layout))
    }

    /// The room for all of it. Below a housing nothing but the words needs any.
    pub fn size(&self, layout: &Layout) -> Size {
        let width = match layout.head > 0. {
            true => self.words(layout) + 2. * BESIDE,
            false => {
                self.text_at(layout, MAX_WIDTH)
                    + self.text_shown(layout)
                    + self.after_text()
                    + self.after_words(layout)
            }
        };
        let height = layout.row + (self.lines - 1) as f32 * LINE;
        Size { width: width.clamp(MIN_WIDTH, MAX_WIDTH), height }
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
            None => plain(t!("Password or key")),
        },
        Kind::Image if row.title.is_none() => plain(lang::text(row.kind.label())),
        // A long line was cut after its first sentence, and there is room for the rest.
        Kind::Text if row.lines <= 1 && row.title.is_none() => plain(opening_words(row)),
        _ => item.head,
    }
}

/// How a clip begins, in one line. Never anything of a secret.
fn opening_words(row: &ClipRow) -> String {
    const ENOUGH: usize = 160;
    if row.sensitive {
        return row.title.as_deref().unwrap_or(t!("Password or key")).to_owned();
    }
    let words = words::words(row);
    let text = match row.kind {
        Kind::Image if row.title.is_none() => lang::text(row.kind.label()).to_owned(),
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
        Entry::Fresh(None) => t!("What you just copied").into(),
    };
    if words.is_empty() { t!("Empty").into() } else { words }
}

/// What the line does not say about a new clip.
fn about(row: &ClipRow) -> Option<String> {
    match row.kind {
        _ if row.sensitive => Some(t!("Hidden").into()),
        Kind::Files if row.files > 1 => Some(t!("and {number} more", number = row.files - 1)),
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
        let then = SharedString::from(t!("then"));
        let mut steps = Steps {
            goes_back: stack.can_go_back(),
            next: Vec::new(),
            then: stack.then(),
            lead: (then.clone(), ruler.quiet(&then)),
            keys: [key(Then::Tab, t!("Tab")), key(Then::Enter, lang::text(ENTER))],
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
        Reason::Rule => Some(t!("your rule").into()),
        Reason::App(key) => {
            model.app_by_key(key).map(|app| SharedString::from(t!("from {app}", app = app.name)))
        }
        Reason::Site(host) => Some(host.strip_prefix("www.").unwrap_or(host).to_owned().into()),
        Reason::Words(words) => words.first().map(|word: &Arc<str>| SharedString::new(word.clone())),
        Reason::Meaning => Some(t!("similar").into()),
    }
}
