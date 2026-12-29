//! Small pieces that cards, lines and the details of a clip have in common.

use copyard_core::{AppId, ClipId, GroupColor, topics::Topic};
use gpui::{
    App, Div, Entity, HighlightStyle, Hsla, InteractiveElement, ObjectFit, ParentElement, SharedString,
    Styled, StyledImage, StyledText, Transformation, Window, div, img, point, prelude::FluentBuilder, px,
    radians, size, white,
};

use super::item::Piece;
use crate::{
    model::{Model, pictures::Picture},
    theme::{ActiveTheme, Theme},
    ui::{Icon, row},
};

/// The text colours on a clip, which turn white on the selected one.
#[derive(Clone, Copy)]
pub struct Tones {
    pub head: Hsla,
    pub body: Hsla,
    pub meta: Hsla,
}

impl Tones {
    pub fn new(theme: &Theme, selected: bool) -> Tones {
        if selected {
            let text = theme.on_accent;
            Tones { head: text, body: text.opacity(0.92), meta: text.opacity(0.86) }
        } else {
            Tones { head: theme.ink, body: theme.ink2, meta: theme.ink3 }
        }
    }
}

/// The icon of the app a clip came from, or a plain tile with `fallback`. `selected` is for tiles on
/// the accent colour.
pub fn app_icon(
    app: Option<AppId>,
    fallback: Icon,
    size: f32,
    selected: bool,
    model: &Entity<Model>,
    window: &mut Window,
    cx: &mut App,
) -> Div {
    let theme = *cx.theme();
    let side = (size * window.scale_factor()).round() as u32;
    let icon = app.and_then(|app| model.update(cx, |model, cx| model.icon(app, side, cx)));
    let tile = row().relative().flex_none().justify_center().size(px(size));
    let Some(icon) = icon else {
        let (back, sign) = match selected {
            true => (white().opacity(0.16), theme.on_accent),
            false => (theme.field, theme.ink2),
        };
        let sign = fallback.size(px((size * 0.62).round())).text_color(sign);
        return tile.rounded(px(size * 0.26)).bg(back).child(sign);
    };
    tile.child(img(icon).size_full())
}

/// The small sign on the app icon of a clip that is chosen together with others.
pub fn check_mark(theme: &Theme) -> Div {
    row()
        .absolute()
        .right(px(-4.))
        .bottom(px(-4.))
        .size(px(15.))
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(theme.popover)
        .bg(theme.accent)
        .text_color(theme.on_accent)
        .child(Icon::Check.size(px(10.)))
}

/// A folder in two tones of its colour.
pub fn folder_icon(color: Hsla, size: f32) -> Div {
    pocket_icon(color, size, 0.)
}

/// A folder whose front gives way, from 0 for closed to 1 for open.
pub fn pocket_icon(color: Hsla, size: f32, open: f32) -> Div {
    let layer = |icon: Icon, color: Hsla| icon.size(px(size)).absolute().top_0().left_0().text_color(color);
    // The front leans forward around its lower edge.
    let lean = Transformation::scale(gpui::size(1. + 0.10 * open, 1. - 0.30 * open))
        .with_translation(point(px(0.), px(0.12 * size * open)));
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(layer(Icon::FolderBack, color.opacity(0.42 + 0.25 * open.max(0.))))
        .child(layer(Icon::FolderFront, color).transformed(lean))
}

/// Says which folder a clip is in where there is no room for a name.
pub fn folder_dot(color: Hsla) -> Div {
    div().flex_none().size(px(7.)).rounded_full().bg(color)
}

/// The colour a clip describes.
pub fn swatch(color: Hsla, size: f32, selected: bool, theme: &Theme) -> Div {
    let edge = if selected { white().opacity(0.8) } else { theme.line_strong };
    div().flex_none().size(px(size)).rounded_full().bg(color).border_1().border_color(edge)
}

