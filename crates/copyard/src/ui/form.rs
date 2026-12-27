//! A small floating form with one text field, for names and notes.

use copyard_core::{GroupColor, t};
use gpui::{
    App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement, IntoElement, KeyBinding, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, actions, div, prelude::FluentBuilder, px,
};
use gpui_base::input::InputState;

use super::{Button, FONT, column, cut::reaches_out, row};
use crate::theme::ActiveTheme;

actions!(form, [Save, Cancel]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", Save, Some("Form > Input")),
        KeyBinding::new("escape", Cancel, Some("Form > Input")),
    ]);
}

/// What the user entered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub text: String,
    pub color: GroupColor,
}

type OnSave = Box<dyn FnOnce(Entry, &mut App)>;

pub struct Form {
    title: SharedString,
    save: SharedString,
    input: Entity<InputState>,
    /// The chosen colour, when the form asks for one.
    color: Option<GroupColor>,
    /// Saves an empty text too, which removes a name or note.
    allow_empty: bool,
    /// What it showed first. A change is then saved as well when something else is clicked or
    /// the window closes.
    before: Option<Entry>,
    on_save: Option<OnSave>,
    return_focus: Option<FocusHandle>,
}

impl EventEmitter<DismissEvent> for Form {}

impl Focusable for Form {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

pub struct Builder {
    title: SharedString,
    save: SharedString,
    placeholder: SharedString,
    text: SharedString,
    color: Option<GroupColor>,
    allow_empty: bool,
    keep_changes: bool,
}

impl Form {
    pub fn build(title: impl Into<SharedString>) -> Builder {
        Builder {
            title: title.into(),
            save: t!("Save").into(),
            placeholder: SharedString::default(),
            text: SharedString::default(),
            color: None,
            allow_empty: false,
            keep_changes: false,
        }
    }

    fn entry(&self, cx: &App) -> Option<Entry> {
        let text = self.input.read(cx).value().trim().to_owned();
        let is_enough = self.allow_empty || !text.is_empty();
        is_enough.then(|| Entry { text, color: self.color.unwrap_or_default() })
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.entry(cx) else { return };
        let on_save = self.on_save.take();
        self.dismiss(window, cx);
        if let Some(on_save) = on_save {
            window.defer(cx, move |_, cx| on_save(entry, cx));
        }
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_save = None;
        self.dismiss(window, cx);
    }

    /// The form is gone, and nobody has pressed Save or Cancel.
    fn left(&mut self, cx: &mut App) {
        let (Some(on_save), Some(before)) = (self.on_save.take(), self.before.take()) else { return };
        if let Some(entry) = self.entry(cx).filter(|entry| *entry != before) {
            on_save(entry, cx);
        }
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.return_focus.take() {
            window.focus(&focus, cx);
        }
        cx.emit(DismissEvent);
    }
}

impl Builder {
    /// The word on the button.
    pub fn save(mut self, label: impl Into<SharedString>) -> Self {
        self.save = label.into();
        self
    }

    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = text.into();
        self
    }

    pub fn color(mut self, color: GroupColor) -> Self {
        self.color = Some(color);
        self
    }

    pub fn allow_empty(mut self) -> Self {
        self.allow_empty = true;
        self
    }

    /// Saves a change as well when the form is left without a word. For something that is
    /// there already, like a name.
    pub fn keep_changes(mut self) -> Self {
        self.keep_changes = true;
        self
    }

    /// Creates the form and gives it the focus. The focus goes back when it closes.
    pub fn open(
        self,
        on_save: impl FnOnce(Entry, &mut App) + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Form> {
        let return_focus = window.focused(cx);
        let before = Entry { text: self.text.trim().to_owned(), color: self.color.unwrap_or_default() };
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(self.placeholder).default_value(self.text));
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        cx.new(|cx| {
            cx.on_release(Form::left).detach();
            Form {
                title: self.title,
                save: self.save,
                input,
                color: self.color,
                allow_empty: self.allow_empty,
                before: self.keep_changes.then_some(before),
                on_save: Some(Box::new(on_save)),
                return_focus,
            }
        })
    }
}

/// What a screen reader says for a colour.
fn color_name(color: GroupColor) -> &'static str {
    match color {
        GroupColor::Slate => t!("Slate"),
        GroupColor::Red => t!("Red"),
        GroupColor::Orange => t!("Orange"),
        GroupColor::Amber => t!("Amber"),
        GroupColor::Green => t!("Green"),
        GroupColor::Teal => t!("Teal"),
        GroupColor::Blue => t!("Blue"),
        GroupColor::Violet => t!("Violet"),
        GroupColor::Pink => t!("Pink"),
    }
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let swatches = GroupColor::ALL.map(|color| {
            let chosen = self.color == Some(color);
            row()
                .id(color as usize)
                .role(gpui::Role::RadioButton)
                .aria_label(color_name(color))
                .justify_center()
                .size(px(24.))
                .rounded_full()
                .cursor_pointer()
                .border_2()
                .border_color(if chosen { theme.group(color) } else { gpui::transparent_black() })
                .hover(|style| style.bg(theme.field))
                .child(div().size(px(14.)).rounded_full().bg(theme.group(color)))
                .on_click(cx.listener(move |form, _, _, cx| {
                    form.color = Some(color);
                    cx.notify();
                }))
        });
        column()
            .key_context("Form")
            .occlude()
            .on_action(cx.listener(|form, _: &Save, window, cx| form.save(window, cx)))
            .on_action(cx.listener(|form, _: &Cancel, window, cx| form.cancel(window, cx)))
            .on_mouse_down_out(cx.listener(|form, _, window, cx| {
                cx.stop_propagation();
                form.dismiss(window, cx);
            }))
            .w(px(290.))
            .p(px(12.))
            .gap(px(10.))
            .rounded(px(14.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.line)
            .shadow_lg()
            .font_family(FONT)
            .text_size(px(13.))
            .text_color(theme.ink)
            .child(reaches_out(px(14.)))
            .child(div().font_weight(FontWeight::MEDIUM).child(self.title.clone()))
            .child(
                row()
                    .h(px(34.))
                    .px(px(10.))
                    .rounded(px(9.))
                    .bg(theme.field)
                    .border_1()
                    .border_color(theme.accent_ink.opacity(0.55))
                    .child(div().flex_1().min_w_0().child(gpui_base::Input::new(&self.input))),
            )
            .when(self.color.is_some(), |form| {
                form.child(row().justify_between().mx(px(-3.)).children(swatches))
            })
            .child(
                row()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("cancel", t!("Cancel"))
                            .quiet()
                            .on_click(cx.listener(|form, _, window, cx| form.cancel(window, cx))),
                    )
                    .child(
                        Button::new("save", self.save.clone())
                            .primary()
                            .on_click(cx.listener(|form, _, window, cx| form.save(window, cx))),
                    ),
            )
    }
}
