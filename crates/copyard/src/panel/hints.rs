//! What the search understands. Words like "link yesterday" are offered as filters, and Tab
//! puts them in front of the text. When nothing contains the words, the list shows what they
//! mean, or what was meant before a typing mistake, or with the word list what is about the
//! same. And from a clip that was found, one key leads to what was copied around it.

use std::time::{Duration, Instant};

use copyard_core::{
    ClipId, Kind, KindSet, Query,
    lang::inner,
    meaning::{Meaning, Sense},
    settings::PanelView,
    store::Close,
    t,
};
use gpui::{
    AnimationExt, AnyElement, App, AsyncApp, Context, Div, ElementId, FontWeight, InteractiveElement,
    IntoElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, Task, WeakEntity,
    Window, div, ease_out_quint, prelude::FluentBuilder, px,
};

use super::{Panel, hybrid::active_type, layout::BANNER, spot::Spot};
use crate::{
    clip::{kind_icon, kind_plural},
    phrase::{Phrase, joined, quoted},
    theme::{ActiveTheme, Theme},
    ui::{
        Icon, Tooltip, column, key_cap, key_caps,
        motion::{now, seconds},
        row,
    },
};

/// The amber mark on the clip in the middle stays, and then fades.
const MARK_STAYS: f32 = 0.9;
const MARK_FADES: f32 = 0.9;

/// The offer is not wider than this, and shrinks down to its icon and key for a longer text.
const OFFER: f32 = 170.;
const SMALLEST_OFFER: f32 = 62.;

/// The typed text keeps at most this much room next to the offer.
const TEXT: f32 = 190.;

/// What a text is about is only looked for when nobody types for a moment. The beginning of a
/// word is about something else.
const PAUSE: Duration = Duration::from_millis(180);

/// The line for several filters, with the space below it.
const CHIPS: f32 = 34.;
const GAP: f32 = 6.;

/// What the panel knows about the search beyond its text.
#[derive(Default)]
pub(super) struct Finding {
    /// Filters that were taken out of the text and stand in front of it.
    filters: Vec<Sense>,
    /// The search before they were taken, until something else is typed.
    before: Option<Box<Before>>,
    /// What words in the text could mean.
    offer: Meaning,
    /// Why the list shows something that does not contain the text.
    answer: Answer,
    /// Looks for clips that are about the same.
    looking: Option<Task<()>>,
    around: Option<Around>,
}

#[derive(Default)]
enum Answer {
    /// It does, or it is empty.
    #[default]
    Plain,
    /// The clips the words mean.
    Understood,
    /// Clips with a word that is close to the typed one, and which one it is.
    Close(Close, usize),
    /// Clips that could be about the same. The query finds them again.
    Similar(Query),
}

/// A search to come back to.
struct Before {
    text: String,
    spot: Spot,
    kinds: KindSet,
    filters: Vec<Sense>,
    clip: Option<ClipId>,
    before: Option<Box<Before>>,
}

/// The history around one clip.
struct Around {
    clip: ClipId,
    since: Instant,
    before: Box<Before>,
}

impl Finding {
    pub fn is_filtered(&self) -> bool {
        !self.filters.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Finding::default();
    }

    pub fn leave_around(&mut self) {
        self.around = None;
    }

    /// The text changed, so the search before is not what was there a moment ago.
    pub fn typed(&mut self) {
        self.before = None;
    }

    /// Lets go of a filter another part of the panel takes over.
    pub fn drop_for_kinds(&mut self) {
        self.filters.retain(|filter| !matches!(filter, Sense::Kinds(_)));
    }

    pub fn drop_for_spot(&mut self, spot: Spot) {
        self.filters.retain(|filter| !overrules(filter, spot));
    }

    pub fn narrow(&self, query: &mut Query) {
        self.filters.iter().for_each(|filter| filter.narrow(query));
    }

