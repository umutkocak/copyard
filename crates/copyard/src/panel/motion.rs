//! How the panel moves. The list is there at once, and everything else unfolds from it:
//! drawers slide out beside it and the types spread above. A clip that is put into a folder
//! flies there, and the folder opens for it like a pocket.
//!
//! None of it has to be waited for. Keys and clicks work from the first frame on. Whoever
//! opens the panel again and again sees less and less of it.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use copyard_core::{ClipId, GroupId, settings::PanelView};
use gpui::{
    AnyElement, App, Bounds, Context, Div, IntoElement, ParentElement, Pixels, Point, Styled, Task, canvas,
    div, point, px,
};

use super::{Panel, layout::Side, spot::Spot};
use crate::{
    clip::{Item, kind_icon},
    theme::Theme,
    ui::{
        cut::reaches_out,
        motion::{Glide, Spring, now, seconds, swing},
        row,
    },
};

/// How long a clip flies to its folder, and how long the folder shows that it arrived.
const FLIGHT: f32 = 0.27;
const ARRIVAL: f32 = 0.55;

/// Several clips fly one after the other, but not more than these.
const FLOCK: usize = 5;
const FLOCK_GAP: f32 = 0.035;

/// How long a new clip or a pin draws attention to itself.
const FRESH: f32 = 0.3;

/// How long it takes until the drawers are closed.
pub(super) const CLOSING: Duration = Duration::from_millis(125);

/// Opened again within the first number of seconds, the panel is there at once. It takes the
/// second number until it is as lively as before.
const CALM: (f32, f32) = (4., 30.);

pub(super) struct Motion {
    /// The panel opens with the next frame, this lively. The clock starts with it, because
    /// making the first frame can take a moment.
    opens: Option<(PanelView, f32)>,
    /// When the panel was hidden the last time.
    closed: Option<Instant>,
    /// How much is visible of the panel, from 0 to 1.
    shown: Spring,
    /// How far the drawers with the folders and the details are open, and the bar with the
    /// types is spread.
    pub folders: Spring,
    pub details: Spring,
    pub bar: Spring,
    /// The width of the bar once it is spread. Known after it was drawn once.
    pub bar_width: Rc<Cell<f32>>,
    /// How far the compact menu is unrolled and what is beside it is open, and where that is.
    pub roll: Spring,
    pub flyout: Spring,
    pub flyout_top: Spring,
    /// The highlights behind the chosen type and the chosen place.
    pub types: Glide,
    pub places: Glide,
    /// Where the icons of the folders are in this frame and were in the last one, to fly
    /// there.
    folders_at: Rc<RefCell<HashMap<GroupId, Bounds<Pixels>>>>,
    folders_were: HashMap<GroupId, Bounds<Pixels>>,
    /// The rows from this one on move up into the gap of a clip that is gone.
    gap: Option<(usize, f32, Instant)>,
    fresh: Vec<(ClipId, Instant)>,
    pins: Vec<(ClipId, Instant)>,
    flights: Vec<Flight>,
    /// Does what can only be done once a movement is over.
    pub after: Option<Task<()>>,
}

impl Default for Motion {
    fn default() -> Self {
        Motion {
            opens: None,
            closed: None,
            shown: Spring::new(1., 60.),
            folders: Spring::new(1., 38.),
            details: Spring::new(1., 38.),
            bar: Spring::new(1., 34.),
            bar_width: Rc::new(Cell::new(520.)),
            roll: Spring::new(1., 42.),
            flyout: Spring::new(1., 46.),
            flyout_top: Spring::new(0., 46.),
            types: Glide::default(),
            places: Glide::default(),
            folders_at: Rc::default(),
            folders_were: HashMap::new(),
            gap: None,
            fresh: Vec::new(),
            pins: Vec::new(),
            flights: Vec::new(),
            after: None,
        }
    }
}

/// A clip on its way into a folder.
struct Flight {
    item: Item,
    from: Point<Pixels>,
    folder: GroupId,
    /// Can be a little in the future.
    since: Instant,
}

