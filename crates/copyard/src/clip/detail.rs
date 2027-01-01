//! One clip in full: its content, what can be done with it and everything known about it.

use std::sync::Arc;

use copyard_core::{ClipDetail, ClipId, ClipRow, Format, Kind, classify, lang, pieces::Piece, t, time};
use gpui::{
    AnyElement, App, AppContext, AsyncApp, ClickEvent, Context, Div, Entity, EventEmitter, FontWeight,
    HighlightStyle, Hsla, InteractiveElement, IntoElement, Modifiers, ParentElement, Pixels, Point, Render,
    RenderImage, Role, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    WeakEntity, Window, div, img, prelude::FluentBuilder, px,
};
use gpui_base::{Scrollbar, SelectableText, input::TextareaState};

use super::{
    actions::{self, Act},
    fate::{self, Fate},
    highlight::{self, Token},
    item, kind_icon,
    parts::{app_icon, folder_dot},
    pieces, when,
    words::{count, dimensions, file_name, folder, thousands, without_scheme},
};
use crate::{
    model::{Model, pictures},
    request::Form,
    theme::{ActiveTheme, Theme},
    ui::{Button, Icon, IconButton, MONO, Tooltip, column, is_second, row},
};

/// Longer text is cut for display. Pasting always uses all of it.
const MAX_SHOWN: usize = 20_000;

/// The same for the names of files.
const MAX_FILES: usize = 50;

/// Pictures are made this small before they go to the graphics card.
const MAX_SIDE: u32 = 1_000;

#[derive(Clone, Debug)]
pub enum DetailEvent {
    Close,
    /// Copy this text instead of the clip.
    CopyText(SharedString),
    /// Do this with the clip. A menu it needs opens at this place.
    Act(Act, Point<Pixels>),
    /// Open the list of actions at this place.
    More(Point<Pixels>),
    /// The editor gave way to something else, and what was written is not saved.
    Unsaved,
    /// What was written was not wanted.
    Discarded,
}

/// What was written in the editor and not saved.
struct Draft {
    clip: ClipId,
    text: SharedString,
    /// The user did not want it. It only comes back when they ask for it.
    discarded: bool,
}

/// Where the details are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// A pane as high as the list next to it.
    #[default]
    Pane,
    /// Beside the compact menu, only as high as it has to be.
    Flyout,
}

impl Look {
    /// Room for the content, between the margins at the sides.
    fn width(self) -> f32 {
        match self {
            Look::Pane => 310.,
            Look::Flyout => 290.,
        }
    }

    fn margin(self) -> Pixels {
        px(if self == Look::Pane { 12. } else { 10. })
    }

    fn radius(self) -> Pixels {
        px(if self == Look::Pane { 12. } else { 10. })
    }

    fn max_picture(self) -> f32 {
        if self == Look::Pane { 280. } else { 230. }
    }
}

pub struct Detail {
    model: Entity<Model>,
    clip: Option<Shown>,
    editor: Option<Entity<TextareaState>>,
    draft: Option<Draft>,
    /// The user asked to see a hidden clip.
    revealed: bool,
    /// The piece under the pointer, which is marked in the text.
    pointed: Option<usize>,
    /// The pieces show the digits that paste them.
    numbers: bool,
    look: Look,
    scroll: ScrollHandle,
}

struct Shown {
    clip: ClipDetail,
    text: SharedString,
    cut: bool,
    code: Vec<(std::ops::Range<usize>, Token)>,
    image: Option<Arc<RenderImage>>,
    files: Vec<CopiedFile>,
    pieces: Vec<Piece>,
}

struct CopiedFile {
    name: SharedString,
    folder: SharedString,
    /// `None` until somebody looked.
    fate: Option<Fate>,
}

impl EventEmitter<DetailEvent> for Detail {}

impl Detail {
    pub fn new(model: Entity<Model>) -> Detail {
        Detail {
            model,
            clip: None,
            editor: None,
            draft: None,
            revealed: false,
            pointed: None,
            numbers: false,
            look: Look::default(),
            scroll: ScrollHandle::new(),
        }
    }

    pub fn set_look(&mut self, look: Look) {
        self.look = look;
    }

    pub fn clip(&self) -> Option<ClipId> {
        self.clip.as_ref().map(|shown| shown.clip.row.id)
    }

