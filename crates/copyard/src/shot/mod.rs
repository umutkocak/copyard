//! Pictures of the screen: choosing a part of it, drawing on it, reading the words in it.
//!
//! All screens are captured first and then covered by windows that show the frozen picture,
//! so menus and videos stay as they were at the moment of the shortcut. `stage` knows what
//! can happen on a screen, `view` connects it with a window, `flatten` makes the final
//! picture and `deliver` passes it on.

mod badge;
mod bar;
mod blur;
mod deliver;
mod drawing;
mod flatten;
mod frozen;
mod geometry;
mod glass;
mod keys;
mod loupe;
mod marker;
mod outline;
mod paint;
mod pictures;
mod reading;
mod stage;
mod stamp;
mod style;
mod view;
mod writing;

/// What the pictures of the interface need.
#[cfg(feature = "snapshots")]
pub mod demo;
#[cfg(all(test, feature = "snapshots"))]
mod tests;

use std::time::{Duration, Instant};

use copyard_core::t;
use copyard_platform::{
    memory,
    screen::{self, AppWindow, Screen},
    window::{self, Native},
};
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, DisplayId, Entity, Global, Subscription,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, point, px, size,
};

pub use frozen::picture;
pub use keys::bind_keys;

use crate::{
    model::{Change, Model},
    request::Purpose,
};
use frozen::Frozen;
use view::{Event, Overlay};

/// A program that is just closing, like the start menu, can still hand the keyboard on to
/// another one this long after the overlays appeared.
const SETTLING: Duration = Duration::from_millis(500);

/// The overlays on all screens, from the shortcut until they are closed.
pub struct Session {
    overlays: Vec<Covered>,
    /// Until then the overlays do not let go of the keyboard.
    settles: Option<Instant>,
    _subscriptions: Vec<Subscription>,
}

impl Global for Session {}

/// Starts a session, which ends as soon as one of its windows is gone, whoever closed it. The
/// next shortcut would do nothing otherwise.
pub fn begin(cx: &mut App) {
    let gone = cx.on_window_closed(|cx, id| {
        if overlays(cx).iter().any(|overlay| overlay.window.window_id() == id) {
            cx.defer(close);
        }
    });
    cx.set_global(Session { overlays: Vec::new(), settles: None, _subscriptions: vec![gone] });
}

/// Whether a part of the screen is being chosen, or the windows for that are on their way.
pub fn is_open(cx: &App) -> bool {
    cx.has_global::<Session>()
}

/// Freezes the screens and lets the user choose a part. Does nothing while a part is being
/// chosen already. `wait` for windows that were told to hide right before this and must not be
/// in the picture.
pub fn start(model: &Entity<Model>, purpose: Purpose, wait: bool, cx: &mut App) {
    if is_open(cx) {
        return;
    }
    begin(cx);
    let model = model.clone();
    cx.spawn(async move |cx: &mut AsyncApp| {
        if let Err(error) = open(&model, purpose, wait, cx).await {
            log::error!("no screenshot: {error:#}");
            cx.update(close);
            let text = t!("The screen could not be captured");
            model.update(cx, |_, cx| cx.emit(Change::Problem(text.into())));
        }
    })
    .detach();
}

/// What the system says about all screens at the same moment.
struct Moment {
    windows: Vec<AppWindow>,
    pointer: Option<(i32, i32)>,
    /// The picture of every screen, in the order of the screens.
    pictures: Vec<copyard_platform::Result<Vec<u8>>>,
}

impl Moment {
    /// One thread for each screen, so that many screens take no longer than one.
    fn capture(screens: &[Screen], wait: bool) -> Moment {
        if wait {
            screen::settle();
        }
        let (windows, pointer) = (screen::windows(), screen::pointer());
        let pictures = std::thread::scope(|scope| {
            let threads: Vec<_> =
                screens.iter().map(|screen| scope.spawn(move || screen::capture(screen))).collect();
            let failed = || Err(copyard_platform::Error::System("a thread ended early".into()));
            threads.into_iter().map(|thread| thread.join().unwrap_or_else(|_| failed())).collect()
        });
        Moment { windows, pointer, pictures }
    }
}