    /// How much of the amber mark is left on the clip in the middle.
    fn mark(&self, clip: ClipId, now: Instant, is_still: bool) -> f32 {
        match self.around.as_ref().filter(|around| around.clip == clip) {
            None => 0.,
            Some(_) if is_still => 1.,
            Some(around) => 1. - ((seconds(around.since, now) - MARK_STAYS) / MARK_FADES).clamp(0., 1.),
        }
    }

    pub fn moves(&self, now: Instant) -> bool {
        self.around.as_ref().is_some_and(|around| seconds(around.since, now) < MARK_STAYS + MARK_FADES)
    }
}

/// Whether a filter and a place in the history cannot count at the same time.
fn overrules(filter: &Sense, spot: Spot) -> bool {
    match filter {
        Sense::Time(_) => matches!(spot, Spot::Today | Spot::Yesterday | Spot::Week),
        Sense::App(_) => matches!(spot, Spot::App(_)),
        Sense::Folder(_) | Sense::Pinned => {
            matches!(spot, Spot::Folder(_) | Spot::Pinned | Spot::Unfiled | Spot::For(_))
        }
        Sense::Kinds(_) => false,
    }
}

impl Panel {
    // Searching

    /// Reads what the text could mean, and if nothing contains it, shows that instead.
    pub(super) fn look_further(&mut self, cx: &mut Context<Self>) {
        let before = std::mem::take(&mut self.finding.answer);
        self.finding.offer = Meaning::default();
        self.finding.looking = None;
        let text = self.search.read(cx).value();
        if text.trim().is_empty() {
            return;
        }
        self.model.update(cx, |model, cx| model.read_meanings(cx));
        let plain = self.query(cx);
        // What is chosen already is no news.
        let is_news = |sense: &Sense| {
            let mut query = plain.clone();
            sense.narrow(&mut query);
            query != plain
        };
        let mut offer = self.model.read(cx).understand(&text);
        offer.senses.retain(is_news);
        let understood = (!offer.is_empty()).then(|| self.query_of(&offer, cx));
        self.finding.offer = offer;
        if !self.feed.is_empty() {
            return;
        }
        if let Some(understood) = &understood {
            self.feed.show(understood.clone(), &self.model, cx);
            if !self.feed.is_empty() {
                self.finding.answer = Answer::Understood;
                return;
            }
        }
        // The list does not go empty between two words that mean something.
        let mut unfinished = self.model.read(cx).understand_unfinished(&text).unwrap_or_default();
        unfinished.senses.retain(is_news);
        if !unfinished.is_empty() {
            self.feed.show(self.query_of(&unfinished, cx), &self.model, cx);
            if !self.feed.is_empty() {
                self.finding.offer = unfinished;
                self.finding.answer = Answer::Understood;
                return;
            }
        }
        // A word that is spelled right is no typing mistake.
        let is_right = self.model.read(cx).words().knows(&plain.text);
        let searches: Vec<Query> = understood.into_iter().chain([plain]).collect();
        if !is_right && self.look_for_close_words(&searches, cx) {
            return;
        }
        if !unfinished.is_empty() {
            self.finding.offer = unfinished;
        }
        // The guesses for one letter less stay until there are better ones.
        let shown = match before {
            Answer::Similar(guesses) => {
                self.finding.answer = Answer::Similar(guesses.clone());
                Some(guesses)
            }
            _ => searches.last().cloned(),
        };
        self.feed.show(shown.unwrap_or_default(), &self.model, cx);
        self.look_for_meaning(searches, is_right, cx);
    }

    /// Shows clips with a word that is close to a typed one that is in none.
    fn look_for_close_words(&mut self, searches: &[Query], cx: &mut Context<Self>) -> bool {
        let mut close =
            searches.iter().map(|query| self.model.update(cx, |model, cx| model.close_to(query, cx)));
        let Some(close) = close.find_map(|close| close) else { return false };
        self.feed.show(close.words[0].1.clone(), &self.model, cx);
        self.finding.answer = Answer::Close(close, 0);
        true
    }