    /// Shows a clip, or reads the same one again after it changed.
    pub fn show(&mut self, id: Option<ClipId>, cx: &mut Context<Self>) {
        let same = id.is_some() && id == self.clip();
        if same && self.editor.is_some() {
            return;
        }
        if !same {
            self.set_aside(cx);
            self.revealed = false;
            self.pointed = None;
            self.scroll.set_offset(Point::default());
        }
        let mut clip = id.and_then(|id| self.model.read(cx).detail(id)).map(Shown::new);
        if let Some(old) = self.clip.take() {
            match &mut clip {
                // What was found out about it before.
                Some(clip) if same => (clip.image, clip.files) = (old.image, old.files),
                _ => self.drop_picture(old.image, cx),
            }
        }
        self.clip = clip;
        self.load_image(cx);
        self.look_for_files(cx);
        cx.notify();
    }

    /// Gives the memory of a picture on the graphics card back.
    fn drop_picture(&self, image: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        if let Some(image) = image {
            cx.drop_image(image, None);
        }
    }

    /// Finds out whether the copied files are still where they were.
    fn look_for_files(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.clip.as_ref().filter(|shown| !shown.files.is_empty()) else { return };
        let id = shown.clip.row.id;
        let paths = shown.clip.files[..shown.files.len()].to_vec();
        let fates = cx.background_spawn(async move { fate::look_for(&paths) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let fates = fates.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(shown) = this.clip.as_mut().filter(|shown| shown.clip.row.id == id) {
                    for (file, fate) in shown.files.iter_mut().zip(fates) {
                        file.fate = Some(fate);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn load_image(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = &self.clip else { return };
        if shown.clip.row.kind != Kind::Image || shown.image.is_some() {
            return;
        }
        let id = shown.clip.row.id;
        let payloads = self.model.read(cx).payloads(id).unwrap_or_default();
        let Some(png) = payloads.into_iter().find(|payload| payload.format == Format::Png) else { return };
        let decoded = cx.background_spawn(async move { pictures::decode(&png.data, Some(MAX_SIDE)) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let image = decoded.await.ready();
            let _ = this.update(cx, |this, cx| {
                if let Some(shown) = this.clip.as_mut().filter(|shown| shown.clip.row.id == id) {
                    shown.image = image;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Whether a picture is still being read, or files are still being looked for.
    #[cfg(feature = "snapshots")]
    pub fn is_loading(&self) -> bool {
        self.clip.as_ref().is_some_and(|shown| {
            shown.clip.row.kind == Kind::Image && shown.image.is_none()
                || shown.files.iter().any(|file| file.fate.is_none())
        })
    }

    /// Forgets the clip and its picture.
    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.set_aside(cx);
        let image = self.clip.take().and_then(|shown| shown.image);
        self.drop_picture(image, cx);
        self.pointed = None;
        self.numbers = false;
        cx.notify();
    }

    /// Shows the digits of the pieces while Alt is held. With Ctrl it is AltGr, which types.
    pub fn modifiers_changed(&mut self, modifiers: Modifiers, cx: &mut Context<Self>) {
        let numbers = modifiers == Modifiers::alt();
        if self.numbers != numbers {
            self.numbers = numbers;
            cx.notify();
        }
    }

    /// Whether there are pieces with a digit on them.
    pub fn numbers_pieces(&self) -> bool {
        self.numbers && self.clip.as_ref().is_some_and(|shown| !shown.pieces.is_empty())
    }

    // Editing

    pub fn is_editing(&self) -> bool {
        self.editor.is_some()
    }

    /// What the editor holds, for tests.
    #[cfg(all(test, feature = "snapshots"))]
    pub fn editor_text(&self, cx: &App) -> Option<String> {
        self.editor.as_ref().map(|editor| editor.read(cx).value().to_string())
    }

    /// The text on screen, for tests.
    #[cfg(all(test, feature = "snapshots"))]
    pub fn shown_text(&self) -> Option<String> {
        self.clip.as_ref().map(|shown| shown.text.to_string())
    }

    /// Whether this clip has text that can be changed.
    pub fn can_edit(&self) -> bool {
        self.clip.as_ref().is_some_and(|shown| !matches!(shown.clip.row.kind, Kind::Image | Kind::Files))
    }

    pub fn edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_edit() || self.is_editing() {
            return;
        }
        let Some(shown) = &self.clip else { return };
        let id = shown.clip.row.id;
        let draft = self.draft.take_if(|draft| draft.clip == id).filter(|draft| !draft.discarded);
        let text = draft.map_or_else(|| shown.clip.text.clone().into(), |draft| draft.text);
        let editor = cx.new(|cx| TextareaState::new(window, cx).default_value(text));
        editor.update(cx, |editor, cx| editor.focus(window, cx));
        self.editor = Some(editor);
        cx.notify();
    }

    /// Closes the editor because something else has to be shown. Editing the clip again goes on
    /// with what was written.
    fn set_aside(&mut self, cx: &mut Context<Self>) {
        self.leave_editor(false, cx);
    }

    fn leave_editor(&mut self, discarded: bool, cx: &mut Context<Self>) {
        let (Some(editor), Some(shown)) = (self.editor.take(), &self.clip) else { return };
        let (clip, text) = (shown.clip.row.id, editor.read(cx).value());
        if *text != *shown.clip.text {
            self.draft = Some(Draft { clip, text, discarded });
            cx.emit(if discarded { DetailEvent::Discarded } else { DetailEvent::Unsaved });
        }
        cx.notify();
    }

    /// The clip with a change that is not saved, if it is still there.
    pub fn unsaved(&self, cx: &App) -> Option<ClipId> {
        let draft = self.draft.as_ref().filter(|draft| !draft.discarded)?;
        self.model.read(cx).detail(draft.clip).map(|clip| clip.row.id)
    }

    /// Brings back what was written last, even if it was not wanted. Returns the clip.
    pub fn restore_draft(&mut self) -> Option<ClipId> {
        let draft = self.draft.as_mut()?;
        draft.discarded = false;
        Some(draft.clip)
    }

    /// Keeps the edited text. Returns whether there was an editor.
    pub fn save(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.editor.take() else { return false };
        let Some(id) = self.clip() else { return false };
        let text = editor.read(cx).value().to_string();
        if !text.trim().is_empty() {
            self.model.update(cx, |model, cx| model.set_text(id, text, cx));
        }
        cx.notify();
        true
    }

    /// Closes the editor without saving. Returns whether there was one.
    pub fn cancel_edit(&mut self, cx: &mut Context<Self>) -> bool {
        let was_editing = self.is_editing();
        self.leave_editor(true, cx);
        was_editing
    }

    // Drawing

    fn header(&self, shown: &Shown, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let clip = &shown.clip.row;
        let app = clip.app.and_then(|app| self.model.read(cx).app(app)).map(|app| app.name.to_string());
        let title = clip.title.as_deref().map_or_else(|| kind_name(clip), str::to_owned);
        let ago = when::ago(clip.used_at, time::now());
        let source = app.into_iter().chain([ago]).collect::<Vec<_>>().join(" · ");
        row()
            .flex_none()
            .h(px(54.))
            .pl(px(15.))
            .pr(px(11.))
            .gap(px(11.))
            .child(app_icon(clip.app, kind_icon(clip.kind), 26., false, &self.model, window, cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(17.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .line_height(px(15.))
                            .text_color(theme.ink3)
                            .child(SharedString::from(source)),
                    ),
            )
            .child(
                IconButton::new("close", Icon::Dismiss, t!("Hide the details"))
                    .keys("space")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DetailEvent::Close))),
            )
    }

    /// The content in its frame. It gives way when the pane is low.
    fn content(&self, shown: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let clip = &shown.clip.row;
        let hidden = clip.sensitive && !self.revealed;
        if clip.kind == Kind::Image && !hidden {
            return self.picture(shown, cx).into_any_element();
        }
        let theme = *cx.theme();
        let pointed = self.pointed.and_then(|index| shown.pieces.get(index));
        let marked = pointed.map(|piece| piece.range.clone()).filter(|range| range.end <= shown.text.len());
        let mark = marked.clone().map(|range| {
            (range, HighlightStyle { background_color: Some(theme.mark), ..Default::default() })
        });
        let content = match clip.kind {
            _ if hidden => self.hidden(&shown.clip, cx).into_any_element(),
            Kind::Files => list_of_files(shown, &theme).into_any_element(),
            Kind::Color => self.color(shown, cx),
            Kind::Code => {
                let colors = shown.code.iter().map(|(range, token)| {
                    let color = Some(token.color(&theme));
                    (range.clone(), HighlightStyle { color, ..Default::default() })
                });
                let text = SelectableText::new("code", shown.text.clone());
                div()
                    .font_family(MONO)
                    .text_size(px(11.5))
                    .line_height(px(19.))
                    .child(
                        text.highlights(gpui::combine_highlights(colors, mark))
                            .when_some(marked, SelectableText::reveal_range),
                    )
                    .into_any_element()
            }
            _ => div()
                .text_size(px(13.))
                .line_height(px(20.))
                .child(
                    SelectableText::new("text", shown.text.clone())
                        .highlights(mark)
                        .when_some(marked, SelectableText::reveal_range),
                )
                .into_any_element(),
        };
        column()
            .relative()
            .flex_initial()
            .min_h(px(64.))
            .mx(self.look.margin())
            .rounded(self.look.radius())
            .overflow_hidden()
            .bg(theme.card)
            .when(self.look == Look::Flyout, |frame| frame.max_h(px(250.)))
            .child(
                column()
                    .id("content")
                    .flex_initial()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .p(px(12.))
                    .gap(px(10.))
                    .child(content)
                    .when(shown.cut, |content| {
                        content.child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme.ink3)
                                .child(t!("Only the beginning is shown. Pasting uses all of it.")),
                        )
                    }),
            )
            .child(Scrollbar::vertical(&self.scroll))
            .into_any_element()
    }

    /// When this password or key is erased, if it does not stay.
    fn due(&self, clip: &ClipDetail, cx: &App) -> Option<String> {
        if !clip.row.sensitive || clip.row.pinned || clip.row.group.is_some() {
            return None;
        }
        let due = self.model.read(cx).settings().history.secret_due(clip.aging_since)?;
        Some(when::left(due, time::now()))
    }

    fn hidden(&self, clip: &ClipDetail, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let sentence = match self.due(clip, cx) {
            Some(due) => {
                t!(
                    "This looks like a password or key. It is hidden, and erased {due} unless you pin it.",
                    due
                )
            }
            None => t!("This looks like a password or key, so it is hidden.").into(),
        };
        column()
            .items_center()
            .gap(px(10.))
            .py(px(20.))
            .child(Icon::Lock.size(px(24.)).text_color(theme.ink3))
            .child(
                div()
                    .text_center()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(theme.ink2)
                    .child(SharedString::from(sentence)),
            )
            .child(
                row()
                    .gap(px(8.))
                    .child(Button::new("reveal", t!("Show it")).icon(Icon::Eye).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.revealed = true;
                            cx.notify();
                        },
                    )))
                    .when(actions::can_type(clip), |buttons| {
                        // Many password fields refuse a paste.
                        let type_out = cx.listener(|_, event: &ClickEvent, _, cx| {
                            if !is_second(event) {
                                cx.emit(DetailEvent::Act(Act::Type, event.position()));
                            }
                        });
                        buttons.child(
                            Button::new("type", t!("Type it out")).icon(Icon::Keyboard).on_click(type_out),
                        )
                    }),
            )
    }

    fn picture(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let (width, height) = picture_frame(shown.clip.row.image, self.look);
        // The small version is there at once. It gives way when the large one is read.
        let small = || self.model.update(cx, |model, cx| model.preview(shown.clip.row.id, cx)).ready();
        let image = shown.image.clone().or_else(small);
        row()
            .flex_initial()
            .min_h(px(64.))
            .justify_center()
            .mx(self.look.margin())
            .h(px(height))
            .rounded(self.look.radius())
            .overflow_hidden()
            .bg(theme.field)
            .children(image.map(|image| {
                img(image)
                    .w(px(width))
                    .h_full()
                    .object_fit(gpui::ObjectFit::Contain)
                    .rounded(self.look.radius())
            }))
    }

    fn color(&self, shown: &Shown, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let Some(value) = classify::parse_color(&shown.text) else {
            return SelectableText::new("text", shown.text.clone()).into_any_element();
        };
        let notations = notations(value).into_iter().enumerate().map(|(index, text)| {
            let text = SharedString::from(text);
            row()
                .id(index)
                .role(gpui::Role::Button)
                .aria_label(t!("Copy {color}", color = text))
                .justify_between()
                .h(px(29.))
                .px(px(8.))
                .rounded(px(7.))
                .cursor_pointer()
                .hover(|style| style.bg(theme.field))
                .font_family(MONO)
                .text_size(px(12.))
                .on_click(cx.listener({
                    let text = text.clone();
                    move |_, _, _, cx| cx.emit(DetailEvent::CopyText(text.clone()))
                }))
                .child(text)
                .child(Icon::Copy.size(px(15.)).text_color(theme.ink3))
        });
        column()
            .gap(px(6.))
            .child(
                div()
                    .h(px(84.))
                    .w_full()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.line)
                    .bg(item::color(value)),
            )
            .child(column().children(notations))
            .into_any_element()
    }

    fn note(&self, shown: &Shown, theme: &Theme) -> Option<Div> {
        let note = shown.clip.note.clone()?;
        let note = row()
            .flex_none()
            .items_start()
            .gap(px(8.))
            .mx(self.look.margin())
            .mt(px(8.))
            .px(px(10.))
            .py(px(7.))
            .rounded(px(9.))
            .bg(theme.mark.opacity(0.3))
            .text_size(px(12.5))
            .line_height(px(18.))
            .child(Icon::Note.size(px(16.)).mt(px(1.)))
            .child(div().flex_1().min_w_0().line_clamp(3).text_ellipsis().child(SharedString::from(note)));
        Some(note)
    }

    /// The buttons below the content: paste, and what people do most.
    fn buttons(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let clip = &shown.clip.row;
        let pane = self.look == Look::Pane;
        let directly = self.model.read(cx).settings().panel.paste_directly;
        let act = |act: Act| {
            cx.listener(move |_, event: &ClickEvent, _, cx| {
                if !is_second(event) {
                    cx.emit(DetailEvent::Act(act, event.position()));
                }
            })
        };
        let paste = match directly {
            true => Button::new("paste", t!("Paste")).icon(Icon::Paste),
            false => Button::new("paste", t!("Copy")).icon(Icon::Copy),
        };
        let plain = match (shown.clip.text.is_empty(), clip.kind) {
            (true, _) => IconButton::new("open", Icon::Open, t!("Open", in "a button"))
                .keys("secondary-o")
                .on_click(act(Act::Open)),
            (false, kind) => {
                let (label, about) = match kind {
                    Kind::Image => (t!("Paste the text in it"), ""),
                    Kind::Files => (t!("Paste the paths"), ""),
                    _ => (t!("Paste as plain text"), t!("Without colors, fonts and links.")),
                };
                IconButton::new("plain", Icon::Plain, label)
                    .about(about)
                    .keys("shift-enter")
                    .on_click(act(Act::Paste(Form::Plain)))
            }
        };
        let change = match self.can_edit() {
            true => {
                IconButton::new("edit", Icon::Edit, t!("Edit")).keys("secondary-e").on_click(act(Act::Edit))
            }
            false => IconButton::new("rename", Icon::Rename, t!("Give it a name"))
                .about(t!("The clip itself stays as it is."))
                .keys("f2")
                .on_click(act(Act::Rename)),
        };
        let pin = match clip.pinned {
            true => IconButton::new("pin", Icon::PinFilled, t!("Unpin")).pinned(),
            false => {
                IconButton::new("pin", Icon::Pin, t!("Pin")).about(t!("Pinned clips are kept for good."))
            }
        };
        row()
            .flex_none()
            .justify_between()
            .px(self.look.margin())
            .pt(px(if pane { 11. } else { 10. }))
            .pb(px(if pane { 11. } else { 8. }))
            .child(
                paste
                    .primary()
                    .size(if pane { 140. } else { 130. }, if pane { 34. } else { 32. })
                    .hint(if pane { "enter" } else { "" })
                    .on_click(act(Act::Paste(Form::Original))),
            )
            .child(plain)
            .child(change)
            .child(pin.keys("secondary-p").on_click(act(Act::Pin(!clip.pinned))))
            .child(
                IconButton::new("move", Icon::FolderAdd, t!("Move to folder"))
                    .keys("secondary-g")
                    .on_click(act(Act::Move)),
            )
            .child(IconButton::new("more", Icon::More, t!("More actions")).keys("secondary-k").on_click(
                cx.listener(|_, event: &ClickEvent, _, cx| cx.emit(DetailEvent::More(event.position()))),
            ))
    }

    /// The parts that are useful on their own, each with a button that pastes only that.
    fn pieces(&self, shown: &Shown, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        if shown.pieces.is_empty() {
            return None;
        }
        let theme = *cx.theme();
        let room = self.look.width();
        let labels: Vec<SharedString> = shown.pieces.iter().map(pieces::label).collect();
        let layout = pieces::Layout::new(&labels, room, window);
        let last = layout.rows.len().saturating_sub(1);
        let rows = layout.rows.iter().enumerate().map(|(row, range)| {
            let buttons = range.clone().map(|index| {
                let piece = &shown.pieces[index];
                pieces::button(index, piece, labels[index].clone(), self.numbers, room, &theme)
                    .on_hover(
                        cx.listener(move |this, hovered: &bool, _, cx| this.point_at(index, *hovered, cx)),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        if !is_second(event) {
                            this.use_piece(index, event, cx);
                        }
                    }))
            });
            let more = (row == last && layout.left_out > 0).then(|| {
                pieces::more(layout.left_out, &theme).on_click(cx.listener(|_, event: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(DetailEvent::More(event.position()));
                }))
            });
            pieces::line().children(buttons).children(more)
        });
        let rows = pieces::frame().mx(self.look.margin()).children(rows.collect::<Vec<_>>());
        Some(self.section(t!("In this clip"), &theme).pb(px(12.)).child(rows))
    }

    fn point_at(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        // The pointer can be on the next button before it leaves the last one.
        if hovered || self.pointed == Some(index) {
            self.pointed = hovered.then_some(index);
            cx.notify();
        }
    }

    /// Pastes a piece, or only copies it while Ctrl is held.
    fn use_piece(&mut self, index: usize, event: &ClickEvent, cx: &mut Context<Self>) {
        let Some(piece) = self.clip.as_ref().and_then(|shown| shown.pieces.get(index)) else { return };
        cx.emit(match event.modifiers().secondary(cx) {
            true => DetailEvent::CopyText(piece.to_paste().to_owned().into()),
            false => DetailEvent::Act(Act::PastePiece(index), event.position()),
        });
    }

    /// A part below the buttons, with a line above it.
    fn section(&self, title: &'static str, theme: &Theme) -> Div {
        let pane = self.look == Look::Pane;
        column().flex_none().pt(px(if pane { 8. } else { 5. })).border_t_1().border_color(theme.line).child(
            row()
                .h(px(28.))
                .px(px(if pane { 16. } else { 14. }))
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink2)
                .child(title),
        )
    }

    fn facts(&self, shown: &Shown, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let pane = self.look == Look::Pane;
        let model = self.model.read(cx);
        let clip = &shown.clip;
        let mut facts = vec![Fact::new(t!("Type"), type_name(clip))];
        if let Some((site, page)) = clip.row.site.as_deref().zip(clip.source_url.as_deref()) {
            facts.push(Fact {
                page: Some(short_address(page).into()),
                ..Fact::new(t!("From", in "a label, before a site"), site.to_owned())
            });
        }
        if let Some(device) = &clip.row.device {
            facts.push(Fact::new(t!("Device"), device.to_string()));
        }
        if let Some(dimensions) = dimensions(&clip.row) {
            facts.push(Fact::new(t!("Dimensions"), dimensions));
        }
        if !matches!(clip.row.kind, Kind::Image | Kind::Files) {
            let words = clip.text.split_whitespace().count() as u32;
            facts.push(Fact::new(
                t!("Length"),
                format!("{}, {}", count(clip.row.chars, "character"), count(words, "word")),
            ));
        }
        facts.push(Fact::new(t!("Size"), time::bytes(clip.row.size)));
        if pane {
            facts.push(Fact::new(t!("Copied"), when::exact(clip.row.copied_at, time::now())));
        }
        if let Some(group) = clip.row.group.and_then(|group| model.group(group)) {
            let fact = Fact::new(t!("Folder"), group.name.to_string());
            facts.push(Fact { dot: Some(theme.group(group.color)), ..fact });
        }
        // While it is hidden, the words in its place say it.
        if let Some(due) = self.due(clip, cx).filter(|_| self.revealed) {
            facts.push(Fact::new(t!("Erased", in "a label, before a time to come"), due));
        }
        if clip.row.kind == Kind::Image && !clip.text.is_empty() && !clip.row.sensitive {
            let words = clip.text.split_whitespace().take(12).collect::<Vec<_>>().join(" ");
            facts.push(Fact::new(t!("Text found"), words));
        }
        if pane && clip.row.uses > 0 {
            let times = if clip.row.uses == 1 { t!("Once").into() } else { count(clip.row.uses, "time") };
            facts.push(Fact::new(t!("Pasted"), times));
        }
        column()
            .flex_none()
            .px(px(if pane { 16. } else { 14. }))
            .pt(px(8.))
            .pb(px(if pane { 12. } else { 8. }))
            .border_t_1()
            .border_color(theme.line)
            .when(pane, |facts| {
                facts.child(
                    row()
                        .h(px(28.))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink2)
                        .child(t!("Details")),
                )
            })
            .children(facts.into_iter().map(|fact| {
                let value = row().min_w_0();
                let name = div().min_w_0().truncate().child(fact.value.clone());
                let value = match fact.page {
                    Some(page) => value
                        .id("page")
                        .role(Role::Link)
                        .aria_label(t!("Open the page on {site}", site = fact.value))
                        .gap(px(3.))
                        .cursor_pointer()
                        .hover(move |style| style.text_color(theme.accent_ink))
                        .tooltip(Tooltip::build(page, ""))
                        .on_click(cx.listener(|_, event: &ClickEvent, _, cx| {
                            cx.emit(DetailEvent::Act(Act::OpenPage, event.position()));
                        }))
                        .child(name)
                        .child(Icon::ArrowUpRight.size(px(14.)))
                        .into_any_element(),
                    None => {
                        value.gap(px(6.)).children(fact.dot.map(folder_dot)).child(name).into_any_element()
                    }
                };
                row()
                    .justify_between()
                    .gap(px(16.))
                    .h(px(if pane { 27. } else { 25. }))
                    .text_size(px(12.5))
                    .child(div().flex_none().text_color(theme.ink3).child(fact.name))
                    .child(value)
            }))
    }

    fn editor(&self, editor: &Entity<TextareaState>, code: bool, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let frame = match self.look {
            Look::Pane => column().flex_1().min_h_0(),
            Look::Flyout => column().h(px(300.)).pt(px(10.)),
        };
        frame
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .mx(self.look.margin())
                    .p(px(11.))
                    .rounded(self.look.radius())
                    .bg(theme.card)
                    .border_1()
                    .border_color(theme.accent_ink.opacity(0.6))
                    .text_size(px(if code { 11.5 } else { 13. }))
                    .line_height(px(20.))
                    .when(code, |field| field.font_family(MONO))
                    .child(gpui_base::Textarea::new(editor)),
            )
            .child(
                row()
                    .flex_none()
                    .justify_end()
                    .gap(px(8.))
                    .p(self.look.margin())
                    .child(Button::new("cancel", t!("Cancel")).quiet().on_click(cx.listener(
                        |this, _, _, cx| {
                            this.cancel_edit(cx);
                        },
                    )))
                    .child(Button::new("save", t!("Save")).primary().on_click(cx.listener(
                        |this, _, _, cx| {
                            this.save(cx);
                        },
                    ))),
            )
    }
}

