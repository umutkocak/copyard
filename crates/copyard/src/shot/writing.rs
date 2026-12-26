//! Writing text on the picture. The system hands over letters the way it does for any text
//! field, so other alphabets, dead keys and input methods work.

use std::ops::Range;

use gpui::{Bounds, Context, EntityInputHandler, InteractiveElement, Pixels, Point, UTF16Selection, Window};

use super::{geometry::Area, keys, paint, view::Overlay};

/// Where a place counted in the units of the system is in our text.
fn from_units(text: &str, units: usize) -> usize {
    let mut counted = 0;
    for (at, letter) in text.char_indices() {
        if counted >= units {
            return at;
        }
        counted += letter.len_utf16();
    }
    text.len()
}

fn to_units(text: &str, at: usize) -> usize {
    text.char_indices().take_while(|(start, _)| *start < at).map(|(_, letter)| letter.len_utf16()).sum()
}

impl Overlay {
    pub(super) fn with_text_keys(&self, root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        use super::stage::Typing;
        macro_rules! edit {
            ($root:expr, $($action:ident => $change:expr),* $(,)?) => {
                $root$(.on_action(cx.listener(|this, _: &keys::$action, _, cx| {
                    this.change(cx, |stage| stage.edit($change));
                })))*
            };
        }
        edit!(root,
            NewLine => |typing| typing.replace(None, "\n"),
            DeleteBack => Typing::delete_back,
            DeleteForward => Typing::delete_forward,
            Left => Typing::left,
            Right => Typing::right,
            Home => Typing::home,
            End => Typing::end,
        )
        .on_action(cx.listener(|this, _: &keys::FinishText, _, cx| {
            this.change(cx, |stage| stage.finish_typing());
        }))
        .on_action(cx.listener(|this, _: &keys::PasteText, _, cx| {
            let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else { return };
            this.change(cx, |stage| stage.edit(|typing| typing.paste(&text)));
        }))
    }

    fn text(&self) -> &str {
        self.stage.typing().map_or("", |typing| typing.mark.text.as_str())
    }

    fn range(&self, units: Range<usize>) -> Range<usize> {
        from_units(self.text(), units.start)..from_units(self.text(), units.end)
    }
}

impl EntityInputHandler for Overlay {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range(range);
        *adjusted = Some(to_units(self.text(), range.start)..to_units(self.text(), range.end));
        self.text().get(range).map(str::to_owned)
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let caret = to_units(self.text(), self.stage.typing()?.caret);
        Some(UTF16Selection { range: caret..caret, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let composed = self.stage.typing()?.composed.clone()?;
        Some(to_units(self.text(), composed.start)..to_units(self.text(), composed.end))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.change(cx, |stage| stage.edit(|typing| typing.composed = None));
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.range(range));
        self.change(cx, |stage| stage.edit(|typing| typing.replace(range, text)));
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.range(range));
        self.change(cx, |stage| {
            stage.edit(|typing| {
                typing.replace(range, text);
                let start = typing.caret - text.len();
                typing.composed = (!text.is_empty()).then_some(start..typing.caret);
                if let Some(selected) = selected {
                    typing.caret = start + from_units(text, selected.end);
                }
            });
        });
    }

    /// Where the window of an input method goes.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (top, height) = self.caret()?;
        let caret = Area::new(top.x as i32, top.y as i32, 1, height as i32);
        Some(paint::on_window(caret, self.stage.scale))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_translated_for_the_system() {
        let text = "aş😀b";
        assert_eq!([0, 1, 2, 4, 5, 9].map(|units| from_units(text, units)), [0, 1, 3, 7, 8, 8]);
        assert_eq!([0, 1, 3, 7, 8].map(|at| to_units(text, at)), [0, 1, 2, 4, 5]);
    }
}