/// "✦ Snippets": the folder Copyard would choose, one click away.
pub fn suggestion(folder: SharedString, selected: bool, theme: &Theme) -> Div {
    let (text, edge, hover) = match selected {
        true => (theme.on_accent, theme.on_accent.opacity(0.6), white().opacity(0.18)),
        false => (theme.ink2, theme.ink3.opacity(0.5), theme.field),
    };
    row()
        .flex_none()
        .h(px(18.))
        .max_w(px(130.))
        .pl(px(6.))
        .pr(px(8.))
        .gap(px(4.))
        .rounded_full()
        .border_1()
        .border_dashed()
        .border_color(edge)
        .text_size(px(11.5))
        .line_height(px(15.))
        .text_color(text)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(Icon::SparkleSmall.size(px(12.)))
        .child(div().min_w_0().truncate().child(folder))
}

/// The small version of a picture in a frame of this size.
pub fn thumbnail(
    clip: ClipId,
    (width, height): (f32, f32),
    radius: f32,
    model: &Entity<Model>,
    cx: &mut App,
) -> Div {
    let theme = *cx.theme();
    let picture = model.update(cx, |model, cx| model.preview(clip, cx));
    let frame = row()
        .flex_none()
        .justify_center()
        .w(px(width))
        .h(px(height))
        .rounded(px(radius))
        .overflow_hidden()
        .bg(theme.field);
    match picture {
        Picture::Ready(image) => {
            frame.child(img(image).size_full().object_fit(ObjectFit::Cover).rounded(px(radius)))
        }
        Picture::Loading => frame,
        Picture::Missing => frame.text_color(theme.ink3).child(Icon::Image.size(px(height.min(20.)))),
    }
}

/// The frame for a picture in a card. It may cut a fifth off, which keeps cards in step,
/// but wide strips keep their proportions and small pictures their size.
pub fn thumbnail_size(image: Option<(u32, u32)>, height: f32) -> (f32, f32) {
    let (width_px, height_px) = image.unwrap_or((16, 10));
    let (width_px, height_px) = (width_px.max(1) as f32, height_px.max(1) as f32);
    let ratio = width_px / height_px;
    if image.is_some() && width_px <= height * 2. && height_px <= height {
        return (width_px.max(24.), height_px.max(24.));
    }
    if ratio > 2.5 {
        let width = (height * ratio).min(300.);
        return (width, (width / ratio).max(24.));
    }
    ((height * ratio * 1.25).clamp(height * 0.75, (height * 2.).min(286.)), height)
}

/// Text with its code colours and marked matches. On the accent colour, only the matches
/// stay visible.
pub fn styled(piece: &Piece, on_accent: bool, theme: &Theme) -> StyledText {
    let mark = if on_accent { white().opacity(0.3) } else { theme.mark };
    let matches = piece
        .matches
        .iter()
        .map(|range| (range.clone(), HighlightStyle { background_color: Some(mark), ..Default::default() }));
    let code = piece.code.iter().filter(|_| !on_accent).map(|(range, token)| {
        (range.clone(), HighlightStyle { color: Some(token.color(theme)), ..Default::default() })
    });
    StyledText::new(piece.text.clone()).with_highlights(gpui::combine_highlights(code, matches))
}

/// The digit that pastes a clip, drawn as a key.
pub fn number_cap(number: usize, selected: bool, theme: &Theme) -> Div {
    let (background, text) = match selected {
        true => (white().opacity(0.22), theme.on_accent),
        false => (theme.field, theme.ink2),
    };
    row()
        .flex_none()
        .justify_center()
        .size(px(18.))
        .rounded(px(5.))
        .bg(background)
        .text_size(px(11.))
        .line_height(px(18.))
        .text_color(text)
        .child(SharedString::from(number.to_string()))
}

