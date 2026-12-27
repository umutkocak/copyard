//! The useful parts of a clip as small buttons: the phone number in a message, the code in
//! a mail.

use std::ops::Range;

use copyard_core::{
    ClipDetail, Kind, classify, lang,
    pieces::{self, Piece, PieceKind},
    t,
};
use gpui::{
    Div, InteractiveElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
    TextRun, Window, div, px,
};

use super::{
    item,
    parts::{number_cap, swatch},
    words::without_scheme,
};
use crate::{
    theme::Theme,
    ui::{Icon, Tooltip, row},
};

/// The keys that paste the first pieces.
pub const KEYS: [&str; 9] = ["alt-1", "alt-2", "alt-3", "alt-4", "alt-5", "alt-6", "alt-7", "alt-8", "alt-9"];

const GAP: f32 = 5.;
const HEIGHT: f32 = 28.;
const TEXT_SIZE: f32 = 12.;
const ICON: f32 = 15.;
/// The space left of the icon, behind it, and right of the text.
const SPACE: [f32; 3] = [7., 5., 9.];

/// The pieces of a clip. What is hidden has none, and files are chosen by their names.
pub fn of(clip: &ClipDetail) -> Vec<Piece> {
    if clip.row.sensitive || clip.row.kind == Kind::Files { Vec::new() } else { pieces::pieces(&clip.text) }
}

pub fn icon(kind: PieceKind) -> Icon {
    match kind {
        PieceKind::Code => Icon::Password,
        PieceKind::Iban => Icon::Bank,
        PieceKind::Phone => Icon::Phone,
        PieceKind::Email => Icon::Mail,
        PieceKind::Link => Icon::Link,
        PieceKind::Reference => Icon::Number,
        PieceKind::Amount => Icon::Money,
        PieceKind::Date => Icon::Calendar,
        PieceKind::Time => Icon::Clock,
        PieceKind::Color => Icon::Color,
        PieceKind::Path => Icon::Folder,
    }
}

/// A piece as a button shows it, without what nobody reads in a link.
pub fn label(piece: &Piece) -> SharedString {
    match piece.kind {
        PieceKind::Link => without_scheme(&piece.text).to_owned().into(),
        _ => piece.text.clone().into(),
    }
}

/// How wide the button for a text wants to be.
fn width(label: &SharedString, window: &Window) -> f32 {
    let run: TextRun = window.text_style().to_run(label.len());
    let line = window.text_system().shape_line(label.clone(), px(TEXT_SIZE), &[run], None);
    // A whole number, so that nothing is cut off for a fraction of a pixel.
    (f32::from(line.width) + SPACE.iter().sum::<f32>() + ICON).ceil()
}

/// The buttons in at most two rows, and how many did not fit.
pub struct Layout {
    pub rows: Vec<Range<usize>>,
    pub left_out: usize,
}

impl Layout {
    pub fn new(labels: &[SharedString], room: f32, window: &Window) -> Layout {
        let widths: Vec<f32> = labels.iter().map(|label| width(label, window)).collect();
        // Room for "8 more".
        Layout::of(&widths, room, 54.)
    }

    /// Fills the rows from the left. When not all fit, the second one ends with a button for
    /// the rest, which is `rest` wide.
    fn of(widths: &[f32], room: f32, rest: f32) -> Layout {
        let row = |start: usize, room: f32| {
            let mut used = -GAP;
            let fitting = widths[start..].iter().take_while(|width| {
                used += GAP + width.min(room);
                used <= room
            });
            start..start + fitting.count()
        };
        let first = row(0, room);
        let mut second = row(first.end, room);
        if second.end < widths.len() {
            second = row(first.end, room - GAP - rest);
        }
        let left_out = widths.len() - second.end;
        let rows = [first, second].into_iter().filter(|row| !row.is_empty() || left_out > 0);
        Layout { rows: rows.collect(), left_out }
    }
}

/// One piece as a button. While `number` is set, the digit takes the place of the icon.
pub fn button(
    index: usize,
    piece: &Piece,
    label: SharedString,
    number: bool,
    room: f32,
    theme: &Theme,
) -> Stateful<Div> {
    let color = (piece.kind == PieceKind::Color).then(|| classify::parse_color(&piece.text)).flatten();
    let sign = row().flex_none().justify_center().size(px(ICON));
    let sign = match (number && index < KEYS.len(), color) {
        (true, _) => sign.child(number_cap(index + 1, false, theme).text_color(theme.ink)),
        (false, Some(color)) => sign.child(swatch(item::color(color), 13., false, theme)),
        (false, None) => sign.child(icon(piece.kind).size(px(ICON)).text_color(theme.ink2)),
    };
    let (background, hover) = (theme.card, theme.card_hover);
    row()
        .id(("piece", index))
        .role(gpui::Role::Button)
        .aria_label(t!("Paste only {text}", text = piece.text))
        .flex_none()
        .max_w(px(room))
        .h(px(HEIGHT))
        .pl(px(SPACE[0]))
        .pr(px(SPACE[2]))
        .gap(px(SPACE[1]))
        .rounded(px(8.))
        .bg(background)
        .text_size(px(TEXT_SIZE))
        .text_color(theme.ink)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(|style| style.opacity(0.8))
        .tooltip(Tooltip::build(about(piece), KEYS.get(index).copied().unwrap_or_default()))
        .child(sign)
        .child(div().min_w_0().truncate().child(label))
}

/// What a piece is, and what pasting changes about it.
fn about(piece: &Piece) -> String {
    let what = lang::text(piece.kind.label());
    match &piece.plain {
        Some(_) => t!("{what}, pasted without spaces", what),
        None => what.to_owned(),
    }
}

/// The button behind the last piece that fits, for the list with all of them.
pub fn more(count: usize, theme: &Theme) -> Stateful<Div> {
    let hover = theme.field;
    row()
        .id("more-pieces")
        .role(gpui::Role::Button)
        .aria_label(t!("{number} more", number = count))
        .flex_none()
        .h(px(HEIGHT))
        .px(px(8.))
        .rounded(px(8.))
        .text_size(px(TEXT_SIZE))
        .text_color(theme.ink2)
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .active(|style| style.opacity(0.8))
        .child(SharedString::from(t!("{number} more", number = count)))
}

/// The rows below each other, with the same space as between two buttons.
pub fn frame() -> Div {
    crate::ui::column().gap(px(GAP))
}

pub fn line() -> Div {
    row().gap(px(GAP))
}

#[cfg(test)]
mod tests {
    use super::Layout;

    #[test]
    fn two_rows_and_a_button_for_the_rest() {
        let rows = |widths: &[f32]| {
            let layout = Layout::of(widths, 300., 50.);
            (layout.rows.iter().map(|row| row.len()).collect::<Vec<_>>(), layout.left_out)
        };
        assert_eq!(rows(&[]), (vec![], 0));
        assert_eq!(rows(&[100.]), (vec![1], 0));
        assert_eq!(rows(&[147., 148.]), (vec![2], 0));
        assert_eq!(rows(&[147., 149.]), (vec![1, 1], 0));
        // One that is too long is cut, so it has a row for itself.
        assert_eq!(rows(&[900., 100.]), (vec![1, 1], 0));
        assert_eq!(rows(&[900., 900.]), (vec![1, 1], 0));
        assert_eq!(rows(&[100., 100., 100., 100.]), (vec![2, 2], 0));
        // The fifth does not fit, and neither does the fourth next to "2 more".
        assert_eq!(rows(&[100., 100., 141., 100., 100.]), (vec![2, 1], 2));
        assert_eq!(rows(&[900., 900., 100.]), (vec![1, 1], 1));
    }
}