    /// Shows clips that are about the same as the first of these searches that has some. If there
    /// are none, close words are the last resort, unless they were looked for already.
    fn look_for_meaning(&mut self, searches: Vec<Query>, then_close_words: bool, cx: &mut Context<Self>) {
        if self.model.read(cx).words().list().is_none() {
            return;
        }
        self.finding.looking = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(PAUSE).await;
            let similar = |this: &mut Self, cx: &mut Context<Self>| {
                this.model.update(cx, |model, cx| model.similar(searches.clone(), cx))
            };
            let Ok(similar) = this.update(cx, similar) else { return };
            let similar = similar.await;
            let _ = this.update(cx, |this, cx| {
                this.finding.looking = None;
                match similar {
                    Some(similar) => {
                        this.feed.show(similar.clone(), &this.model, cx);
                        this.finding.answer = Answer::Similar(similar);
                    }
                    None if then_close_words && this.look_for_close_words(&searches, cx) => {}
                    None if matches!(this.finding.answer, Answer::Similar(_)) => {
                        this.finding.answer = Answer::Plain;
                        this.feed.show(searches.last().cloned().unwrap_or_default(), &this.model, cx);
                    }
                    None => return,
                }
                this.restart_menu(cx);
                this.cursor_moved(cx);
            });
        }));
    }

    /// The search with the words of `meaning` as filters.
    fn query_of(&self, meaning: &Meaning, cx: &App) -> Query {
        let mut query = self.model.read(cx).parse(&meaning.rest, &self.base_query());
        meaning.senses.iter().for_each(|sense| sense.narrow(&mut query));
        query
    }

    /// The search without its text.
    pub(super) fn base_query(&self) -> Query {
        let mut query = Query { kinds: self.kinds, ..self.spot.query() };
        self.finding.narrow(&mut query);
        query
    }

    /// Shows the clips with another one of the close words.
    fn show_close(&mut self, index: usize, cx: &mut Context<Self>) {
        let Answer::Close(close, chosen) = &mut self.finding.answer else { return };
        let Some((_, query)) = close.words.get(index) else { return };
        *chosen = index;
        self.feed.show(query.clone(), &self.model, cx);
        self.restart_menu(cx);
        self.cursor_moved(cx);
    }

    // Taking what is offered, and giving it back

    /// Tab: the words that were understood become filters. Returns whether there were some.
    pub(super) fn take_offer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let before = self.remember_search(cx);
        if let Answer::Close(close, chosen) = &self.finding.answer {
            // The word that was meant takes the place of the typed one.
            let word = close.words[*chosen].0.clone();
            let words = before.text.split_whitespace();
            let words: Vec<&str> =
                words.map(|typed| if typed == close.typed { &word } else { typed }).collect();
            self.set_text(&words.join(" "), window, cx);
        } else if !self.finding.offer.is_empty() && !self.feed.is_empty() {
            let offer = std::mem::take(&mut self.finding.offer);
            offer.senses.into_iter().for_each(|sense| self.adopt(sense));
            self.set_text(&offer.rest, window, cx);
        } else {
            return false;
        }
        self.finding.before = Some(Box::new(before));
        true
    }

    /// Makes a filter count. Types have their place above the list of the hybrid view.
    /// Everything else stands in front of the text, and what it overrules is let go.
    fn adopt(&mut self, sense: Sense) {
        self.finding.filters.retain(|filter| !sense.replaces(filter));
        if overrules(&sense, self.spot) {
            self.spot = Spot::Latest;
        }
        if let Sense::Kinds(kinds) = sense {
            let has_tab = self.view == PanelView::Hybrid && active_type(kinds) > 0;
            self.kinds = if has_tab { kinds } else { KindSet::EMPTY };
            if has_tab {
                return;
            }
        }
        self.finding.filters.push(sense);
    }

    /// Shift+Tab: the filters become words again, or the next close word is shown. Returns
    /// whether there was something to do.
    pub(super) fn give_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(before) = self.finding.before.take() {
            self.restore_search(*before, window, cx);
            return true;
        }
        if let Answer::Close(close, chosen) = &self.finding.answer
            && close.words.len() > 1
        {
            self.show_close((chosen + 1) % close.words.len(), cx);
            return true;
        }
        if !self.finding.is_filtered() {
            return false;
        }
        let filters = std::mem::take(&mut self.finding.filters);
        let word = |filter: &Sense| match (filter, self.sense_name(filter, cx)) {
            (Sense::App(_) | Sense::Folder(_), name) => name.to_lowercase(),
            (_, name) => inner(&name),
        };
        let mut words: Vec<String> = filters.iter().map(word).collect();
        words.push(self.search.read(cx).value().to_string());
        self.set_text(words.join(" ").trim(), window, cx);
        true
    }

    /// Escape: back from what was copied around a clip, or from the filters to the words.
    pub(super) fn step_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let before = match self.finding.around.take() {
            Some(around) => around.before,
            None => match self.finding.before.take() {
                Some(before) => before,
                None => return false,
            },
        };
        self.restore_search(*before, window, cx);
        true
    }

    /// Backspace at the start of the field. Returns whether there was a filter.
    pub(super) fn remove_last_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let search = self.search.read(cx);
        let at_start = search.selected_range().is_empty() && search.cursor() == 0;
        let is_removed = at_start && self.finding.filters.pop().is_some();
        if is_removed {
            self.filters_changed(window, cx);
        }
        is_removed
    }

    fn filters_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finding.before = None;
        self.update_placeholder(window, cx);
        self.search_again(cx);
        self.focus_search(window, cx);
    }

    /// The words in the empty search field.
    pub(super) fn update_placeholder(&self, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = match self.view {
            _ if self.finding.is_filtered() => t!("Search in this"),
            PanelView::Hybrid => t!("Search clips"),
            PanelView::Compact => t!("Search, or press a number"),
        };
        self.search.update(cx, |search, cx| search.set_placeholder(placeholder, window, cx));
    }

    fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Digits are part of a search now. They must not paste.
        self.type_digits(cx);
        self.search.update(cx, |search, cx| search.set_value(text.to_owned(), window, cx));
        self.update_placeholder(window, cx);
        self.search_again(cx);
        self.focus_search(window, cx);
    }

    fn remember_search(&mut self, cx: &App) -> Before {
        Before {
            text: self.search.read(cx).value().to_string(),
            spot: self.spot,
            kinds: self.kinds,
            filters: self.finding.filters.clone(),
            clip: self.feed.current().map(|item| item.row.id),
            before: None,
        }
    }

    fn restore_search(&mut self, before: Before, window: &mut Window, cx: &mut Context<Self>) {
        (self.spot, self.kinds, self.finding.filters) = (before.spot, before.kinds, before.filters);
        self.set_text(&before.text, window, cx);
        self.finding.before = before.before;
        let clip = before.clip.and_then(|clip| self.feed.position(clip));
        if let Some(index) = clip.filter(|index| *index > 0) {
            self.feed.select(index);
            self.feed.show_in_the_middle(CLIPS_ABOVE);
            self.fit_menu(cx);
            self.cursor_moved(cx);
        }
    }

    // What was copied around a clip

    /// Alt+Enter: leaves the search and shows the whole history at the chosen clip.
    pub(super) fn show_around(&mut self, clip: ClipId, window: &mut Window, cx: &mut Context<Self>) {
        let mut before = match self.finding.around.take() {
            Some(around) => around.before,
            None => Box::new(self.remember_search(cx)),
        };
        before.before = before.before.or(self.finding.before.take());
        self.finding.clear();
        (self.spot, self.kinds) = (Spot::Latest, KindSet::EMPTY);
        self.search.update(cx, |search, cx| search.set_value("", window, cx));
        self.update_placeholder(window, cx);
        self.feed.show_at(clip, &self.model, cx);
        self.menu.pending = None;
        self.restart_menu(cx);
        self.feed.show_in_the_middle(CLIPS_ABOVE);
        self.menu_to_middle(cx);
        self.finding.around = Some(Around { clip, since: now(), before });
        self.fit_menu(cx);
        self.cursor_moved(cx);
        self.focus_search(window, cx);
    }

    /// The stitched amber line around the clip in the middle.
    pub(super) fn mark_of(&self, clip: ClipId, radius: f32, cx: &App) -> Option<Div> {
        let left = self.finding.mark(clip, now(), cx.reduce_motion());
        let color = cx.theme().pin.opacity(left);
        let seam = || div().absolute().rounded(px(radius)).border_color(color);
        (left > 0.).then(|| seam().inset_0().border_2())
    }

    // Drawing

    /// The height of what stands between the search field and the clips.
    pub(super) fn answers_height(&self) -> f32 {
        let answer = if self.has_answer() { BANNER + GAP } else { 0. };
        if self.finding.filters.len() > 1 { answer + CHIPS } else { answer }
    }

    /// One filter stands in front of the text.
    pub(super) fn only_chip(
        &self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        (self.finding.filters.len() == 1).then(|| self.chips(theme, window, cx).max_w(px(150.)))
    }

    /// Several filters have a line of their own, so that there is room to type.
    pub(super) fn filter_chips(
        &self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        (self.finding.filters.len() > 1)
            .then(|| self.chips(theme, window, cx).flex_none().h(px(CHIPS)).pb(px(GAP)))
    }

    fn chips(&self, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let filters = self.finding.filters.clone();
        let chips = filters.into_iter().enumerate().map(|(index, filter)| {
            let name = self.sense_name(&filter, cx);
            let icon = self.sense_icon(&filter, 14., theme, window, cx);
            let wash = theme.accent_wash;
            let chip = row()
                .id(("filter", index))
                .role(gpui::Role::Button)
                .aria_label(t!("Stop showing only: {filter}", filter = name))
                .min_w(px(46.))
                .h(px(28.))
                .child(
                    row()
                        .min_w_0()
                        .h(px(24.))
                        .pl(px(7.))
                        .pr(px(5.))
                        .gap(px(5.))
                        .rounded_full()
                        .bg(wash)
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .child(div().flex_none().text_color(theme.accent_ink).child(icon))
                        .child(div().min_w_0().truncate().child(name))
                        .child(Icon::DismissSmall.size(px(13.)).text_color(theme.ink2)),
                )
                .cursor_pointer()
                .hover(|chip| chip.opacity(0.8))
                .active(|chip| chip.opacity(0.65))
                .tooltip(Tooltip::build(t!("Remove"), "backspace"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    if index < this.finding.filters.len() {
                        this.finding.filters.remove(index);
                        this.filters_changed(window, cx);
                    }
                }));
            appear(chip, ("filter-in", index), -6., cx)
        });
        row().min_w_0().gap(px(5.)).children(chips.collect::<Vec<_>>())
    }

    /// The offer behind the text, dashed like every suggestion, with the key that takes it.
    pub(super) fn offer_pill(
        &self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let senses = &self.finding.offer.senses;
        // The line above the list offers it otherwise, and an empty list is no offer.
        if senses.is_empty() || self.has_answer() || self.feed.is_empty() {
            return None;
        }
        let names: Vec<_> = senses.iter().map(|sense| self.sense_name(sense, cx).to_string()).collect();
        let name = names.join(" · ");
        let icon = match &senses[..] {
            [only] => self.sense_icon(only, 14., theme, window, cx),
            _ => Icon::SparkleSmall.size(px(13.)).into_any_element(),
        };
        let hover = theme.field;
        let pill = row()
            .id("offer")
            .role(gpui::Role::Button)
            .aria_label(t!("Show only: {filter}", filter = name))
            .min_w(px(SMALLEST_OFFER))
            .max_w(px(OFFER))
            .h(px(28.))
            .mr(px(4.))
            .tooltip(Tooltip::build(t!("Show only: {filter}", filter = name), "tab"))
            .cursor_pointer()
            .child(
                row()
                    .min_w_0()
                    .h(px(24.))
                    .pl(px(7.))
                    .pr(px(4.))
                    .gap(px(5.))
                    .rounded_full()
                    .border_1()
                    .border_dashed()
                    .border_color(theme.ink3.opacity(0.5))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(theme.ink2)
                    .hover(move |pill| pill.bg(hover))
                    .child(div().flex_none().child(icon))
                    .child(div().min_w_0().truncate().child(name))
                    .children(key_caps("tab").into_iter().map(|key| {
                        key_cap(key, cx).flex_none().rounded_full().h(px(16.)).line_height(px(16.))
                    })),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.take_offer(window, cx);
            }));
        Some(appear(pill, "offer-in", 6., cx))
    }

    /// The room the typed text needs next to an offer.
    pub(super) fn text_room(&self, text_size: f32, window: &Window, cx: &App) -> f32 {
        let text = self.search.read(cx).value();
        let run = window.text_style().to_run(text.len());
        let line = window.text_system().shape_line(text, px(text_size), &[run], None);
        (f32::from(line.width) + 6.).clamp(60., TEXT)
    }

    /// Whether a line above the list says why these clips are there.
    pub(super) fn has_answer(&self) -> bool {
        self.finding.around.is_some() || !matches!(self.finding.answer, Answer::Plain)
    }

    /// That line: what was understood, the close words, or the way back.
    pub(super) fn answer(&self, theme: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let typed = quoted(self.search.read(cx).value().trim());
        let line = |icon: Icon, color| {
            row()
                .flex_none()
                .h(px(BANNER))
                .pl(px(11.))
                .pr(px(7.))
                .gap(px(10.))
                .rounded(px(11.))
                .bg(theme.field)
                .text_size(px(12.))
                .line_height(px(16.))
                .child(icon.size(px(17.)).text_color(color))
        };
        let two = |first: String, second: String| {
            column()
                .flex_1()
                .min_w_0()
                .child(div().truncate().text_color(theme.ink2).child(first))
                .child(div().truncate().font_weight(FontWeight::MEDIUM).child(second))
        };
        let line = if self.finding.around.is_some() {
            let words = div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM);
            line(Icon::Clock, theme.pin)
                .child(words.child(t!("Copied around this clip")))
                .child(self.back_button(theme, cx))
        } else {
            match &self.finding.answer {
                Answer::Plain => return None,
                Answer::Understood => {
                    let words = self.phrase(&self.finding.offer, self.feed.total() == 1, cx);
                    let sentence = match self.feed.total() {
                        1 => t!("This is the only {clip}.", clip = words),
                        _ => t!("These are {clips}.", clips = words),
                    };
                    line(Icon::Sparkle, theme.pin)
                        .child(two(t!("Nothing contains {typed}.", typed), sentence))
                        .child(
                            line_button(
                                "filter",
                                t!("Filter"),
                                t!("Use these words as a filter"),
                                "tab",
                                theme,
                                cx,
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.take_offer(window, cx);
                            })),
                        )
                }
                Answer::Close(close, chosen) => {
                    let words = close.words.iter().enumerate();
                    let words = words.map(|(index, (word, _))| {
                        self.close_word(index, word.clone().into(), index == *chosen, theme, cx)
                    });
                    let words: Vec<_> = words.collect();
                    line(Icon::Sparkle, theme.pin)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(theme.ink2)
                                .child(t!("Close to {typed}", typed = quoted(&close.typed))),
                        )
                        .child(row().flex_none().gap(px(3.)).children(words))
                }
                Answer::Similar(_) => {
                    let guess = match self.feed.total() {
                        1 => t!("This could be about it."),
                        _ => t!("These could be about it."),
                    };
                    line(Icon::Sparkle, theme.pin)
                        .child(two(t!("Nothing contains {typed}.", typed), guess.into()))
                }
            }
        };
        Some(appear_below(line.id("answer"), cx))
    }

    fn close_word(
        &self,
        index: usize,
        word: SharedString,
        is_chosen: bool,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hover = theme.line;
        row()
            .id(("close", index))
            .role(gpui::Role::Button)
            .aria_label(t!("Search for {word}", word))
            .aria_selected(is_chosen)
            .h(px(28.))
            .max_w(px(140.))
            .px(px(10.))
            .rounded(px(8.))
            .cursor_pointer()
            .map(|button| match is_chosen {
                true => button.bg(theme.chip).shadow_sm().font_weight(FontWeight::MEDIUM),
                false => button.text_color(theme.ink2).hover(move |style| style.bg(hover)),
            })
            .gap(px(7.))
            .when(!is_chosen, |button| button.tooltip(Tooltip::build(t!("Show these"), "shift-tab")))
            .child(div().min_w_0().truncate().child(word))
            .children(
                key_caps("tab").into_iter().filter(|_| is_chosen).map(|key| key_cap(key, cx).flex_none()),
            )
            .on_click(cx.listener(move |this, _, window, cx| match is_chosen {
                true => {
                    this.take_offer(window, cx);
                }
                false => this.show_close(index, cx),
            }))
            .into_any_element()
    }

    fn back_button(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        line_button("back", t!("Back"), t!("Back to the search"), "escape", theme, cx)
            .on_click(cx.listener(|this, _, window, cx| {
                this.step_back(window, cx);
            }))
            .into_any_element()
    }

    /// For an empty list: what else was looked for.
    pub(super) fn missed(&self, cx: &App) -> Option<String> {
        let offer = &self.finding.offer;
        (!offer.is_empty()).then(|| t!("There are no {clips} either.", clips = self.phrase(offer, false, cx)))
    }

    // Words

    fn sense_name(&self, sense: &Sense, cx: &App) -> SharedString {
        let model = self.model.read(cx);
        match sense {
            Sense::Kinds(kinds) => {
                let names: Vec<_> = kinds.iter().map(kind_plural).collect();
                joined(&names).into()
            }
            Sense::Time(span) => span.name.clone().into(),
            Sense::App(app) => Spot::App(*app).name(model),
            Sense::Folder(group) => Spot::Folder(*group).name(model),
            Sense::Pinned => t!("Pinned").into(),
        }
    }

    fn sense_icon(
        &self,
        sense: &Sense,
        size: f32,
        theme: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let spot = match sense {
            Sense::Kinds(kinds) => {
                let kind = kinds.iter().next().unwrap_or(Kind::Text);
                return kind_icon(kind).size(px(size)).into_any_element();
            }
            Sense::Time(_) => return Icon::Clock.size(px(size)).into_any_element(),
            Sense::App(app) => Spot::App(*app),
            Sense::Folder(group) => Spot::Folder(*group),
            Sense::Pinned => Spot::Pinned,
        };
        let icon = self.place_icon(spot, size + 1., None, theme, window, cx);
        icon.unwrap_or_else(|| div().into_any_element())
    }

    fn phrase(&self, meaning: &Meaning, is_one: bool, cx: &App) -> Phrase {
        Phrase::new(meaning, is_one, &self.base_query(), |sense| self.sense_name(sense, cx).to_string())
    }
}

