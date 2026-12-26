use std::{cell::Cell, rc::Rc};

use gpui::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{Icon, Tooltip, focus_ring, focus_stop, row, shortcut_label};
use crate::theme::ActiveTheme;

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A square button with only an icon. Always has a name, for its tooltip and for screen
/// readers.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: Icon,
    label: SharedString,
    keys: SharedString,
    about: SharedString,
    size: f32,
    round: bool,
    active: bool,
    pinned: bool,
    quiet: bool,
    tab: bool,
    on_click: Option<OnClick>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> IconButton {
        IconButton {
            id: id.into(),
            icon,
            label: label.into(),
            keys: SharedString::default(),
            about: SharedString::default(),
            size: 30.,
            round: false,
            active: false,
            pinned: false,
            quiet: false,
            tab: false,
            on_click: None,
        }
    }

    /// The binding to show in the tooltip.
    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = keys.into();
        self
    }

    /// What the tooltip says below the name, for a button whose name does not say enough.
    pub fn about(mut self, about: &'static str) -> Self {
        self.about = about.into();
        self
    }

    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    pub fn round(mut self) -> Self {
        self.round = true;
        self
    }

    /// Draws the button as switched on.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Draws the icon in the colour of pins.
    pub fn pinned(mut self) -> Self {
        self.pinned = true;
        self
    }

    /// Steps back until the pointer is on it, for a button that every line of a list has.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Lets Tab reach the button. Not in the panel, where the search field keeps the focus.
    pub fn tab(mut self) -> Self {
        self.tab = true;
        self
    }

    pub fn on_click(mut self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let icon_size = if self.size < 28. || self.quiet { 16. } else { 18. };
        let color = match (self.pinned, self.active) {
            (true, _) => theme.pin,
            (false, true) => theme.accent_ink,
            _ if self.quiet => theme.ink3,
            _ => theme.ink2,
        };
        // Whoever has pressed a button knows what it does, and its menu may lie where the name would go.
        let is_rested_on = window
            .use_keyed_state((self.id.clone(), "rest"), cx, |_, _| Rc::new(Cell::new(false)))
            .read(cx)
            .clone();
        let (pressed, passed) = (is_rested_on.clone(), is_rested_on.clone());
        row()
            .id(self.id.clone())
            .debug_selector(|| self.id.to_string())
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .when(!self.about.is_empty(), |button| button.aria_description(self.about.clone()))
            .when(self.tab, |button| focus_ring(button, &self.id, window, cx))
            .relative()
            .flex_none()
            .justify_center()
            .size(px(self.size))
            .rounded(px(self.size * if self.round { 0.5 } else { 0.28 }))
            .cursor_pointer()
            .text_color(color)
            .when(self.active, |button| button.bg(theme.accent_wash))
            .hover(|style| style.bg(theme.field).text_color(if self.pinned { theme.pin } else { theme.ink }))
            .active(|style| style.bg(theme.line_strong))
            .on_any_mouse_down(move |_, _, _| pressed.set(false))
            .on_hover(move |is_over, _, _| passed.set(*is_over))
            .tooltip(Tooltip::build_while(self.label, self.keys, self.about, is_rested_on))
            .when_some(self.on_click, |button, on_click| {
                button.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx)
                })
            })
            .child(self.icon.size(px(icon_size)))
    }
}

/// How much weight a [`Button`] has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weight {
    /// The one thing most people will want.
    Primary,
    #[default]
    Normal,
    /// Only text until the pointer is on it.
    Quiet,
    Danger,
}

/// A button with words.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    icon_after: Option<Icon>,
    weight: Weight,
    /// Width and height. The width follows the label when there is none.
    size: (Option<f32>, f32),
    hint: &'static str,
    disabled: bool,
    tab: bool,
    on_click: Option<OnClick>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
        Button {
            id: id.into(),
            label: label.into(),
            icon: None,
            icon_after: None,
            weight: Weight::Normal,
            size: (None, 30.),
            hint: "",
            disabled: false,
            tab: false,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Behind the label, for a button that leads on.
    pub fn icon_after(mut self, icon: Icon) -> Self {
        self.icon_after = Some(icon);
        self
    }

    pub fn primary(mut self) -> Self {
        self.weight = Weight::Primary;
        self
    }

    pub fn quiet(mut self) -> Self {
        self.weight = Weight::Quiet;
        self
    }

    pub fn danger(mut self) -> Self {
        self.weight = Weight::Danger;
        self
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = (Some(width), height);
        self
    }

    /// The key that does the same, shown behind the label.
    pub fn hint(mut self, keys: &'static str) -> Self {
        self.hint = keys;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Lets Tab reach the button. Not in the panel, where the search field keeps the focus.
    pub fn tab(mut self) -> Self {
        self.tab = true;
        self
    }

    pub fn on_click(mut self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let (background, hover, text) = match self.weight {
            Weight::Primary => (theme.accent, theme.accent.opacity(0.88), theme.on_accent),
            Weight::Normal => (theme.field, theme.line_strong, theme.ink),
            Weight::Quiet => (gpui::transparent_black(), theme.field, theme.ink2),
            Weight::Danger => (theme.danger_fill, theme.danger_fill.opacity(0.88), theme.on_accent),
        };
        let strong = matches!(self.weight, Weight::Primary | Weight::Danger);
        let ring = if strong { text.opacity(0.8) } else { theme.accent_ink };
        row()
            .id(self.id.clone())
            .debug_selector(|| self.id.to_string())
            .role(gpui::Role::Button)
            .aria_label(self.label.clone())
            .when(self.tab && !self.disabled, |button| {
                focus_stop(button, &self.id, window, cx)
                    .border_2()
                    .border_color(gpui::transparent_black())
                    .focus_visible(move |style| style.border_color(ring))
            })
            .flex_none()
            .justify_center()
            .gap(px(7.))
            .map(|button| match self.size.0 {
                Some(width) => button.w(px(width)),
                None => button.px(px(12.)),
            })
            .h(px(self.size.1))
            .rounded(px(self.size.1 * 0.29))
            .bg(background)
            .text_size(px(13.))
            .text_color(text)
            .when(strong, |button| button.font_weight(FontWeight::MEDIUM))
            .map(|button| match self.disabled {
                true => button.opacity(0.45),
                false => {
                    button.cursor_pointer().hover(|style| style.bg(hover)).active(|style| style.opacity(0.8))
                }
            })
            .when_some(self.on_click.filter(|_| !self.disabled), |button, on_click| {
                button.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx)
                })
            })
            .when_some(self.icon, |button, icon| button.child(icon.size(px(17.))))
            .child(self.label)
            .when(!self.hint.is_empty(), |button| {
                button.child(div().text_size(px(12.)).opacity(0.8).child(shortcut_label(self.hint)))
            })
            .when_some(self.icon_after, |button, icon| button.child(icon.size(px(17.))))
    }
}