/// One line of the table at the bottom.
struct Fact {
    name: &'static str,
    value: SharedString,
    dot: Option<Hsla>,
    /// The address behind the value. A click opens it.
    page: Option<SharedString>,
}

impl Fact {
    fn new(name: &'static str, value: impl Into<SharedString>) -> Fact {
        Fact { name, value: value.into(), dot: None, page: None }
    }
}

/// An address that fits into one line.
fn short_address(address: &str) -> String {
    const ENOUGH: usize = 72;
    let address = without_scheme(address);
    match address.char_indices().nth(ENOUGH) {
        Some((end, _)) => format!("{}…", &address[..end]),
        None => address.to_owned(),
    }
}

/// What a clip is, as a title: "Link", "Rust code", "3 files".
fn kind_name(clip: &ClipRow) -> String {
    match clip.kind {
        Kind::Code => match clip.language.as_deref() {
            Some(language) => t!("{language} code", language),
            None => t!("Code").into(),
        },
        Kind::Email => t!("Email address").into(),
        Kind::Phone => t!("Phone number").into(),
        Kind::Files => count(clip.files, "file"),
        kind => lang::text(kind.label()).into(),
    }
}

fn type_name(clip: &ClipDetail) -> String {
    match clip.row.kind {
        Kind::Image => t!("Image, PNG").into(),
        _ if clip.row.rich => t!("{kind}, with formatting", kind = kind_name(&clip.row)),
        _ => kind_name(&clip.row),
    }
}