async fn open(model: &Entity<Model>, purpose: Purpose, wait: bool, cx: &mut AsyncApp) -> anyhow::Result<()> {
    let start = Instant::now();
    let overlays = prepare(model, purpose, wait, cx).await?;
    for native in overlays.iter().filter_map(|overlay| overlay.native.as_ref()) {
        native.show(true);
    }
    cx.update(|cx| {
        if is_open(cx) {
            cx.global_mut::<Session>().settles = Some(Instant::now() + SETTLING);
        }
    });
    log::info!("{} screens frozen in {:?}", overlays.len(), start.elapsed());
    Ok(())
}

/// A window that covers a screen with its frozen picture.
#[derive(Clone, Copy)]
struct Covered {
    window: WindowHandle<Overlay>,
    native: Option<Native>,
}

impl Covered {
    /// Asks the overlay something, or has it do something.
    fn with<R>(&self, cx: &mut App, act: impl FnOnce(&mut Overlay, &mut Context<Overlay>) -> R) -> Option<R> {
        self.window.update(cx, |overlay, _, cx| act(overlay, cx)).ok()
    }

    fn take_keyboard(&self, cx: &mut App) {
        if cx.active_window() == Some(self.window.into()) {
            return;
        }
        match self.native {
            // The window answers with messages of its own, which must not arrive while the
            // interface is in the middle of an update.
            Some(native) => cx.spawn(async move |_| native.show(true)).detach(),
            None => _ = self.window.update(cx, |_, window, _| window.activate_window()),
        }
    }
}

/// Captures all screens and covers them with windows, which are still hidden. The one with the
/// pointer comes last, because the last one to be shown gets the keyboard.
async fn prepare(
    model: &Entity<Model>,
    purpose: Purpose,
    wait: bool,
    cx: &mut AsyncApp,
) -> anyhow::Result<Vec<Covered>> {
    let screens = screen::screens()?;
    let captured = screens.clone();
    let moment = cx.background_spawn(async move { Moment::capture(&captured, wait) });
    let open = async {
        let mut opened = Vec::new();
        for screen in &screens {
            opened.push(open_window(model, purpose, *screen, cx).await?);
        }
        anyhow::Ok(opened)
    };
    let (moment, opened) = if window::CAN_BEGIN_HIDDEN {
        // The windows are made while the pictures are taken.
        let opened = open.await?;
        (moment.await, opened)
    } else {
        // They would be in the pictures.
        let moment = moment.await;
        (moment, open.await?)
    };
    let has_pointer = |screen: &Screen| {
        moment.pointer.is_some_and(|(x, y)| {
            let frame = screen.frame;
            x >= frame.x && y >= frame.y && x < frame.right() && y < frame.bottom()
        })
    };
    let (mut front, mut overlays) = (Vec::new(), Vec::new());
    for ((screen, picture), overlay) in screens.iter().zip(moment.pictures).zip(opened) {
        let frozen = Frozen::new(screen.frame.width, screen.frame.height, picture?)
            .ok_or_else(|| anyhow::anyhow!("the picture of a screen has a wrong size"))?;
        overlay.window.update(cx, |view, window, cx| {
            view.freeze(frozen, &moment.windows, moment.pointer, window, cx);
        })?;
        if has_pointer(screen) { front.push(overlay) } else { overlays.push(overlay) }
    }
    overlays.append(&mut front);
    Ok(overlays)
}

/// A hidden window that covers a screen.
async fn open_window(
    model: &Entity<Model>,
    purpose: Purpose,
    screen: Screen,
    cx: &mut AsyncApp,
) -> anyhow::Result<Covered> {
    let view_model = model.clone();
    let opened = cx.update(|cx| {
        cx.open_window(options(&screen), move |window, cx| {
            cx.new(|cx| Overlay::new(view_model, purpose, screen, window, cx))
        })
    });
    let window = opened.await?;
    let native = window.update(cx, |_, window, _| Native::new(window, window.scale_factor()))?;
    // Outside of the update: the window answers these calls right away.
    if let Some(native) = &native {
        native.make_cover();
        native.place(screen.frame);
        // Moving to a screen with another scale lets the system choose the size once more.
        if native.frame() != screen.frame {
            native.place(screen.frame);
        }
    }
    let overlay = Covered { window, native };
    cx.update(|cx| join(overlay, cx))?;
    Ok(overlay)
}