/// What a clip on screen looked like before something changed.
pub(super) struct Seen {
    index: usize,
    id: ClipId,
    pinned: bool,
    group: Option<GroupId>,
    bounds: Bounds<Pixels>,
}

impl Motion {
    /// Everything opens with the next frame, or is open already. `lively` goes from 0 to 1.
    pub fn open(&mut self, view: PanelView, details: bool, lively: f32) {
        for spring in [&mut self.shown, &mut self.folders, &mut self.bar, &mut self.roll] {
            spring.jump(1.);
        }
        self.flyout.jump(0.);
        self.details.jump(if details { 1. } else { 0. });
        self.opens = (lively > 0.).then_some((view, lively));
        self.types.forget();
        self.places.forget();
        self.stop();
    }

    /// Everything is hidden.
    pub fn close(&mut self, now: Instant) {
        self.closed = Some(now);
        self.stop();
    }

    /// How lively the panel should open now.
    pub fn liveliness(&self, now: Instant) -> f32 {
        self.closed.map_or(1., |closed| ((seconds(closed, now) - CALM.0) / (CALM.1 - CALM.0)).clamp(0., 1.))
    }

    /// Lets what is beside the compact menu follow what belongs there: nothing, or
    /// something this far below the top of the menu.
    pub fn follow_flyout(&mut self, top: Option<f32>, animated: bool, now: Instant) {
        let was_open = self.flyout.target() > 0.;
        match top {
            None => self.flyout.jump(0.),
            Some(top) if !animated => {
                self.flyout.jump(1.);
                self.flyout_top.jump(top);
            }
            Some(top) if !was_open => {
                self.flyout.throw(0.12, 1., now);
                self.flyout_top.jump(top);
            }
            Some(top) if top != self.flyout_top.target() => self.flyout_top.send(top, now),
            Some(_) => {}
        }
    }

    /// Everything beside the list goes back behind it.
    pub fn fold(&mut self, now: Instant) {
        self.folders.send(0., now);
        self.details.send(0., now);
        self.bar.send(0.2, now);
    }

    /// Forgets what is still flying or closing.
    pub fn stop(&mut self) {
        (self.gap, self.after) = (None, None);
        self.fresh.clear();
        self.pins.clear();
        self.flights.clear();
    }

    /// Call at the start of every frame. Returns how much of the panel is visible.
    pub fn begin(&mut self, now: Instant) -> f32 {
        if let Some((view, lively)) = self.opens.take() {
            let from = |start: f32| 1. - (1. - start) * lively;
            self.shown.throw(from(0.45), 1., now);
            match view {
                PanelView::Hybrid => {
                    self.folders.throw(from(0.15), 1., now);
                    self.bar.throw(from(0.35), 1., now);
                    let details = self.details.target();
                    self.details.throw(details * from(0.15), details, now);
                }
                PanelView::Compact => self.roll.throw(from(0.55), 1., now),
            }
        }
        self.folders_were = self.folders_at.take();
        self.gap = self.gap.filter(|(_, _, since)| seconds(*since, now) < 0.2);
        self.fresh.retain(|(_, since)| seconds(*since, now) < FRESH);
        self.pins.retain(|(_, since)| seconds(*since, now) < FRESH);
        self.flights.retain(|flight| seconds(flight.since, now) < FLIGHT + ARRIVAL);
        self.shown.value(now)
    }

    /// Whether the next frame looks different from this one.
    pub fn moves(&self, now: Instant) -> bool {
        let springs =
            [self.shown, self.folders, self.details, self.bar, self.roll, self.flyout, self.flyout_top];
        springs.iter().any(|spring| spring.moves(now))
            || self.gap.is_some()
            || !(self.fresh.is_empty() && self.pins.is_empty() && self.flights.is_empty())
    }

    /// How far a row still is below its place because of a clip that is gone.
    pub fn gap_above(&self, index: usize, now: Instant) -> f32 {
        let Some((_, height, since)) = self.gap.filter(|(first, ..)| index >= *first) else { return 0. };
        let mut left = Spring::new(0., 40.);
        left.throw(height, 0., since);
        left.value(now)
    }

