//! Putting clips and folders somewhere else with the mouse.

use std::rc::Rc;

use copyard_core::{ClipId, GroupId, t};
use copyard_platform::drag;
use gpui::{
    AppContext, ClickEvent, Context, Div, DragMoveEvent, Empty, InteractiveElement, IntoElement, MouseButton,
    MouseClickEvent, MouseDownEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::{Panel, spot::Spot};
use crate::{
    clip::{Item, words::count},
    groups::{self, DraggedClips},
    request::Request,
    theme::ActiveTheme,
    ui::{FONT, Icon, cut::reaches_out, row},
};

/// How far away from the panes the pointer has to be for clips to leave them, in logical
/// pixels. More than the gap between two panes.
const OUTSIDE: f32 = 16.;

/// Hands are not still. Until the pointer is farther away than this from where the button went
/// down, in logical pixels, it is a click. GPUI calls it dragging much earlier.
const SLIP: f64 = 6.;

/// A folder on its way into another one.
#[derive(Clone)]
pub struct DraggedFolder(pub GroupId);

impl Panel {
    /// Adds what a click on a clip does.
    pub(super) fn on_clip_click(
        &self,
        element: Stateful<Div>,
        clip: ClipId,
        click: impl Fn(&mut Panel, &ClickEvent, &mut Window, &mut Context<Panel>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let click = Rc::new(click);
        let slipped = click.clone();
        self.notes_press(element, cx)
            .on_click(cx.listener(move |this, event, window, cx| click(this, event, window, cx)))
            .on_drop(cx.listener(move |this, dragged: &DraggedClips, window, cx| {
                if dragged.0.contains(&clip)
                    && let Some(event) = this.slip(window)
                {
                    slipped(this, &event, window, cx);
                }
            }))
    }

    /// Remembers where the button of the mouse goes down on something that can be dragged.
    fn notes_press(&self, element: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let press = cx.listener(|this, event: &MouseDownEvent, _, _| this.pressed = Some(event.clone()));
        element.on_mouse_down(MouseButton::Left, press)
    }

    /// The click that was meant when a drag ends next to where it began.
    fn slip(&self, window: &Window) -> Option<ClickEvent> {
        let (down, position) = (self.pressed.clone()?, window.mouse_position());
        ((position - down.position).magnitude() <= SLIP).then(|| {
            let (button, click_count) = (down.button, down.click_count);
            let up = MouseUpEvent { button, position, modifiers: window.modifiers(), click_count };
            ClickEvent::Mouse(MouseClickEvent { down, up })
        })
    }

    /// Lets a clip be dragged, together with the other marked ones.
    pub(super) fn draggable(
        &self,
        element: Stateful<Div>,
        item: &Item,
        marked: Vec<ClipId>,
    ) -> Stateful<Div> {
        let name = match marked.len() {
            0 | 1 => item.name(),
            number => count(number as u32, "clip").into(),
        };
        let clips = if marked.is_empty() { vec![item.row.id] } else { marked };
        element.on_drag(DraggedClips(clips), move |_, grip, window, cx| {
            let (from, text) = (window.mouse_position(), name.clone());
            cx.new(|_| DragLabel { icon: Icon::Copy, text, from, grip })
        })
    }

    /// Lets clips leave the panel when they are dragged over its edge.
    pub(super) fn lets_clips_out(&self, panel: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        if !drag::is_available() {
            return panel;
        }
        panel.on_drag_move(cx.listener(|this, event: &DragMoveEvent<DraggedClips>, window, cx| {
            if this.panes.reach(event.event.position, px(OUTSIDE)) {
                return;
            }
            let clips = event.drag(cx).0.clone();
            cx.stop_active_drag(window);
            cx.emit(Request::DragOut(clips));
        }))
    }

    /// Lets a row that stands for a place take what is dropped on it.
    pub(super) fn takes_drops(
        &self,
        row: Stateful<Div>,
        spot: Spot,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !matches!(spot, Spot::Latest | Spot::Pinned | Spot::Folder(_)) {
            return row;
        }
        let wash = cx.theme().accent_wash;
        let row = row.drag_over::<DraggedClips>(move |style, _, _, _| style.bg(wash)).on_drop(
            cx.listener(move |this, dragged: &DraggedClips, _, cx| this.drop_clips(spot, dragged, cx)),
        );
        let Spot::Folder(target) = spot else { return row };
        let model = self.model.clone();
        row.can_drop(move |dragged, _, cx| match dragged.downcast_ref::<DraggedFolder>() {
            Some(folder) => {
                folder.0 == target || !groups::is_within(target, folder.0, model.read(cx).groups())
            }
            None => true,
        })
        .drag_over::<DraggedFolder>(
            move |style, folder, _, _| {
                if folder.0 == target { style } else { style.bg(wash) }
            },
        )
        .on_drop(cx.listener(move |this, dragged: &DraggedFolder, window, cx| {
            if dragged.0 != target {
                this.move_folder(dragged.0, Some(target), cx);
            } else if this.slip(window).is_some() {
                this.set_spot(spot, cx);
            }
        }))
    }

    /// Lets a folder be dragged into another one.
    pub(super) fn draggable_folder(
        &self,
        row: Stateful<Div>,
        group: GroupId,
        name: SharedString,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.notes_press(row, cx).on_drag(DraggedFolder(group), move |_, grip, window, cx| {
            let (from, text) = (window.mouse_position(), name.clone());
            cx.new(|_| DragLabel { icon: Icon::Folder, text, from, grip })
        })
    }

    fn drop_clips(&mut self, spot: Spot, dragged: &DraggedClips, cx: &mut Context<Self>) {
        let clips = dragged.0.clone();
        match spot {
            Spot::Folder(group) => self.file(clips, Some(group), cx),
            Spot::Pinned => match self.model.update(cx, |model, cx| model.set_pinned(clips, true, cx)) {
                0 => self.tell(t!("Already pinned"), false, cx),
                pinned => self.tell(t!("Pinned {clips}", clips = count(pinned as u32, "clip")), true, cx),
            },
            _ => self.file(clips, None, cx),
        }
    }

    /// Puts a folder behind the others in `parent`.
    pub(super) fn move_folder(&mut self, group: GroupId, parent: Option<GroupId>, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.move_group(group, parent, u32::MAX, cx));
    }
}

/// What hangs at the pointer.
struct DragLabel {
    icon: Icon,
    text: SharedString,
    /// Where the pointer was when it began. The label comes once it is clear that this is no
    /// click.
    from: Point<Pixels>,
    /// Where the pointer holds the clip or folder. GPUI draws what is dragged as if it still had
    /// the corner of that.
    grip: Point<Pixels>,
}

impl Render for DragLabel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if (window.mouse_position() - self.from).magnitude() < SLIP / 2. {
            return Empty.into_any_element();
        }
        let theme = cx.theme();
        let (left, top) = (self.grip.x + px(10.), self.grip.y + px(12.));
        let label = div().pt(top).pl(left).font_family(FONT).child(
            row()
                .debug_selector(|| "drag-label".to_owned())
                .max_w(px(220.))
                .h(px(30.))
                .px(px(11.))
                .gap(px(7.))
                .rounded(px(9.))
                .bg(theme.accent)
                .text_color(theme.on_accent)
                .text_size(px(12.5))
                .shadow_md()
                .child(reaches_out(px(9.)))
                .child(self.icon.size(px(15.)))
                .child(div().min_w_0().truncate().child(self.text.clone())),
        );
        label.into_any_element()
    }
}