/// The place of a clip in its list. Up to 9 it is the digit that pastes the clip. Beyond that
/// there is no key for it, so it does not look like one.
pub fn place_number(number: usize, selected: bool, theme: &Theme) -> Div {
    if number <= 9 {
        return number_cap(number, selected, theme);
    }
    row()
        .flex_none()
        .justify_center()
        .min_w(px(18.))
        .text_size(px(11.))
        .text_color(Tones::new(theme, selected).meta)
        .child(SharedString::from(number.to_string()))
}

/// Shows that a clip is pinned or has a note. `pinned_for` are the seconds since it was
/// pinned, while the pin still moves.
pub fn marks(pinned: bool, has_note: bool, pinned_for: Option<f32>, selected: bool, theme: &Theme) -> Div {
    let quiet = Tones::new(theme, selected).meta;
    row()
        .flex_none()
        .gap(px(5.))
        .when(has_note, |marks| marks.child(Icon::Note.size(px(13.)).text_color(quiet)))
        .when(pinned, |marks| {
            let color = if selected { theme.on_accent } else { theme.pin };
            let pin = Icon::PinFilled.size(px(13.)).text_color(color);
            marks.child(match pinned_for {
                Some(time) => pin.transformed(stab(time)),
                None => pin,
            })
        })
}

/// A pin that is pushed in: it comes from above, large, and trembles where it got stuck.
fn stab(time: f32) -> Transformation {
    let away = (-24. * time).exp();
    let tremble = 0.5 * (-13. * time).exp() * (46. * time).sin();
    Transformation::scale(size(1. + 1.3 * away, 1. + 1.3 * away))
        .with_translation(point(px(3. * away), px(-11. * away)))
        .with_rotation(radians(tremble))
        .with_alpha((time / 0.03).min(1.))
}

/// How a group that made itself looks: its icon, and the color a folder made of it gets.
pub fn topic_look(topic: Topic) -> (Icon, GroupColor) {
    match topic {
        Topic::Prompts => (Icon::Sparkle, GroupColor::Violet),
        Topic::Code => (Icon::Code, GroupColor::Blue),
        Topic::Social => (Icon::Chat, GroupColor::Pink),
        Topic::Media => (Icon::Movies, GroupColor::Red),
        Topic::Shopping => (Icon::Cart, GroupColor::Orange),
        Topic::Money => (Icon::Wallet, GroupColor::Green),
        Topic::Travel => (Icon::Airplane, GroupColor::Teal),
        Topic::Food => (Icon::Food, GroupColor::Amber),
        Topic::Work => (Icon::Briefcase, GroupColor::Slate),
        Topic::Learning => (Icon::Book, GroupColor::Blue),
        Topic::Design => (Icon::PaintBrush, GroupColor::Violet),
        Topic::Health => (Icon::HeartPulse, GroupColor::Red),
        Topic::Games => (Icon::Games, GroupColor::Green),
        Topic::Contacts => (Icon::ContactCard, GroupColor::Teal),
    }
}

#[cfg(test)]
mod tests {
    use super::thumbnail_size;

    #[test]
    fn pictures_get_a_fitting_frame() {
        assert_eq!(thumbnail_size(Some((1280, 800)), 88.), (176., 88.));
        assert_eq!(thumbnail_size(Some((3840, 2160)), 88.), (176., 88.));
        assert_eq!(thumbnail_size(Some((1000, 1000)), 88.), (110., 88.));
        assert_eq!(thumbnail_size(Some((1080, 2400)), 88.), (66., 88.));
        assert_eq!(thumbnail_size(Some((3000, 200)), 88.), (300., 24.));
        assert_eq!(thumbnail_size(Some((32, 32)), 88.), (32., 32.));
        assert_eq!(thumbnail_size(Some((8, 8)), 88.), (24., 24.));
        assert_eq!(thumbnail_size(None, 88.), (176., 88.));
        assert_eq!(thumbnail_size(Some((1280, 800)), 168.), (286., 168.));
    }
}