    /// From 0 to 1 while a clip that was just copied comes in.
    pub fn arrival(&self, clip: ClipId, now: Instant) -> f32 {
        let Some((_, since)) = self.fresh.iter().find(|(id, _)| *id == clip) else { return 1. };
        let mut place = Spring::new(0., 32.);
        place.throw(0., 1., *since);
        place.value(now)
    }

    /// Seconds since a clip on screen was pinned, for a short time.
    pub fn pinned_for(&self, clip: ClipId, now: Instant) -> Option<f32> {
        self.pins.iter().find(|(id, _)| *id == clip).map(|(_, since)| seconds(*since, now))
    }

    /// What a folder does because of the clips that fly to it.
    fn pocket(&self, folder: GroupId, now: Instant) -> Pocket {
        let mut pocket = Pocket::default();
        for flight in self.flights.iter().filter(|flight| flight.folder == folder) {
            let time = seconds(flight.since, now) - FLIGHT;
            if time < 0. {
                pocket.coming += 1;
                // The pocket opens shortly before the clip is there.
                pocket.open = pocket.open.max(((time + 0.12) / 0.12).clamp(0., 1.));
            } else {
                pocket.open = if pocket.open > 0. { pocket.open } else { swing(time) };
                pocket.stitch = pocket.stitch.max(1. - time / ARRIVAL);
            }
        }
        pocket
    }
}

/// The state of a folder while clips fly to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Pocket {
    /// Clips that are not there yet. They are not counted before they arrive.
    pub coming: u32,
    /// How far the front gives way. Swings a little past the rest when a clip fell in.
    pub open: f32,
    /// How visible the seam around the row is.
    pub stitch: f32,
}

impl Pocket {
    /// Stitches around the row of a folder that just got something.
    pub fn seam(self, radius: f32, theme: &Theme) -> Option<Div> {
        let color = theme.pin.opacity(self.stitch.min(1.));
        let seam = div().absolute().inset_0().rounded(px(radius)).border_1().border_dashed();
        (self.stitch > 0.).then(|| seam.border_color(color))
    }
}

impl Panel {
    // What changes

    /// The clips on screen, to find out later what happened to them.
    pub(super) fn seen(&self, cx: &Context<Self>) -> Vec<Seen> {
        if cx.reduce_motion() {
            return Vec::new();
        }
        let first = match self.view {
            PanelView::Hybrid => self.feed.first_visible(),
            PanelView::Compact => self.menu.top(),
        };
        let rows = (first..self.feed.len()).map_while(|index| {
            let (row, bounds) = (&self.feed.item(index)?.row, self.clip_bounds(index, cx)?);
            Some(Seen { index, id: row.id, pinned: row.pinned, group: row.group, bounds })
        });
        rows.take(40).collect()
    }

    fn clip_bounds(&self, index: usize, cx: &Context<Self>) -> Option<Bounds<Pixels>> {
        match self.view {
            PanelView::Hybrid => self.feed.list().bounds_for_item(index),
            PanelView::Compact => self.line_bounds(index, cx),
        }
    }