/// The width of a picture and the height of its frame. Small pictures are not blown up.
fn picture_frame(image: Option<(u32, u32)>, look: Look) -> (f32, f32) {
    let (width, height) = image.map_or((16., 10.), |(w, h)| (w.max(1) as f32, h.max(1) as f32));
    let room = look.width();
    if image.is_some() && width < room && height < look.max_picture() {
        return (width, (height + 28.).max(96.).min(look.max_picture()));
    }
    (room, (room * height / width).clamp(72., look.max_picture()))
}

impl Shown {
    fn new(clip: ClipDetail) -> Shown {
        let end = clip.text.char_indices().nth(MAX_SHOWN).map(|(index, _)| index);
        let text: SharedString = match end {
            Some(end) => clip.text[..end].to_owned().into(),
            None => clip.text.clone().into(),
        };
        let code = match clip.row.kind {
            Kind::Code => highlight::highlight(&text, clip.row.language.as_deref()),
            _ => Vec::new(),
        };
        let files = clip.files.iter().take(MAX_FILES).map(|path| CopiedFile {
            name: file_name(path).to_owned().into(),
            folder: folder(path).to_owned().into(),
            fate: None,
        });
        let pieces = pieces::of(&clip);
        Shown { files: files.collect(), text, cut: end.is_some(), code, image: None, pieces, clip }
    }
}