/// A quiet button at the end of the line above the list, with its key.
fn line_button(
    id: &'static str,
    label: &'static str,
    means: &'static str,
    key: &str,
    theme: &Theme,
    cx: &App,
) -> Stateful<Div> {
    let (hover, pressed) = (theme.line, theme.line.opacity(0.6));
    row()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(means)
        .flex_none()
        .h(px(28.))
        .pl(px(10.))
        .pr(px(6.))
        .gap(px(7.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(move |style| style.bg(pressed))
        .child(label)
        .children(key_caps(key).into_iter().map(|key| key_cap(key, cx)))
}

/// Clips above the one in the middle.
const CLIPS_ABOVE: usize = 3;

/// Slides a little from the side and gets visible, once.
fn appear(element: impl IntoElement + 'static, id: impl Into<ElementId>, from: f32, cx: &App) -> AnyElement {
    let element = row().relative().min_w_0().child(element);
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    let animation = gpui::Animation::new(Duration::from_millis(180)).with_easing(ease_out_quint());
    element
        .with_animation(id, animation, move |element, done| {
            element.left(px(from * (1. - done))).opacity(done)
        })
        .into_any_element()
}

/// The same, from above.
fn appear_below(element: impl IntoElement + 'static, cx: &App) -> AnyElement {
    let element = div().relative().child(element);
    if cx.reduce_motion() {
        return element.into_any_element();
    }
    let animation = gpui::Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint());
    element
        .with_animation("answer-in", animation, |element, done| {
            element.top(px(-8. * (1. - done))).opacity(done)
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use copyard_core::{AppId, GroupId, meaning::Span};

    use super::*;

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn a_word_that_is_in_no_clip_finds_what_it_means(cx: &mut gpui::TestAppContext) {
        use copyard_core::settings::Settings;

        let texts = ["linen from the shop", "the last bill", "something else"];
        let fill = |store: &mut copyard_core::Store| crate::testing::copy_all(&texts, store);
        let model = crate::testing::model(Settings::default(), fill, cx);
        model.update(cx, |model, cx| model.set_words(Some(crate::snapshot::demo::words()), cx));
        let (panel, cx) = cx.add_window_view(|window, cx| {
            let mut panel = Panel::new(model, window, cx);
            panel.open(super::super::Opening::default(), window, cx);
            panel
        });
        let mut search = |text: &str| {
            panel.update_in(cx, |panel, window, cx| panel.demo_search(text, window, cx));
            // The clip thread is a real one.
            for _ in 0..500 {
                cx.run_until_parked();
                cx.executor().advance_clock(PAUSE);
                if panel.read_with(cx, |panel, _| panel.finding.looking.is_none()) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panel.read_with(cx, |panel, _| {
                let answer = match panel.finding.answer {
                    Answer::Plain => "plain",
                    Answer::Understood => "understood",
                    Answer::Close(..) => "close",
                    Answer::Similar(_) => "similar",
                };
                (answer, panel.feed.total(), panel.feed.is_by_day())
            })
        };
        assert_eq!(search("bill"), ("plain", 1, true));
        // The best clip comes first, so the days are no headings.
        assert_eq!(search("fabric"), ("similar", 1, false));
        assert_eq!(search("zebra"), ("plain", 0, true));
        // This word is known, and still a close one is better than nothing.
        assert_eq!(search("payment").0, "similar");
        assert_eq!(search("lnen"), ("close", 1, true));
    }

    #[test]
    fn one_filter_is_not_shown_in_two_places() {
        let time = Sense::Time(Span { since: None, until: None, name: "Yesterday".into() });
        let folder = Sense::Folder(GroupId(1));
        assert!(overrules(&time, Spot::Today) && !overrules(&time, Spot::Pinned));
        assert!(overrules(&folder, Spot::Folder(GroupId(2))) && overrules(&Sense::Pinned, Spot::Unfiled));
        assert!(overrules(&Sense::App(AppId(1)), Spot::App(AppId(2))));
        assert!(!overrules(&folder, Spot::Latest) && !overrules(&Sense::Kinds(KindSet::EMPTY), Spot::Today));

        let mut finding = Finding { filters: vec![time, folder.clone()], ..Finding::default() };
        finding.drop_for_spot(Spot::Yesterday);
        assert_eq!(finding.filters, [folder]);
        finding.drop_for_spot(Spot::Pinned);
        assert!(!finding.is_filtered());
    }

    #[test]
    fn the_mark_stays_for_a_moment_and_fades() {
        let (clip, since) = (ClipId(3), Instant::now());
        let before = Box::new(Before {
            text: String::new(),
            spot: Spot::Latest,
            kinds: KindSet::EMPTY,
            filters: Vec::new(),
            clip: None,
            before: None,
        });
        let finding = Finding { around: Some(Around { clip, since, before }), ..Finding::default() };
        let left = |seconds| finding.mark(clip, since + Duration::from_secs_f32(seconds), false);
        assert_eq!((left(0.), left(0.8)), (1., 1.));
        assert!((0.4..0.6).contains(&left(1.35)));
        assert_eq!(left(2.), 0.);
        assert_eq!(finding.mark(clip, since + Duration::from_secs(9), true), 1.);
        assert_eq!(finding.mark(ClipId(4), since, true), 0.);
        assert!(finding.moves(since) && !finding.moves(since + Duration::from_secs(2)));
    }
}