/// Makes an overlay a part of the session. If that ended meanwhile, the window goes as well.
fn join(overlay: Covered, cx: &mut App) -> anyhow::Result<()> {
    let window = overlay.window;
    if !is_open(cx) {
        window.update(cx, |_, window, _| window.remove_window())?;
        anyhow::bail!("it was given up before it was there");
    }
    let view = window.entity(cx)?;
    let follow = cx.subscribe(&view, move |_, event: &Event, cx| match event {
        Event::Claimed => cx.defer(move |cx| claim(window, cx)),
        Event::Entered => cx.defer(move |cx| enter(window, cx)),
        Event::Left => cx.defer(move |cx| leave(window, cx)),
        Event::Closed => cx.defer(close),
    });
    let session = cx.global_mut::<Session>();
    session.overlays.push(overlay);
    session._subscriptions.push(follow);
    Ok(())
}

fn options(screen: &Screen) -> WindowOptions {
    let logical = |pixels: i32| px(pixels as f32 / screen.scale);
    let mut frame = screen.frame;
    if !window::CAN_BEGIN_HIDDEN {
        // A dot is all that flashes up then. The window grows as soon as it is hidden.
        (frame.width, frame.height) = (1, 1);
    }
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(logical(frame.x), logical(frame.y)),
            size(logical(frame.width), logical(frame.height)),
        ))),
        display_id: Some(DisplayId::new(screen.id)),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        // The windows without the keyboard are as lively as the one with it.
        inactive_frame_interval: None,
        ..Default::default()
    }
}

fn overlays(cx: &App) -> Vec<Covered> {
    cx.try_global::<Session>().map_or(Vec::new(), |session| session.overlays.clone())
}

/// Something was chosen in one window, so nothing stays chosen in the others.
fn claim(owner: WindowHandle<Overlay>, cx: &mut App) {
    for overlay in overlays(cx).iter().filter(|overlay| overlay.window != owner) {
        overlay.with(cx, |overlay, cx| overlay.give_way(cx));
    }
}

/// The pointer is on the screen of this window, so no other one shows what is below it. The
/// keys belong to the screen with the pointer until something is chosen on one of them.
fn enter(window: WindowHandle<Overlay>, cx: &mut App) {
    let overlays = overlays(cx);
    for overlay in overlays.iter().filter(|overlay| overlay.window != window) {
        overlay.with(cx, |overlay, cx| overlay.forget_pointer(cx));
    }
    let chosen =
        overlays.iter().find(|overlay| overlay.with(cx, |overlay, _| overlay.is_chosen()) == Some(true));
    let below = overlays.iter().find(|overlay| overlay.window == window);
    if let Some(owner) = chosen.or(below) {
        owner.take_keyboard(cx);
    }
}

/// The keyboard went from this window to another one. When that belongs to another program, as
/// after Alt+Tab, frozen screens that hear no key would only be in the way. What was chosen or
/// drawn stays all the same, and gets the keyboard back when the pointer moves.
fn leave(window: WindowHandle<Overlay>, cx: &mut App) {
    let overlays = overlays(cx);
    let is_active = overlays.iter().any(|overlay| cx.active_window() == Some(overlay.window.into()));
    let is_empty = |overlay: &Covered| overlay.with(cx, |overlay, _| overlay.stage.is_empty()) != Some(false);
    if is_active || !overlays.iter().all(is_empty) {
        return;
    }
    let settles = cx.try_global::<Session>().and_then(|session| session.settles);
    match overlays.iter().find(|overlay| overlay.window == window) {
        Some(overlay) if settles.is_some_and(|until| Instant::now() < until) => overlay.take_keyboard(cx),
        _ => close(cx),
    }
}

/// Closes all overlays and gives their memory back.
fn close(cx: &mut App) {
    if !is_open(cx) {
        return;
    }
    let session = cx.remove_global::<Session>();
    for overlay in &session.overlays {
        if let Some(native) = &overlay.native {
            native.give_back_keyboard();
        }
        let _ = overlay.window.update(cx, |overlay, window, _| {
            overlay.empty(window);
            window.remove_window();
        });
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        cx.background_spawn(async { memory::trim() }).await;
    })
    .detach();
}