    /// Lets the clips on screen show what happened to them since `before`.
    pub(super) fn show_changes(&mut self, before: &[Seen], cx: &Context<Self>) {
        let (Some(first), now) = (before.first(), now()) else { return };
        let mut gone: Vec<&Seen> = Vec::new();
        let mut flying = 0;
        for seen in before {
            let Some(item) = self.feed.find(seen.id).cloned() else {
                gone.push(seen);
                continue;
            };
            if item.row.pinned && !seen.pinned {
                self.motion.pins.push((seen.id, now));
            }
            let folder = item.row.group.filter(|folder| seen.group != Some(*folder));
            if let Some(folder) = folder.filter(|_| flying < FLOCK && !cx.has_active_drag()) {
                let from = seen.bounds.origin + point(px(34.), seen.bounds.size.height / 2.);
                let since = now + Duration::from_secs_f32(flying as f32 * FLOCK_GAP);
                let folder = self.visible_folder(folder, cx);
                self.motion.flights.push(Flight { item, from, folder, since });
                flying += 1;
            }
        }
        // Neighbours leave one gap. Anything else closes without a movement.
        if let (Some(top), Some(end)) = (gone.first(), gone.last())
            && end.index - top.index + 1 == gone.len()
        {
            let height = f32::from(end.bounds.bottom() - top.bounds.top());
            self.motion.gap = Some((top.index, height, now));
        }
        // Whatever stands above the first known clip came in since.
        if gone.is_empty() {
            let new = (first.index..first.index + 3).map_while(|index| self.feed.id(index));
            let new = new.take_while(|id| before.iter().all(|seen| seen.id != *id));
            self.motion.fresh.extend(new.map(|id| (id, now)));
        }
    }

    /// The folder itself, or the closest one around it that is on screen.
    fn visible_folder(&self, folder: GroupId, cx: &App) -> GroupId {
        let model = self.model.read(cx);
        let around = std::iter::successors(Some(folder), |id| model.group(*id)?.parent);
        around.into_iter().find(|id| self.motion.folders_were.contains_key(id)).unwrap_or(folder)
    }

    // What flies

    /// What a place does because of the clips that fly to it.
    pub(super) fn pocket(&self, spot: Spot) -> Pocket {
        match spot {
            Spot::Folder(folder) => self.motion.pocket(folder, now()),
            _ => Pocket::default(),
        }
    }

    /// Remembers where the icon of a folder is. Goes into that icon.
    pub(super) fn folder_is_here(&self, folder: GroupId) -> impl IntoElement + use<> {
        let places = self.motion.folders_at.clone();
        canvas(
            move |bounds, window, _| {
                // Rows that are scrolled away cannot be flown to.
                if window.content_mask().bounds.contains(&bounds.center()) {
                    places.borrow_mut().insert(folder, bounds);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// The clips in the air.
    pub(super) fn flying(&self, now: Instant, theme: &Theme) -> Vec<AnyElement> {
        let chips = self.motion.flights.iter().filter_map(|flight| {
            let time = seconds(flight.since, now) / FLIGHT;
            let folder = self.motion.folders_were.get(&flight.folder)?;
            (flight.since <= now && time < 1.).then(|| chip(flight, folder.center(), time, theme))
        });
        chips.collect()
    }
}

/// A pane beside the list or the menu that comes out from behind it. `open` goes from 0 to
/// 1. The content keeps its width and moves with the outer edge.
pub(super) fn drawer(pane: Div, content: impl IntoElement, width: f32, open: f32, side: Side) -> Div {
    let content = div().flex().flex_col().flex_none().w(px(width - 2.)).h_full().child(content);
    let pane = pane.flex_none().flex_row().w(px(width * open));
    match side {
        Side::Left => pane.child(content),
        Side::Right => pane.justify_end().child(content),
    }
}

/// A clip that is thrown in an arc and gets smaller on the way.
fn chip(flight: &Flight, to: Point<Pixels>, time: f32, theme: &Theme) -> AnyElement {
    let way = 1. - (1. - time).powf(1.5);
    let arc = 64. * 4. * way * (1. - way);
    let place = flight.from + (to - flight.from) * way - point(px(0.), px(arc));
    let size = 1. - 0.62 * way * way;
    let (width, height) = (px(38. * size), px(30. * size));
    row()
        .absolute()
        .left(place.x - width / 2.)
        .top(place.y - height / 2.)
        .w(width)
        .h(height)
        .justify_center()
        .rounded(px(9. * size))
        .bg(theme.popover)
        .border_1()
        .border_color(theme.line_strong)
        .shadow_md()
        .opacity(((1. - time) / 0.12).min(1.))
        .text_color(theme.accent_ink)
        .child(reaches_out(px(9. * size)))
        .child(kind_icon(flight.item.row.kind).size(px(17. * size)))
        .into_any_element()
}