fn list_of_files(shown: &Shown, theme: &Theme) -> Div {
    let files = shown.files.iter().map(|file| {
        let below = div().text_size(px(11.5));
        row().gap(px(10.)).child(Icon::Document.size(px(20.)).text_color(theme.ink2)).child(
            column()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(17.))
                .child(div().truncate().child(file.name.clone()))
                .child(match file.fate {
                    None | Some(Fate::There) => {
                        below.truncate().text_color(theme.ink3).child(file.folder.clone())
                    }
                    Some(Fate::Gone) => below.text_color(theme.warning).child(t!("Moved or deleted")),
                    Some(Fate::OutOfReach) => below.text_color(theme.warning).child(t!("Cannot be reached")),
                }),
        )
    });
    let left = shown.clip.files.len() - shown.files.len();
    let more = t!("and {number} more", number = thousands(left as u32));
    column()
        .gap(px(9.))
        .children(files)
        .when(left > 0, |list| list.child(div().text_size(px(12.)).text_color(theme.ink2).child(more)))
}

/// The same colour in the ways people write it.
fn notations(color: classify::Rgba) -> Vec<String> {
    let classify::Rgba { r, g, b, a } = color;
    let (h, s, l) = hsl(r, g, b);
    if a == 255 {
        return vec![
            format!("#{r:02X}{g:02X}{b:02X}"),
            format!("rgb({r}, {g}, {b})"),
            format!("hsl({h}, {s}%, {l}%)"),
        ];
    }
    let alpha = (f32::from(a) / 2.55).round();
    vec![
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}"),
        format!("rgb({r} {g} {b} / {alpha}%)"),
        format!("hsl({h} {s}% {l}% / {alpha}%)"),
    ]
}

