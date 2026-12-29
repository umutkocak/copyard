use copyard_core::Kind;
use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, prelude::FluentBuilder, px, white,
};

use super::{
    Item, kind_icon,
    parts::{Tones, app_icon, check_mark, folder_dot, marks, place_number, styled, swatch, thumbnail},
    when,
};
use crate::{
    model::Model,
    theme::ActiveTheme,
    ui::{MONO, row},
};

pub const LINE_HEIGHT: f32 = 30.;

/// How much a clip stands out in its list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Emphasis {
    #[default]
    None,
    /// Still the chosen clip while the keyboard is somewhere else.
    Held,
    /// Chosen together with others.
    Marked,
    /// The one the keyboard acts on.
    Selected,
}

/// A clip as one line, as in a menu. What is around it handles clicks.
#[derive(IntoElement)]
pub struct Line {
    item: Item,
    model: Entity<Model>,
    emphasis: Emphasis,
    number: Option<usize>,
    quiet_number: bool,
    pinned_for: Option<f32>,
    suggestion: Option<AnyElement>,
}

impl Line {
    pub fn new(item: Item, model: Entity<Model>) -> Line {
        Line {
            item,
            model,
            emphasis: Emphasis::None,
            number: None,
            quiet_number: false,
            pinned_for: None,
            suggestion: None,
        }
    }

    pub fn emphasis(mut self, emphasis: Emphasis) -> Self {
        self.emphasis = emphasis;
        self
    }

    /// The digit that pastes this clip.
    pub fn number(mut self, number: Option<usize>) -> Self {
        self.number = number;
        self
    }

    /// Fades the digit, because the keys paste from another list right now.
    pub fn quiet_number(mut self, quiet: bool) -> Self {
        self.quiet_number = quiet;
        self
    }

    /// Seconds since it was pinned, while the pin still moves.
    pub fn pinned_for(mut self, pinned_for: Option<f32>) -> Self {
        self.pinned_for = pinned_for;
        self
    }

    pub fn suggestion(mut self, suggestion: Option<AnyElement>) -> Self {
        self.suggestion = suggestion;
        self
    }
}

impl RenderOnce for Line {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let Item { row: clip, head, tail, swatch: color, facts, .. } = &self.item;
        let selected = self.emphasis == Emphasis::Selected;
        let tones = Tones::new(&theme, selected);
        let icon = app_icon(clip.app, kind_icon(clip.kind), 20., selected, &self.model, window, cx);
        let picture = (clip.kind == Kind::Image).then(|| thumbnail(clip.id, (36., 22.), 5., &self.model, cx));
        let folder = clip
            .group
            .and_then(|group| self.model.read(cx).group(group))
            .map(|group| folder_dot(if selected { white() } else { theme.group(group.color) }));
        let code = clip.kind == Kind::Code && clip.title.is_none();
        let head = match head.text.is_empty() {
            true => facts.clone().into_any_element(),
            false => styled(head, selected, &theme).into_any_element(),
        };
        row()
            .w_full()
            .h(px(LINE_HEIGHT))
            .pl(px(8.))
            .pr(px(9.))
            .gap(px(9.))
            .rounded(px(9.))
            .text_size(px(13.))
            .text_color(tones.head)
            .map(|line| match self.emphasis {
                Emphasis::Selected => line.bg(theme.accent),
                Emphasis::Marked => line.bg(theme.accent_wash),
                Emphasis::Held => line.bg(theme.field),
                Emphasis::None => line.hover(|style| style.bg(theme.card)),
            })
            .child(icon.when(self.emphasis == Emphasis::Marked, |icon| icon.child(check_mark(&theme))))
            .children(self.number.map(|number| {
                place_number(number, selected, &theme).when(self.quiet_number, |cap| cap.opacity(0.4))
            }))
            .children(color.map(|color| swatch(color, 14., selected, &theme)))
            .children(picture)
            .child(
                row()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(code, |head| head.font_family(MONO).text_size(px(12.)))
                            .child(head),
                    )
                    .when(!tail.is_empty() && !code, |text| {
                        text.child(
                            div().flex_1().min_w_0().truncate().text_color(tones.meta).child(tail.clone()),
                        )
                    }),
            )
            .children(self.suggestion)
            .child(
                row()
                    .flex_none()
                    .gap(px(7.))
                    .text_size(px(11.5))
                    .text_color(tones.meta)
                    .when(clip.pinned || clip.has_note, |end| {
                        end.child(marks(clip.pinned, clip.has_note, self.pinned_for, selected, &theme))
                    })
                    .children(folder)
                    .child(SharedString::from(when::in_menu(clip.used_at, copyard_core::time::now()))),
            )
    }
}
