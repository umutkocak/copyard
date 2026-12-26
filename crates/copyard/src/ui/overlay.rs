//! One menu or form floating above a view.

use gpui::{
    AnyView, Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Pixels, Point, Render,
    Subscription, anchored, deferred, px,
};

/// What stays free between an overlay and the edges of the window.
pub const MARGIN: Pixels = px(8.);

/// Implemented by views that can show an [`Overlay`].
pub trait HasOverlay: Sized {
    fn overlay(&mut self) -> &mut Option<Overlay>;
}

pub struct Overlay {
    view: AnyView,
    at: Point<Pixels>,
    _closed: Subscription,
}

impl Overlay {
    /// Shows `view` with its top left corner at `at`, moved so it fits into the window. It
    /// replaces what was open and goes away when it asks to.
    pub fn show<V, T>(view: Entity<T>, at: Point<Pixels>, owner: &mut V, cx: &mut Context<V>)
    where
        V: HasOverlay + 'static,
        T: Render + EventEmitter<DismissEvent>,
    {
        let closed = cx.subscribe(&view, |owner, _, _: &DismissEvent, cx| {
            *owner.overlay() = None;
            cx.notify();
        });
        *owner.overlay() = Some(Overlay { view: view.into(), at, _closed: closed });
        cx.notify();
    }

    pub fn element(&self) -> impl IntoElement + use<> {
        let anchored = anchored().position(self.at).snap_to_window_with_margin(MARGIN);
        deferred(anchored.child(self.view.clone())).with_priority(2)
    }
}