fn hsl(r: u8, g: u8, b: u8) -> (u32, u32, u32) {
    let [r, g, b] = [r, g, b].map(|part| f32::from(part) / 255.);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (light, range) = ((max + min) / 2., max - min);
    if range == 0. {
        return (0, 0, (light * 100.).round() as u32);
    }
    let saturation = range / (1. - (2. * light - 1.).abs());
    let sector = if max == r {
        ((g - b) / range).rem_euclid(6.)
    } else if max == g {
        (b - r) / range + 2.
    } else {
        (r - g) / range + 4.
    };
    let round = |value: f32| (value * 100.).round() as u32;
    ((sector * 60.).round() as u32 % 360, round(saturation), round(light))
}

impl Render for Detail {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let pane = self.look == Look::Pane;
        let base = column().w_full().text_color(theme.ink).when(pane, |base| base.h_full());
        let Some(shown) = &self.clip else {
            return base
                .items_center()
                .justify_center()
                .p(px(24.))
                .text_size(px(13.))
                .text_color(theme.ink3)
                .child(t!("Choose a clip to see it here"));
        };
        let base = match pane {
            true => base.child(self.header(shown, window, cx)),
            false => base,
        };
        if let Some(editor) = &self.editor {
            return base.child(self.editor(editor, shown.clip.row.kind == Kind::Code, cx));
        }
        base.when(!pane, |base| base.pt(px(10.)))
            .child(self.content(shown, cx))
            .children(self.note(shown, &theme))
            .child(self.buttons(shown, cx))
            .children(self.pieces(shown, window, cx))
            .child(self.facts(shown, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_in_every_notation() {
        let green = classify::Rgba { r: 15, g: 123, b: 92, a: 255 };
        assert_eq!(notations(green), ["#0F7B5C", "rgb(15, 123, 92)", "hsl(163, 78%, 27%)"]);
        let half = classify::Rgba { r: 255, g: 0, b: 0, a: 128 };
        assert_eq!(notations(half), ["#FF000080", "rgb(255 0 0 / 50%)", "hsl(0 100% 50% / 50%)"]);
        let grey = classify::Rgba { r: 128, g: 128, b: 128, a: 255 };
        assert_eq!(notations(grey)[2], "hsl(0, 0%, 50%)");
    }

    #[test]
    fn pictures_fit_the_details() {
        let near = |(width, height): (f32, f32)| (width.round(), height.round());
        assert_eq!(near(picture_frame(Some((1280, 800)), Look::Pane)), (310., 194.));
        assert_eq!(near(picture_frame(Some((1280, 800)), Look::Flyout)), (290., 181.));
        assert_eq!(near(picture_frame(Some((1080, 2400)), Look::Pane)), (310., 280.));
        assert_eq!(near(picture_frame(Some((4000, 60)), Look::Pane)), (310., 72.));
        assert_eq!(near(picture_frame(Some((32, 32)), Look::Pane)), (32., 96.));
    }
}
