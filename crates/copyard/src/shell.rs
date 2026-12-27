//! The running app. It owns the windows and everything the operating system gives us, and
//! connects them: a shortcut opens the panel, a chosen clip goes to the clipboard and into
//! the app the user came from, a changed setting reaches everyone it concerns.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use copyard_core::{
    ClipId, Format, Kind, Payload, Query, lang,
    message::Message,
    settings::{PanelView, Settings},
    store::SkipReason,
    t, time,
};
use copyard_platform::{
    Error, autostart, clipboard,
    drag::{self, Landing},
    foreground::{self, Target},
    hotkey::{HotkeyError, Hotkeys, Key, Shortcut},
    instance::Instance,
    language, memory, ocr, paste, recorder, screen, setup,
    tray::{Tray, TrayEvent, TrayState},
    typing,
    window::{Frame, Glass, Native, pointer, pointer_screen, take_second_click},
};
use futures::{StreamExt, channel::mpsc};
use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, Entity, Global, Keystroke, SharedString, Subscription, Task,
    WeakEntity, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, px, size,
};
use gpui_base::{ReduceMotionPreference, set_reduce_motion_preference};

use crate::{
    clip::{carry, content, words::capitalized},
    floating::{self, Floating},
    island::{self, Island},
    main_menu,
    model::{
        Change, Model,
        stack::{Entry, Stack, Then},
        worker::Worker,
    },
    panel::{Moved, Opening, Panel},
    request::{Form, Order, Purpose, Request, SettingsPage},
    theme,
    ui::{
        lens::{Backdrop, Lens},
        shortcut_label, window_with_keys,
    },
    welcome,
};

/// The ordinary keys to paste with.
const PASTE_KEYS: &str = if cfg!(target_os = "macos") { "cmd-v" } else { "ctrl-v" };

/// A stack that nobody used for this long gives the paste keys back.
const FORGOTTEN: Duration = Duration::from_mins(10);

/// The left edge of a panel that is out of the way, in physical pixels. No screen reaches it,
/// and Windows cannot report places much further away.
const FAR_AWAY: i32 = -30_000;

/// Menus of Windows fade away after a choice.
const MENU_FADES: Duration = Duration::from_millis(250);

/// How long the user has to press the paste keys where Copyard cannot.
const BY_HAND: Duration = Duration::from_secs(8);

/// A text of this length takes a second to type, and the user wonders what is happening.
const LONG_TO_TYPE: usize = 2_000;

/// How long a mouse button is held during a click, at most.
const CLICK: Duration = Duration::from_millis(400);

/// How long nothing was copied before Copyard updates itself, and how often it looks.
const QUIET: Duration = Duration::from_mins(5);

/// How often the open panel takes the keyboard back from programs that steal it.
const PATIENCE: usize = 3;
/// How long a program that just started may take to show the window it gave the keyboard to.
const APPEARING: Duration = Duration::from_millis(100);
/// How soon to look again whether a shortcut is still held.
const HELD: Duration = Duration::from_millis(50);

/// Keeps the shell alive for as long as the app runs, and tells later starts that it does.
struct Running(#[allow(dead_code)] Entity<Shell>, #[allow(dead_code)] Instance);

impl Global for Running {}

/// The global shortcuts, in the order of their slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    OpenPanel,
    /// Opens the panel in the view that is not the usual one.
    OpenOther,
    ToggleStack,
    PastePlain,
    PauseCapture,
    Screenshot,
    ReadScreen,
    /// The ordinary paste keys, taken over while a stack is waiting.
    PasteStack,
}

impl Slot {
    const ALL: [Slot; 8] = [
        Slot::OpenPanel,
        Slot::OpenOther,
        Slot::ToggleStack,
        Slot::PastePlain,
        Slot::PauseCapture,
        Slot::Screenshot,
        Slot::ReadScreen,
        Slot::PasteStack,
    ];

    fn from_number(number: u32) -> Option<Slot> {
        Slot::ALL.get(number as usize).copied()
    }
}

/// Something that happened outside the interface. Callbacks of the platform layer run on
/// their own threads and send these.
pub enum Signal {
    /// A global shortcut, and when it was pressed.
    Hotkey(u32, Instant),
    Tray(TrayEvent),
    /// Copyard was started again while it was running, to do this.
    Order(Order),
    /// A command in a terminal asks for this.
    Message(Message),
}

/// One paste on its way into another app, or a copy when there is none.
struct Paste {
    /// `None` leaves the clipboard as it is, because the user has just copied the right thing.
    payloads: Option<Vec<Payload>>,
    target: Option<Target>,
    /// An empty cell of a table only needs the key after it.
    presses_paste: bool,
    then: Option<Key>,
    /// The stack as it was before, to come back to when this goes wrong.
    before: Option<Stack>,
}

struct PanelWindow {
    handle: WindowHandle<Panel>,
    view: Entity<Panel>,
    native: Option<Native>,
}

impl PanelWindow {
    /// Makes the window, which stays hidden.
    async fn new(model: &Entity<Model>, cx: &mut AsyncApp) -> anyhow::Result<PanelWindow> {
        let hidden = cx.update(|cx| model.read(cx).settings().panel.hidden_in_captures);
        let model = model.clone();
        let opened = cx.update(|cx| {
            cx.open_window(panel_options(), move |window, cx| cx.new(|cx| Panel::new(model, window, cx)))
        });
        let handle = opened.await?;
        let (view, native) =
            handle.update(cx, |_, window, cx| (cx.entity(), Native::new(window, window.scale_factor())))?;
        // Outside of the update above: the window answers these calls right away.
        if let Some(native) = &native {
            native.make_panel();
            native.hide_in_captures(hidden);
            native.set_always_on_top(true);
        }
        Ok(PanelWindow { handle, view, native })
    }

    /// The window is made once and only hidden, but the system has the last word.
    fn exists(&self, cx: &App) -> bool {
        cx.windows().contains(&self.handle.into())
    }

    fn is_open(&self, cx: &App) -> bool {
        self.view.read(cx).is_open() && self.exists(cx)
    }

    /// Whether it was kept open and the user went on in another window.
    fn is_aside(&self, cx: &mut App) -> bool {
        self.view.read(cx).keeps_open()
            && self.is_without_keys(cx)
            && !self.native.is_some_and(|native| native.is_interrupted())
    }

    fn is_without_keys(&self, cx: &mut App) -> bool {
        self.handle.is_active(cx) == Some(false)
    }

    /// Whether the user pressed a key in it last, and did not use the pointer since then.
    fn is_used_with_keys(&self, cx: &mut App) -> bool {
        self.handle.update(cx, |_, window, _| window.last_input_was_keyboard()).unwrap_or(true)
    }
}

pub struct Shell {
    model: Entity<Model>,
    /// The settings as they were when they were last applied.
    applied: Option<Settings>,
    panel: PanelWindow,
    island: Entity<Island>,
    hotkeys: Option<Hotkeys>,
    /// The shortcut that opens the panel right now. Differs from the settings while another
    /// app has the chosen one.
    open_shortcut: String,
    tray: Option<Tray>,
    watcher: Option<clipboard::Watcher>,
    /// Where the user was before they came to the open panel.
    target: Option<Target>,
    /// When the user left it for another window.
    left: Option<Instant>,
    /// How often another program stole the keyboard since the panel opened.
    stolen: usize,
    regain: Option<Task<()>>,
    /// When the shortcut was pressed that is being followed right now.
    asked: Option<Instant>,
    /// Pastes on their way.
    pasting: usize,
    /// Those of them that press keys right now.
    pressing: usize,
    /// How often the user pressed the paste keys while a paste was still on its way.
    waiting: usize,
    /// Leaves the paste keys to the user for as long as it runs.
    by_hand: Option<Task<()>>,
    /// Whether the system has asked the user to let Copyard press keys.
    has_asked: bool,
    /// Lets a forgotten stack fall asleep.
    forgotten: Option<Task<()>>,
    signals: mpsc::UnboundedSender<Signal>,
    retry_shortcut: Option<Task<()>>,
    /// When something was copied last.
    last_copy: Option<Instant>,
    /// Waits for a moment to update in.
    quiet_update: Option<Task<()>>,
    /// Forgets what was behind the panel when it opened.
    behind: Option<Task<()>>,
    /// Works out its glass.
    lens: Option<Task<()>>,
    trim: Option<Task<()>>,
    _signals: Task<()>,
    _subscriptions: Vec<Subscription>,
    _panel: Vec<Subscription>,
}

type Signals = (mpsc::UnboundedSender<Signal>, mpsc::UnboundedReceiver<Signal>);

/// Everything prepared before the interface starts.
pub struct Start {
    pub model: Entity<Model>,
    pub instance: Instance,
    pub signals: Signals,
    /// What the user started the app for. Nothing when the system started it.
    pub order: Option<Order>,
    /// Whether this version has just taken the place of the one the user worked with.
    pub is_updated: bool,
}

/// Opens the windows and starts everything else.
pub fn start(start: Start, cx: &mut App) {
    let model = start.model.clone();
    let appearance = model.read(cx).settings().appearance.clone();
    theme::apply(&appearance, cx.window_appearance(), true, cx);
    follow_motion(appearance.animations, cx);
    cx.spawn(async move |cx: &mut AsyncApp| {
        let panel = match PanelWindow::new(&model, cx).await {
            Ok(panel) => panel,
            Err(error) => {
                log::error!("the panel could not be opened: {error:#}");
                cx.update(|cx| cx.quit());
                return;
            }
        };
        log::debug!("start: the panel is made");
        cx.update(|cx| {
            let shell = cx.new(|cx| Shell::new(model, start.signals, panel, cx));
            let quitting = shell.downgrade();
            cx.on_action(move |_: &main_menu::Quit, cx| {
                let shell = quitting.clone();
                // The window that got the keys is busy until then.
                cx.defer(move |cx| {
                    let _ = shell.update(cx, |shell, cx| shell.quit_with_keys(cx));
                });
            });
            shell.update(cx, |shell, cx| {
                shell.begin(cx);
                match start.order {
                    _ if start.is_updated => shell.show_update(cx),
                    Some(order) => shell.follow(order, cx),
                    None => shell.rehearse(cx),
                }
            });
            log::debug!("start: Copyard is ready");
            cx.set_global(Running(shell, start.instance));
        });
    })
    .detach();
}

/// Nothing moves if the user turned that off here or for the whole system. Reads the switch
/// of the system again, because it does not report changes everywhere.
fn follow_motion(animations: bool, cx: &mut App) {
    let preference = if animations { ReduceMotionPreference::System } else { ReduceMotionPreference::Reduce };
    set_reduce_motion_preference(preference, cx);
}

fn panel_options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            gpui::Point::default(),
            size(px(512.), px(744.)),
        ))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        // The panel is in motion before it is the active window.
        inactive_frame_interval: None,
        ..Default::default()
    }
}

impl Shell {
    /// Knows only what is going on in Copyard itself, until it begins.
    fn new(
        model: Entity<Model>,
        (signals, mut receiver): Signals,
        panel: PanelWindow,
        cx: &mut Context<Self>,
    ) -> Shell {
        let listener = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Some(signal) = receiver.next().await {
                if this.update(cx, |this, cx| this.on_signal(signal, cx)).is_err() {
                    break;
                }
            }
        });
        let island = island::start(&model, cx);
        let subscriptions = vec![
            cx.subscribe(&model, |this, _, change: &Change, cx| this.on_change(change, cx)),
            cx.subscribe(&model, |this, _, request: &Request, cx| this.on_request(request, cx)),
            cx.subscribe(&island, |this, _, request: &Request, cx| this.on_request(request, cx)),
            cx.observe_global::<Floating>(|this, cx| this.update_tray(cx)),
        ];
        let mut shell = Shell {
            open_shortcut: model.read(cx).settings().shortcuts.open_panel.clone(),
            model,
            applied: None,
            panel,
            island,
            hotkeys: None,
            tray: None,
            watcher: None,
            target: None,
            left: None,
            stolen: 0,
            regain: None,
            asked: None,
            pasting: 0,
            last_copy: None,
            quiet_update: None,
            behind: None,
            lens: None,
            pressing: 0,
            waiting: 0,
            by_hand: None,
            has_asked: false,
            forgotten: None,
            signals,
            retry_shortcut: None,
            trim: None,
            _signals: listener,
            _subscriptions: subscriptions,
            _panel: Vec::new(),
        };
        shell.follow_panel(cx);
        shell
    }

    /// Takes its place in the system.
    fn begin(&mut self, cx: &mut Context<Self>) {
        self.start_services(cx);
        self.take_over_settings(cx);
        self.model.update(cx, |model, cx| model.watch_settings_file(cx));
    }

    /// Begins with the settings of the user, which can also happen later when their file could
    /// not be read at first.
    fn take_over_settings(&mut self, cx: &mut Context<Self>) {
        self.applied = None;
        self.follow_autostart(cx);
        self.settings_changed(cx);
        self.welcome(cx);
        self.follow_installer(cx);
    }

    /// Does what the panel asks for, and reacts to it losing the focus and to the system
    /// changing between light and dark.
    fn follow_panel(&mut self, cx: &mut Context<Self>) {
        self._panel = vec![
            cx.subscribe(&self.panel.view, |this, _, request: &Request, cx| this.on_request(request, cx)),
            cx.subscribe(&self.panel.view, |this, _, _: &Moved, cx| this.place_panel(cx)),
        ];
        let this = cx.weak_entity();
        let _ = self.panel.handle.update(cx, |_, window, cx| {
            let shell = this.clone();
            self._panel.push(window.observe_window_appearance(move |_, cx| {
                let _ = shell.update(cx, |shell, cx| shell.apply_theme(cx));
            }));
            self._panel.push(cx.observe_window_activation(window, move |panel, window, cx| {
                if window.is_window_active() || !panel.is_open() {
                    return;
                }
                let shell = this.clone();
                cx.defer(move |cx| {
                    let _ = shell.update(cx, |shell, cx| shell.lost_keyboard(cx));
                });
            }));
        });
    }

    fn start_services(&mut self, cx: &mut Context<Self>) {
        foreground::follow();
        let signals = self.signals.clone();
        self.hotkeys = Hotkeys::new(move |slot| {
            let _ = signals.unbounded_send(Signal::Hotkey(slot, Instant::now()));
        })
        .inspect_err(|error| log::error!("no global shortcuts: {error}"))
        .ok();

        let signals = self.signals.clone();
        self.tray = Tray::new(self.tray_state(cx), move |event| {
            let _ = signals.unbounded_send(Signal::Tray(event));
        })
        .inspect_err(|error| log::error!("no tray icon: {error}"))
        .ok();

        // Copies go straight to the clip thread, so they are kept even while the interface
        // is busy.
        let model = self.model.read(cx);
        let worker: Worker = model.worker().clone();
        self.watcher = clipboard::Watcher::start(watch_options(model), move |event| match event {
            clipboard::Event::Copied(capture) => worker.capture(*capture),
            clipboard::Event::Private => worker.pass_by(None),
            clipboard::Event::TooLarge => worker.pass_by(Some(SkipReason::TooLarge)),
        })
        .inspect_err(|error| log::error!("the clipboard cannot be watched: {error}"))
        .ok();
    }

    fn welcome(&mut self, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        // Without their settings nobody can say that these users are new.
        if model.settings().general.welcomed || !model.knows_settings() {
            return;
        }
        if model.counts().all == 0 {
            welcome::greet(&shortcut_label(&self.open_shortcut), model.worker());
        }
        self.model.update(cx, |model, cx| {
            model.note_settings(|settings| settings.general.welcomed = true, cx);
        });
    }

    /// Takes over what the user chose in the installer.
    fn follow_installer(&mut self, cx: &mut Context<Self>) {
        if self.model.read(cx).knows_settings() && setup::take_wish_for_updates() {
            self.model.update(cx, |model, cx| {
                model.update_settings(
                    |settings| {
                        settings.general.check_for_updates = true;
                        settings.general.install_updates = true;
                    },
                    cx,
                );
            });
        }
    }

    // What happens

    fn on_signal(&mut self, signal: Signal, cx: &mut Context<Self>) {
        match signal {
            Signal::Hotkey(slot, at) => {
                self.asked = Some(at);
                self.shortcut_pressed(slot, cx);
                self.asked = None;
            }
            Signal::Tray(event) => match event {
                TrayEvent::Open => self.tray_clicked(false, cx),
                TrayEvent::OpenAgain => self.tray_clicked(true, cx),
                TrayEvent::Screenshot => self.screenshot_without_menu(cx),
                TrayEvent::ToggleStack => self.toggle_stack(cx),
                TrayEvent::TogglePause => self.toggle_pause(cx),
                TrayEvent::ClearScreen => floating::clear(cx),
                TrayEvent::Update => self.open_settings(SettingsPage::About, cx),
                TrayEvent::Settings => self.open_settings(SettingsPage::General, cx),
                TrayEvent::Quit => self.quit(cx),
            },
            Signal::Order(order) => self.follow(order, cx),
            Signal::Message(Message::Copy(clip)) => self.copy(vec![clip], Form::Original, cx),
            Signal::Message(Message::Add(clip)) => self.model.read(cx).worker().save(clip),
            Signal::Message(Message::Changed) => self.model.update(cx, |model, cx| model.look_again(cx)),
        }
    }

    fn shortcut_pressed(&mut self, slot: u32, cx: &mut Context<Self>) {
        match Slot::from_number(slot) {
            Some(Slot::OpenPanel) => self.toggle_panel(cx),
            Some(Slot::OpenOther) => {
                let usual = self.model.read(cx).settings().panel.view;
                self.open_panel(Some(usual.other()), cx);
            }
            Some(Slot::ToggleStack) => self.toggle_stack(cx),
            Some(Slot::PastePlain) => self.paste_newest_plain(cx),
            Some(Slot::PauseCapture) => self.toggle_pause(cx),
            Some(Slot::Screenshot) => self.screenshot(Purpose::Picture, cx),
            Some(Slot::ReadScreen) => self.screenshot(Purpose::Words, cx),
            Some(Slot::PasteStack) => self.paste_from_stack(cx),
            None => {}
        }
    }

    /// Goes on where the user pressed "Update now".
    fn show_update(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.note_arrived(cx));
        self.open_settings(SettingsPage::About, cx);
    }

    /// Does what a word on the command line asks for.
    fn follow(&mut self, order: Order, cx: &mut Context<Self>) {
        match order {
            Order::Open => self.open_panel(None, cx),
            Order::Hybrid => self.open_panel(Some(PanelView::Hybrid), cx),
            Order::Compact => self.open_panel(Some(PanelView::Compact), cx),
            Order::Toggle => self.toggle_panel(cx),
            Order::Close => self.dismiss_panel(cx),
            Order::Stack => self.toggle_stack(cx),
            Order::PastePlain => self.paste_newest_plain(cx),
            Order::Pause => self.toggle_pause(cx),
            Order::Screenshot => self.screenshot(Purpose::Picture, cx),
            Order::ReadScreen => self.screenshot(Purpose::Words, cx),
            Order::Settings => self.open_settings(SettingsPage::General, cx),
            Order::Guide => self.open_settings(SettingsPage::Guide, cx),
            Order::Quit => self.quit(cx),
        }
    }

    fn on_change(&mut self, change: &Change, cx: &mut Context<Self>) {
        if matches!(change, Change::Copied { .. }) {
            self.last_copy = Some(Instant::now());
        }
        match change {
            Change::Settings => self.settings_changed(cx),
            Change::SettingsRead => self.take_over_settings(cx),
            Change::Shortcuts => self.register_shortcuts(false, cx),
            Change::Stack => {
                self.hold_paste_keys(cx);
                self.watch_stack(cx);
                self.update_tray(cx);
            }
            Change::Update => {
                self.update_tray(cx);
                self.update_when_quiet(cx);
            }
            Change::Copied { row, new: true }
                if row.kind == Kind::Image && self.model.read(cx).settings().capture.image_text =>
            {
                self.read_image(row.id, cx);
            }
            // The open panel says it itself.
            Change::Problem(text) if !self.panel.is_open(cx) => {
                self.island.update(cx, |island, cx| island.tell(text, cx));
            }
            _ => {}
        }
    }

    fn on_request(&mut self, request: &Request, cx: &mut Context<Self>) {
        match request.clone() {
            Request::Paste(clips, form) => self.paste(clips, form, cx),
            Request::Copy(clips, form) => self.copy(clips, form, cx),
            Request::CopyText(text) => self.write(vec![Payload::text(&text)], cx),
            Request::PasteText(clip, text) => self.paste_from(&[clip], vec![Payload::text(&text)], cx),
            Request::Type(clip) => self.type_out(clip, cx),
            Request::PasteStack(stack) => self.paste_one_by_one(stack, cx),
            Request::CopyPicture(png) => self.write(vec![Payload::new(Format::Png, png)], cx),
            Request::KeepOnScreen(clip) => {
                self.close_panel(cx);
                floating::keep_clip(clip, &self.model, cx);
            }
            Request::DragOut(clips) => self.drag_out(clips, cx),
            Request::Open => self.open_panel(None, cx),
            Request::OpenAs(view) => self.open_panel(Some(view), cx),
            Request::Find(words) => self.open_panel_with(None, words, cx),
            Request::Settings(page) => self.open_settings(page, cx),
            Request::Screenshot(purpose) => self.screenshot(purpose, cx),
            Request::Close => self.dismiss_panel(cx),
            Request::Quit => self.quit(cx),
        }
        if self.panel.native.is_some() && self.was_clicked_away(request, cx) {
            cx.spawn(async move |_, _| {
                if let Some(place) = pointer() {
                    take_second_click(place);
                }
            })
            .detach();
        }
    }

    /// Whether the user has clicked on something that is gone now. When it was half a double
    /// click, the other half must not land in what is there instead.
    fn was_clicked_away(&self, request: &Request, cx: &mut App) -> bool {
        match request {
            // The panel gave way to the app behind it. After `Close` nothing is taken, because a
            // click beside the panel is meant for that app.
            Request::Paste(..) | Request::PasteText(..) | Request::PasteStack(_) | Request::Type(_) => {
                !self.panel.is_open(cx) && !self.panel.is_used_with_keys(cx)
            }
            // The island gave way to the panel, which closes after a click beside it. So does the
            // panel when it opens over a button of another window.
            Request::Open | Request::OpenAs(_) | Request::Find(_) => self.panel.is_open(cx),
            _ => false,
        }
    }

    // The panel

    fn toggle_panel(&mut self, cx: &mut Context<Self>) {
        if !self.panel.is_open(cx) {
            self.open_panel(None, cx);
        } else if self.panel.is_aside(cx) {
            self.return_to_panel(cx);
        } else {
            self.dismiss_panel(cx);
        }
    }

    /// The icon reports a click when the mouse button comes up, but the panel lost the focus
    /// when it went down. So a panel that was left just now was open, and the click closes it.
    /// Only the second half of a double click opens it again: the first half had opened it.
    fn tray_clicked(&mut self, again: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let was_open = self.left.take().is_some_and(|left| now.duration_since(left) < CLICK);
        if was_open == again {
            self.toggle_panel(cx);
        } else if was_open {
            self.close_panel(cx);
        }
    }

    /// Mostly the user went on in another window. But when a program stole the keyboard with a window
    /// that nobody can see, the user is still busy with the panel.
    fn lost_keyboard(&mut self, cx: &mut Context<Self>) {
        let Some(native) = self.panel.native else { return self.leave_panel(cx) };
        if native.is_interrupted() {
            return self.wait_for_keys(cx);
        }
        if self.stolen >= PATIENCE || !foreground::is_stolen() {
            return self.leave_panel(cx);
        }
        self.stolen += 1;
        self.regain = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(APPEARING).await;
            if foreground::is_stolen() {
                log::info!("the keyboard was stolen, and the panel takes it back");
                return native.show(true);
            }
            let _ = this.update(cx, |this, cx| {
                if this.panel.is_open(cx) && this.panel.is_without_keys(cx) {
                    this.leave_panel(cx);
                }
            });
        }));
    }

    /// While a shortcut is held, the panel gets no keys. Afterwards it has them again, unless the
    /// shortcut led the user somewhere else.
    fn wait_for_keys(&mut self, cx: &mut Context<Self>) {
        self.regain = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(HELD).await;
            let _ = this.update(cx, |this, cx| {
                if this.panel.is_open(cx) && this.panel.is_without_keys(cx) {
                    this.lost_keyboard(cx);
                }
            });
        }));
    }

    /// The user went on in another window.
    fn leave_panel(&mut self, cx: &mut Context<Self>) {
        self.left = Some(cx.background_executor().now());
        if self.panel.view.read(cx).keeps_open() {
            self.find_target(cx);
        } else {
            self.close_panel(cx);
        }
    }

    /// Lets the user go on in the panel, which was kept open.
    fn return_to_panel(&mut self, cx: &mut Context<Self>) {
        self.find_target(cx);
        if let Some(native) = self.panel.native {
            cx.spawn(async move |_, _| native.show(true)).detach();
        }
    }

    /// Opens the panel, in the usual view unless another one is given.
    fn open_panel(&mut self, view: Option<PanelView>, cx: &mut Context<Self>) {
        self.open_panel_with(view, SharedString::default(), cx);
    }

    /// The same with `words` in the search.
    fn open_panel_with(&mut self, view: Option<PanelView>, words: SharedString, cx: &mut Context<Self>) {
        // A clip would go into an app that nobody can see behind the frozen screens.
        if crate::shot::is_open(cx) {
            return;
        }
        if !self.panel.exists(cx) {
            return self.renew_panel(view, words, cx);
        }
        let asked = self.asked.unwrap_or_else(Instant::now);
        self.trim = None;
        self.regain = None;
        self.stolen = 0;
        self.find_target(cx);
        let app = self.target.as_ref().and_then(Target::app);
        let front = app.and_then(|app| self.model.read(cx).app_by_key(&app.key)).map(|app| app.id);
        let screen = pointer_screen();
        let frame = self.panel.handle.update(cx, |panel, window, cx| {
            panel.open(Opening { screen: screen.as_ref(), view, front, words }, window, cx);
            panel.frame()
        });
        let Some(native) = self.panel.native else { return };
        let ready = asked.elapsed();
        let frame = frame.ok().flatten();
        // Nobody sees the window yet, so what is there now is what will be behind it. That takes as long as
        // drawing the panel, so both happen at once.
        let place = frame.filter(|_| self.bends_light(cx) && !native.is_visible());
        let behind =
            place.map(|place| (place, cx.background_spawn(async move { screen::capture_area(place) })));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Some(frame) = frame {
                native.place(frame);
            }
            // The first picture is complete before anyone sees the window.
            native.draw();
            let drawn = asked.elapsed();
            let behind = match behind {
                Some((place, pixels)) => Some((place, pixels.await)),
                None => None,
            };
            native.show(true);
            let shown = asked.elapsed();
            log::debug!("panel: ready after {ready:.1?}, drawn after {drawn:.1?}, shown after {shown:.1?}");
            let _ = this.update(cx, |this, cx| {
                this.model.update(cx, |model, cx| model.note_opening(shown, cx));
                if let Some((place, pixels)) = behind {
                    this.look_behind(pixels.ok(), place, cx);
                    this.behind = Some(this.forget_behind(cx));
                }
            });
        })
        .detach();
    }

    /// Whether the panel shows what is behind it through a lens. The glass of macOS does that itself.
    fn bends_light(&self, cx: &App) -> bool {
        let appearance = &self.model.read(cx).settings().appearance;
        cfg!(windows) && appearance.liquid && self.panel.view.read(cx).panes().has_glass()
    }

    /// Works out the glass for what is behind the panel. Until that is ready, the glass of the system shows.
    fn look_behind(&mut self, pixels: Option<Vec<u8>>, frame: Frame, cx: &mut Context<Self>) {
        let panes = self.panel.view.read(cx).panes().clone();
        let Some(backdrop) = pixels.and_then(|pixels| Backdrop::new(frame, pixels)) else {
            self.lens = None;
            return panes.set_lens(None, cx);
        };
        let scale = self.panel.handle.update(cx, |_, window, _| window.scale_factor()).unwrap_or(1.);
        self.lens = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let lens = cx.background_spawn(async move { Lens::new(backdrop, scale) }).await;
            let _ = this.update(cx, |this, cx| {
                if this.panel.is_open(cx) {
                    panes.set_lens(Some(lens), cx);
                    this.panel.view.update(cx, |_, cx| cx.notify());
                }
            });
        }));
    }

    /// The picture behind the panel is from the moment it opened. Someone who leaves the panel open wants
    /// to see what happens behind it, which the glass of the system shows at no cost.
    fn forget_behind(&self, cx: &mut Context<Self>) -> Task<()> {
        const LONG: Duration = Duration::from_secs(20);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(LONG).await;
            let _ = this.update(cx, |this, cx| {
                this.look_behind(None, Frame::default(), cx);
                this.panel.view.update(cx, |_, cx| cx.notify());
            });
        })
    }

    /// Makes the window of the panel again before it opens.
    fn renew_panel(&mut self, view: Option<PanelView>, words: SharedString, cx: &mut Context<Self>) {
        log::warn!("the window of the panel was gone");
        let model = self.model.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let panel = match PanelWindow::new(&model, cx).await {
                Ok(panel) => panel,
                Err(error) => return log::error!("the panel could not be opened: {error:#}"),
            };
            let _ = this.update(cx, |this, cx| {
                // The shortcut was pressed twice.
                if this.panel.exists(cx) {
                    let _ = panel.handle.update(cx, |_, window, _| window.remove_window());
                    return;
                }
                this.panel = panel;
                this.follow_panel(cx);
                // It gets its glass, and says when another app has the shortcut.
                this.apply_theme(cx);
                this.register_shortcuts(false, cx);
                this.open_panel_with(view, words, cx);
            });
        })
        .detach();
    }

    /// Opens the panel once without showing it. Fonts, icons and pictures are loaded then, so
    /// the first real opening is as fast as all others.
    fn rehearse(&mut self, cx: &mut Context<Self>) {
        let Some(native) = self.panel.native else { return };
        // Not right away. The open panel shows messages itself, and there nobody would see what
        // went wrong at the start.
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let screen = pointer_screen();
            let opened = this.update(cx, |this, cx| {
                // The user may have been faster.
                if this.panel.is_open(cx) {
                    return None;
                }
                let opened = this.panel.handle.update(cx, |panel, window, cx| {
                    panel.open(Opening { screen: screen.as_ref(), ..Default::default() }, window, cx);
                    panel.frame()
                });
                Some(opened.ok().flatten())
            });
            let Ok(Some(frame)) = opened else { return };
            if let Some(frame) = frame {
                native.place(frame);
            }
            native.draw();
            let _ = this.update(cx, |this, cx| {
                if !native.is_visible() {
                    this.close_panel(cx);
                }
            });
        })
        .detach();
    }

    fn place_panel(&mut self, cx: &mut Context<Self>) {
        let frame = self.panel.view.read(cx).frame();
        if let (Some(native), Some(frame)) = (self.panel.native, frame) {
            // Something else is behind it now. Until that is seen, the glass only blurs.
            if native.frame() != frame && self.behind.is_some() {
                self.look_behind(None, frame, cx);
            }
            // The window answers with messages of its own, which must not arrive while the
            // interface is in the middle of an update.
            cx.spawn(async move |_, _| native.place(frame)).detach();
        }
    }

    /// Closes the panel for someone who goes on without it.
    fn dismiss_panel(&mut self, cx: &mut Context<Self>) {
        self.close_panel(cx);
        // Whoever opened Copyard like any other app, in the Finder, brought it to the front.
        cx.spawn(async |_, _: &mut AsyncApp| foreground::step_back()).detach();
    }

    fn close_panel(&mut self, cx: &mut Context<Self>) {
        // It may open from somewhere else the next time.
        self.target = None;
        self.regain = None;
        if !self.panel.is_open(cx) {
            return;
        }
        self.behind = None;
        self.lens = None;
        self.panel.view.update(cx, |panel, cx| {
            panel.panes().clone().set_lens(None, cx);
            panel.closed(cx);
        });
        let native = self.panel.native;
        self.trim = Some(cx.spawn(async move |_, cx: &mut AsyncApp| {
            if let Some(native) = native {
                native.hide();
            }
            // Opening again soon stays instant. After a while the memory is worth more.
            cx.background_executor().timer(Duration::from_secs(3)).await;
            cx.background_spawn(async { memory::trim() }).await;
        }));
    }

    // Pasting

    /// Remembers the app the user comes from. There is none while a window of Copyard is in
    /// front, unless that is the open panel, which was opened from one.
    fn find_target(&mut self, cx: &App) {
        let before = self.target.take().filter(|_| self.panel.is_open(cx));
        self.target = Target::current().or(before);
    }

    fn paste(&mut self, clips: Vec<ClipId>, form: Form, cx: &mut Context<Self>) {
        if let Some(payloads) = self.payloads(&clips, form, cx) {
            self.paste_from(&clips, payloads, cx);
        }
    }

    /// Pastes what was taken from these clips into the app the user came from.
    fn paste_from(&mut self, clips: &[ClipId], payloads: Vec<Payload>, cx: &mut Context<Self>) {
        self.paste_to(self.came_from(cx), clips, payloads, cx);
    }

    /// Where the user was before they came to the panel.
    fn came_from(&self, cx: &App) -> Option<Target> {
        let known = self.target.as_ref();
        match &self.panel.native {
            // The user may have been in other windows since the panel opened.
            Some(native) if self.panel.view.read(cx).keeps_open() => Target::behind(native, known),
            _ => known.cloned(),
        }
    }

    /// Pastes into this app, or only copies when that is wanted.
    fn paste_to(
        &mut self,
        target: Option<Target>,
        clips: &[ClipId],
        payloads: Vec<Payload>,
        cx: &mut Context<Self>,
    ) {
        let directly = self.model.read(cx).settings().panel.paste_directly;
        let target = target.filter(|_| directly);
        if !self.panel.view.read(cx).keeps_open() {
            self.close_panel(cx);
        }
        self.mark_used(clips, cx);
        self.note_pastes(clips, target.as_ref(), cx);
        self.give(
            Paste { payloads: Some(payloads), target, presses_paste: true, then: None, before: None },
            cx,
        );
    }

    fn note_pastes(&self, clips: &[ClipId], into: Option<&Target>, cx: &App) {
        if let Some(app) = into.and_then(Target::app) {
            self.model.read(cx).note_pastes(clips, app);
        }
    }

    /// Fills the clipboard and presses paste in the app the user came from. While a stack is
    /// waiting, Copyard would catch the keys it presses itself, so it lets go of them for that
    /// moment. Not earlier: what the user presses meanwhile would paste the wrong thing.
    fn give(&mut self, paste: Paste, cx: &mut Context<Self>) {
        let Paste { payloads, target, presses_paste, then, before } = paste;
        self.pasting += 1;
        let pastes = target.is_some();
        let written = payloads.map(|payloads| {
            cx.background_spawn(async move {
                clipboard::write(&payloads)?;
                if pastes {
                    clipboard::wait_for_readers();
                }
                Ok(())
            })
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut result = match written {
                Some(written) => written.await,
                None => Ok(()),
            };
            if let Some(target) = target.clone().filter(|_| result.is_ok()) {
                let _ = this.update(cx, |this, cx| {
                    this.pressing += 1;
                    this.hold_paste_keys(cx);
                });
                let pressed = cx.background_spawn(async move {
                    if presses_paste {
                        paste::paste_into(&target)?;
                    }
                    then.map_or(Ok(()), |key| paste::press(&target, key))
                });
                result = pressed.await;
                let _ = this.update(cx, |this, cx| {
                    this.pressing -= 1;
                    this.hold_paste_keys(cx);
                });
            }
            let _ = this.update(cx, |this, cx| match result {
                Err(Error::TargetElevated) => this.leave_to_user(target, presses_paste, cx),
                result => this.given(result, before, cx),
            });
        })
        .detach();
    }

    /// Windows keeps the key presses of Copyard away from a program that runs as administrator.
    /// The clip is on the clipboard and counts as pasted. The user only has to press the paste
    /// keys, so a waiting stack leaves them alone for a few seconds, or until another window is
    /// in front.
    fn leave_to_user(&mut self, target: Option<Target>, presses_paste: bool, cx: &mut Context<Self>) {
        self.pasting -= 1;
        self.waiting = 0;
        if !presses_paste {
            // An empty cell. The stack goes on after it.
            return self.tell(Error::TargetElevated.to_string(), cx);
        }
        self.by_hand = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let clock = cx.background_executor().clone();
            let end = clock.now() + BY_HAND;
            while clock.now() < end && target.is_some() && Target::current() == target {
                clock.timer(Duration::from_millis(100)).await;
            }
            let _ = this.update(cx, |this, cx| {
                this.by_hand = None;
                this.hold_paste_keys(cx);
            });
        }));
        self.hold_paste_keys(cx);
        let keys = shortcut_label(PASTE_KEYS);
        self.tell(t!("This window runs as administrator. Press {keys} to paste.", keys), cx);
    }

    fn given(&mut self, result: copyard_platform::Result<()>, before: Option<Stack>, cx: &mut Context<Self>) {
        self.pasting -= 1;
        if let Err(error) = result {
            self.waiting = 0;
            if before.is_some() {
                self.model.update(cx, |model, cx| model.set_stack(before, cx));
            }
            return match error {
                Error::PermissionMissing => self.ask_for_permission(cx),
                error => self.tell(error.to_string(), cx),
            };
        }
        if self.pasting == 0 && self.waiting > 0 {
            self.waiting -= 1;
            self.paste_from_stack(cx);
        }
    }

    /// macOS lets an app press keys only after the user has allowed it. It asks with a window
    /// that leads to its settings, which would be a nuisance at every paste.
    fn ask_for_permission(&mut self, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.has_asked, true) {
            paste::request_permission();
        }
        let place = t!("System Settings, under Privacy & Security, {page}", page = paste::permission_page());
        // The clip is on the clipboard already, but a waiting stack keeps the paste keys.
        let text = if self.holds_paste_keys(cx) {
            t!("Copyard can only paste once you allow it in {place}", place)
        } else {
            let keys = shortcut_label(PASTE_KEYS);
            t!("Press {keys} to paste. Copyard does it for you once you allow it in {place}", keys, place,)
        };
        self.tell(text, cx);
    }

    fn copy(&mut self, clips: Vec<ClipId>, form: Form, cx: &mut Context<Self>) {
        let Some(payloads) = self.payloads(&clips, form, cx) else { return };
        self.mark_used(&clips, cx);
        self.write(payloads, cx);
        self.model.update(cx, |model, cx| {
            if model.stack().is_some_and(Stack::is_collecting) {
                clips.iter().for_each(|clip| model.take_on_stack(Some(*clip), cx));
            } else if let [clip] = clips.as_slice() {
                model.take_on_stack(Some(*clip), cx);
            }
        });
    }

    fn mark_used(&mut self, clips: &[ClipId], cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            // The first one ends up on top.
            clips.iter().rev().for_each(|clip| model.touch(*clip, cx));
        });
    }

    fn payloads(&mut self, clips: &[ClipId], form: Form, cx: &mut Context<Self>) -> Option<Vec<Payload>> {
        content::payloads(clips, form, self.model.read(cx))
            .map_err(|error| self.tell(error.to_string(), cx))
            .ok()
    }

    /// Only fills the clipboard. A waiting stack lets the user paste this first.
    fn write(&mut self, payloads: Vec<Payload>, cx: &mut Context<Self>) {
        let payloads = Some(payloads);
        self.give(Paste { payloads, target: None, presses_paste: false, then: None, before: None }, cx);
        self.model.update(cx, |model, cx| model.take_on_stack(None, cx));
    }

    /// Lets the user drop clips on another program. The panel steps aside meanwhile, because it
    /// may cover the very place they are for.
    fn drag_out(&mut self, clips: Vec<ClipId>, cx: &mut Context<Self>) {
        let goods = match carry::goods(&clips, self.model.read(cx)) {
            Ok(goods) => goods,
            Err(error) => return self.tell(error.to_string(), cx),
        };
        let scale = pointer_screen().map_or(1., |screen| screen.scale);
        let label = carry::label(&clips, scale, &self.model.clone(), cx);
        let (Some(native), Some(label)) = (self.panel.native, label) else { return };
        let stays = self.panel.view.read(cx).keeps_open();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let place = native.frame();
            if !stays {
                // Hiding it would give the keyboard to another window in the middle of the drag.
                native.place(Frame { x: FAR_AWAY, ..place });
            }
            let payloads = goods.payloads.clone();
            let landing = drag::carry(goods, &label);
            native.let_go_of_mouse();
            let comes_back = this.update(cx, |this, cx| this.landed(landing, &clips, payloads, cx));
            if !stays && comes_back.unwrap_or(false) {
                native.place(place);
            }
        })
        .detach();
    }

    /// Returns whether the panel is still needed, because the clips went nowhere.
    fn landed(
        &mut self,
        landing: copyard_platform::Result<Landing>,
        clips: &[ClipId],
        payloads: Vec<Payload>,
        cx: &mut Context<Self>,
    ) -> bool {
        let refused_by = match landing {
            Ok(Landing::Nowhere) => return true,
            Err(error) => {
                self.tell(error.to_string(), cx);
                return true;
            }
            Ok(Landing::Refused(_)) if payloads.is_empty() => {
                self.tell(t!("This window takes only one picture at a time"), cx);
                return true;
            }
            Ok(Landing::Refused(target)) => Some(target),
            Ok(Landing::Taken(target)) => {
                self.note_pastes(clips, target.as_ref(), cx);
                None
            }
        };
        if !self.panel.view.read(cx).keeps_open() {
            self.close_panel(cx);
        }
        self.mark_used(clips, cx);
        if let Some(target) = refused_by {
            // It takes nothing that is dropped, but like every window it knows how to paste.
            self.note_pastes(clips, Some(&target), cx);
            let (payloads, target) = (Some(payloads), Some(target));
            self.give(Paste { payloads, target, presses_paste: true, then: None, before: None }, cx);
        }
        false
    }

    /// Types a clip into the app the user came from. The clipboard stays as it is.
    fn type_out(&mut self, clip: ClipId, cx: &mut Context<Self>) {
        let text = match content::text(&[clip], self.model.read(cx)) {
            Ok(text) => text,
            Err(error) => return self.tell(error.to_string(), cx),
        };
        let Some(target) = self.came_from(cx) else {
            return self.tell(t!("There is no window to type into"), cx);
        };
        if !self.panel.view.read(cx).keeps_open() {
            self.close_panel(cx);
        }
        self.mark_used(&[clip], cx);
        self.note_pastes(&[clip], Some(&target), cx);
        if text.len() > LONG_TO_TYPE {
            self.tell(t!("Typing it out. Esc stops it."), cx);
        }
        let typed = cx.background_spawn(async move { typing::type_into(&target, &text) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Err(error) = typed.await {
                let _ = this.update(cx, |this, cx| this.tell(error.to_string(), cx));
            }
        })
        .detach();
    }

    /// Pastes what was copied last, without its formatting.
    fn paste_newest_plain(&mut self, cx: &mut Context<Self>) {
        if crate::shot::is_open(cx) {
            return;
        }
        let target = Target::current().or_else(|| self.came_from(cx));
        let copied = cx.background_spawn(async { clipboard::plain_text() });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let copied = copied.await;
            let _ = this.update(cx, |this, cx| match copied {
                Ok(copied) => {
                    if let Some((clip, payloads)) = this.newest_plain(copied, cx) {
                        this.paste_to(target, clip.as_slice(), payloads, cx);
                    }
                }
                Err(error) => this.tell(error.to_string(), cx),
            });
        })
        .detach();
    }

    /// The text that was copied last, and the clip it is in. The clipboard knows better than the
    /// history, which may not have that text yet or must not keep it.
    fn newest_plain(
        &mut self,
        copied: Option<Vec<Payload>>,
        cx: &mut Context<Self>,
    ) -> Option<(Option<ClipId>, Vec<Payload>)> {
        let newest = self.model.update(cx, |model, cx| model.page(&Query::default(), 0, 1, cx));
        let clip = newest.rows.first().map(|row| row.id);
        let Some(copied) = copied else {
            return Some((clip, self.payloads(&[clip?], Form::Plain, cx)?));
        };
        let is_copied = |clip: &ClipId| {
            let plain = content::payloads(&[*clip], Form::Plain, self.model.read(cx));
            plain.is_ok_and(|plain| copied.starts_with(&plain))
        };
        Some((clip.filter(is_copied), copied))
    }

    // The stack

    fn toggle_stack(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.toggle_stack(cx));
    }

    fn paste_one_by_one(&mut self, stack: Stack, cx: &mut Context<Self>) {
        if !self.panel.view.read(cx).keeps_open() {
            self.close_panel(cx);
        }
        self.model.update(cx, |model, cx| model.set_stack(Some(stack), cx));
    }

    /// While something is waiting, the ordinary paste keys paste the next one.
    fn hold_paste_keys(&mut self, cx: &App) {
        let keys = if self.holds_paste_keys(cx) { PASTE_KEYS.replace('-', "+") } else { String::new() };
        if let Err(error) = self.set_hotkey(Slot::PasteStack, &keys) {
            log::warn!("the paste keys could not be taken over: {error}");
        }
    }

    fn holds_paste_keys(&self, cx: &App) -> bool {
        let model = self.model.read(cx);
        let waits = model.stack_in_use().is_some_and(|stack| stack.left() > 0);
        waits && self.pressing == 0 && self.by_hand.is_none() && !model.shortcuts_released()
    }

    /// Nobody should wonder a day later why the paste keys do not paste what was just copied.
    fn watch_stack(&mut self, cx: &mut Context<Self>) {
        let in_use = self.model.read(cx).stack_in_use().is_some();
        self.forgotten = in_use.then(|| {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(FORGOTTEN).await;
                let _ = this.update(cx, |this, cx| {
                    this.model.update(cx, |model, cx| {
                        model.with_stack(|stack| stack.set_sleeping(true), cx);
                    });
                });
            })
        });
    }

    fn paste_from_stack(&mut self, cx: &mut Context<Self>) {
        if self.pasting > 0 {
            // The app in front is slower than the user. This one is pasted right after.
            self.waiting += 1;
            return;
        }
        let Some(target) = Target::current() else { return paste_into_own_window(cx) };
        let before = self.model.read(cx).stack().cloned();
        let Some((entry, then)) = self.next_that_is_there(cx) else { return };
        let payloads = match &entry {
            Entry::Clip(clip) => match self.payloads(&[*clip], Form::Original, cx) {
                Some(payloads) => Some(payloads),
                None => return,
            },
            Entry::Part(_, part) => (!part.is_empty()).then(|| vec![Payload::text(part)]),
            Entry::Fresh(_) => None,
        };
        let presses_paste = !matches!(&entry, Entry::Part(_, part) if part.is_empty());
        let is_first_part = before.as_ref().is_some_and(|stack| !stack.has_begun());
        match entry {
            Entry::Part(..) if !is_first_part => {}
            Entry::Clip(clip) | Entry::Part(clip, _) | Entry::Fresh(Some(clip)) => {
                self.note_pastes(&[clip], Some(&target), cx);
            }
            Entry::Fresh(None) => {}
        }
        let then = match then {
            Then::Nothing => None,
            Then::Tab => Some(Key::Tab),
            Then::Enter => Some(Key::Enter),
        };
        self.give(Paste { payloads, target: Some(target), presses_paste, then, before }, cx);
    }

    /// The next one of the stack. Leaves out clips that were deleted meanwhile.
    fn next_that_is_there(&mut self, cx: &mut Context<Self>) -> Option<(Entry, Then)> {
        self.model.update(cx, |model, cx| {
            loop {
                let next = model.next_in_stack(cx)?;
                match next.0 {
                    Entry::Clip(clip) if model.detail(clip).is_none() => {}
                    _ => return Some(next),
                }
            }
        })
    }

    // Settings

    fn settings_changed(&mut self, cx: &mut Context<Self>) {
        self.apply_theme(cx);
        let settings = self.model.read(cx).settings().clone();
        let is_other = |before: &Settings| before.general.language != settings.general.language;
        if self.applied.as_ref().is_none_or(is_other)
            && lang::choose(&settings.general.language, &language::preferred())
        {
            if cfg!(target_os = "macos") {
                main_menu::set_up(cx);
            }
            // The lists keep the words around their clips.
            self.model.update(cx, |_, cx| cx.emit(Change::Clips));
            cx.refresh_windows();
        }
        if let Some(watcher) = &self.watcher {
            watcher.set_options(watch_options(self.model.read(cx)));
        }
        follow_motion(settings.appearance.animations, cx);
        let before = self.applied.replace(settings.clone());
        let (launch, shortcuts) = (settings.general.launch_at_login, &settings.shortcuts);
        if before.as_ref().is_some_and(|before| before.general.launch_at_login != launch)
            && let Err(error) = autostart::set_enabled(launch)
        {
            self.tell(t!("Starting with the system could not be changed: {error}", error), cx);
        }
        let hidden = settings.panel.hidden_in_captures;
        if before.as_ref().map_or(hidden, |before| before.panel.hidden_in_captures != hidden) {
            self.hide_in_captures(hidden, cx);
        }
        if before.as_ref().is_none_or(|before| before.shortcuts != *shortcuts) {
            self.register_shortcuts(before.is_none(), cx);
        }
        self.update_tray(cx);
        if before.is_none_or(|before| before.general.install_updates != settings.general.install_updates) {
            self.update_when_quiet(cx);
        }
    }

    /// Puts a newer version in place, if the user wants that, as soon as nobody uses Copyard.
    fn update_when_quiet(&mut self, cx: &mut Context<Self>) {
        self.quiet_update = self.model.read(cx).has_update_to_install().then(|| {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                loop {
                    cx.background_executor().timer(QUIET).await;
                    let is_over = this.update(cx, |this, cx| {
                        let is_quiet = this.is_quiet(cx);
                        if is_quiet {
                            this.model.update(cx, |model, cx| model.install_update_unseen(cx));
                        }
                        is_quiet
                    });
                    if !matches!(is_over, Ok(false)) {
                        break;
                    }
                }
            })
        });
    }

    /// Whether nobody would notice that Copyard is gone for a moment.
    fn is_quiet(&self, cx: &App) -> bool {
        let is_copying = self.last_copy.is_some_and(|at| at.elapsed() < QUIET);
        !(is_copying
            || self.pasting > 0
            || self.panel.is_open(cx)
            || crate::shot::is_open(cx)
            || floating::count(cx) > 0
            || self.model.read(cx).stack_in_use().is_some()
            || cx.active_window().is_some())
    }

    /// Every window that shows clips. New ones look into the settings themselves.
    fn hide_in_captures(&mut self, on: bool, cx: &mut Context<Self>) {
        let mut windows = floating::windows(cx);
        windows.extend(self.panel.native);
        windows.extend(self.island.read(cx).native());
        cx.spawn(async move |_, _| windows.iter().for_each(|window| window.hide_in_captures(on))).detach();
    }

    /// Takes every shortcut of the settings, or lets go of all while the user chooses one. The
    /// settings show which ones do not work, so only the first time needs a message.
    fn register_shortcuts(&mut self, first: bool, cx: &mut Context<Self>) {
        let model = self.model.read(cx);
        let shortcuts = model.settings().shortcuts.clone();
        if model.shortcuts_released() {
            self.retry_shortcut = None;
            for slot in Slot::ALL {
                // Letting go of a shortcut cannot go wrong in a way that matters here.
                let _ = self.set_hotkey(slot, "");
            }
            return;
        }
        let others = [
            (Slot::OpenOther, &shortcuts.open_other),
            (Slot::ToggleStack, &shortcuts.toggle_stack),
            (Slot::PastePlain, &shortcuts.paste_plain),
            (Slot::PauseCapture, &shortcuts.pause_capture),
            (Slot::Screenshot, &shortcuts.screenshot),
            (Slot::ReadScreen, &shortcuts.read_screen),
        ];
        let is_offered = |slot: Slot| match slot {
            Slot::Screenshot => Purpose::Picture.is_available(),
            Slot::ReadScreen => Purpose::Words.is_available(),
            _ => true,
        };
        for (slot, keys) in others.into_iter().filter(|(slot, _)| is_offered(*slot)) {
            let problem = self.set_hotkey(slot, keys).err().map(|error| error.to_string());
            if let Some(problem) = &problem {
                let message = format!("{}: {problem}", shortcut_label(keys));
                if first { self.tell(message, cx) } else { log::warn!("{message}") }
            }
            self.note_shortcut(keys, problem, cx);
        }
        self.set_open_shortcut(first, cx);
        self.hold_paste_keys(cx);
        self.update_tray(cx);
    }

    /// Lets the settings say why a shortcut does not work.
    fn note_shortcut(&mut self, keys: &str, problem: Option<String>, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.set_shortcut_problem(keys, problem.map(Into::into), cx));
    }

    /// The system can turn the start with it off as well, so the setting follows what is true.
    fn follow_autostart(&mut self, cx: &mut Context<Self>) {
        let enabled = autostart::is_enabled();
        self.model.update(cx, |model, cx| {
            model.note_settings(|settings| settings.general.launch_at_login = enabled, cx);
        });
    }

    fn apply_theme(&mut self, cx: &mut Context<Self>) {
        let appearance = self.model.read(cx).settings().appearance.clone();
        let panes = self.panel.view.read(cx).panes().clone();
        let is_other = panes.has_glass() && !panes.has_glass_like(appearance.liquid);
        if appearance.glass != panes.has_glass() || is_other {
            // Two of them in one window would lie on top of each other.
            panes.set_glass(None);
            let native = self.panel.native.as_ref().filter(|_| appearance.glass);
            panes.set_glass(native.and_then(|native| Glass::new(native, appearance.liquid)));
        }
        theme::apply(&appearance, cx.window_appearance(), panes.has_glass(), cx);
    }

    fn set_hotkey(&self, slot: Slot, keys: &str) -> Result<(), HotkeyError> {
        let Some(hotkeys) = &self.hotkeys else { return Ok(()) };
        let shortcut = match keys.trim() {
            "" => None,
            keys => match keys.parse::<Shortcut>() {
                Ok(shortcut) => Some(shortcut),
                Err(error) => {
                    log::warn!("{error}");
                    None
                }
            },
        };
        hotkeys.set(slot as u32, shortcut)
    }

    /// Registers the shortcut for the panel. When another app has it, a similar one works
    /// until the chosen one is free. With `tells` the user hears of both.
    fn set_open_shortcut(&mut self, tells: bool, cx: &mut Context<Self>) {
        let wanted = self.model.read(cx).settings().shortcuts.open_panel.clone();
        let similar = substitutes(|shortcut| recorder::typed_on_any_keyboard(shortcut).is_some());
        let now = std::iter::once(wanted.clone())
            .chain(similar)
            .find(|keys| self.set_hotkey(Slot::OpenPanel, keys).is_ok())
            .unwrap_or_default();
        let before = std::mem::replace(&mut self.open_shortcut, now.clone());
        let warning = shortcut_warning(&wanted, &now);
        if tells {
            if let Some(news) = shortcut_news(&wanted, &before, &now) {
                self.tell(news, cx);
            }
        } else if let Some(warning) = &warning {
            log::warn!("{warning}");
        }
        self.note_shortcut(&wanted, warning.clone(), cx);
        self.retry_shortcut = warning.is_some().then(|| {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(Duration::from_secs(20)).await;
                let _ = this.update(cx, |this, cx| {
                    this.set_open_shortcut(true, cx);
                    this.update_tray(cx);
                });
            })
        });
        self.panel.view.update(cx, |panel, cx| panel.set_warning(warning.map(Into::into), cx));
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            model.update_settings(|settings| settings.capture.paused = !settings.capture.paused, cx);
        });
    }

    fn tray_state(&self, cx: &App) -> TrayState {
        let model = self.model.read(cx);
        let label = |keys: &str| shortcut_label(keys).to_string();
        TrayState {
            paused: model.settings().capture.paused,
            stack: model.stack_in_use().map(|stack| stack.left() as u32),
            shortcut: label(&self.open_shortcut),
            screenshot_shortcut: Purpose::Picture
                .is_available()
                .then(|| label(&model.settings().shortcuts.screenshot)),
            has_cards: floating::count(cx) > 0,
            has_update: model.updates().newer.is_some(),
        }
    }

    fn update_tray(&self, cx: &App) {
        if let Some(tray) = &self.tray {
            tray.update(self.tray_state(cx));
        }
    }

    // Everything else

    /// Lets search find a picture by the words in it.
    fn read_image(&mut self, clip: ClipId, cx: &mut Context<Self>) {
        if !ocr::is_available() {
            return;
        }
        let Ok(payloads) = self.model.read(cx).payloads(clip) else { return };
        let Some(png) = payloads.into_iter().find(|payload| payload.format == copyard_core::Format::Png)
        else {
            return;
        };
        let text = cx.background_spawn(async move { ocr::recognize(&png.data) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| match text.await {
            Ok(text) => {
                let _ = this.update(cx, |this, cx| {
                    this.model.update(cx, |model, cx| model.set_image_text(clip, text, cx));
                });
            }
            Err(error) => log::warn!("no text was read from a picture: {error}"),
        })
        .detach();
    }

    /// Shows a message where the user is looking.
    fn tell(&mut self, text: impl AsRef<str>, cx: &mut Context<Self>) {
        let text = capitalized(text.as_ref());
        log::warn!("{text}");
        self.model.update(cx, |_, cx| cx.emit(Change::Problem(text.into())));
    }

    // Other windows

    fn open_settings(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        if crate::shot::is_open(cx) {
            return;
        }
        self.close_panel(cx);
        crate::settings::open(&self.model, page, cx);
    }

    fn screenshot(&mut self, purpose: Purpose, cx: &mut Context<Self>) {
        if crate::shot::is_open(cx) {
            return;
        }
        if !purpose.is_available() {
            let text = match purpose {
                Purpose::Picture => t!("Copyard cannot take screenshots here yet"),
                Purpose::Words => t!("Copyard cannot read words from the screen here yet"),
            };
            return self.tell(text, cx);
        }
        // Both are still there until the tasks have run that hide them.
        let has_panel = self.panel.native.is_some_and(|native| native.is_visible());
        self.close_panel(cx);
        let has_island = self.island.update(cx, |island, cx| island.make_way(cx));
        crate::shot::start(&self.model, purpose, has_panel || has_island, cx);
    }

    /// Waits until the menu of the tray icon has faded, or it would be in the picture.
    fn screenshot_without_menu(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(MENU_FADES).await;
            let _ = this.update(cx, |this, cx| this.screenshot(Purpose::Picture, cx));
        })
        .detach();
    }

    /// Cmd+Q means the app in front, which Copyard only is with its settings. The panel and the
    /// cards are over another app. Whoever wants to end that one must not end Copyard, because
    /// nobody would notice until a copy is missing.
    fn quit_with_keys(&mut self, cx: &mut Context<Self>) {
        if cx.active_window().is_some() { self.quit(cx) } else { self.dismiss_panel(cx) }
    }

    fn quit(&mut self, cx: &mut Context<Self>) {
        if !self.model.read(cx).settings().history.clear_on_quit {
            return cx.quit();
        }
        let cleared = self.model.read(cx).worker().run(|store| {
            store.clear_history(time::now())?;
            store.purge_deleted(time::now() + 1)
        });
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let _ = cleared.await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    }
}

/// What opens the panel while another app has the chosen shortcut, best first. On a Mac the
/// ones with Option are missing: they move files in the Finder and paste without formatting.
const SIMILAR: [&str; 3] = if cfg!(target_os = "macos") {
    ["ctrl+shift+v", "ctrl+cmd+v", "ctrl+shift+cmd+v"]
} else {
    ["ctrl+alt+v", "ctrl+shift+space", "ctrl+alt+shift+v"]
};

/// A shortcut that types a character on a keyboard of this user would take that character away.
fn substitutes(is_typed: impl Fn(&Shortcut) -> bool) -> impl Iterator<Item = String> {
    let is_typed = move |keys: &str| keys.parse().is_ok_and(|shortcut| is_typed(&shortcut));
    SIMILAR.into_iter().filter(move |keys| !is_typed(keys)).map(str::to_owned)
}

/// Why it is not the chosen shortcut that opens the panel now. `None` when it is.
fn shortcut_warning(wanted: &str, now: &str) -> Option<String> {
    let taken = shortcut_label(wanted);
    match now {
        now if now == wanted => None,
        "" => Some(t!("Another app uses {taken}. Choose a different shortcut.", taken)),
        now => Some(t!(
            "Another app uses {taken}. Until it is free, {other} opens Copyard.",
            taken,
            other = shortcut_label(now),
        )),
    }
}

/// What to tell when the panel opens with another shortcut than before.
fn shortcut_news(wanted: &str, before: &str, now: &str) -> Option<String> {
    let is_free = || t!("{keys} is free again and opens Copyard.", keys = shortcut_label(wanted));
    (now != before).then(|| shortcut_warning(wanted, now).unwrap_or_else(is_free))
}

/// The stack is for other apps. In the windows of Copyard the paste keys do what they always
/// do, but the system gives them to the shortcut.
fn paste_into_own_window(cx: &mut App) {
    let (Some(window), Ok(keys)) = (window_with_keys(cx), Keystroke::parse(PASTE_KEYS)) else { return };
    cx.defer(move |cx| {
        let _ = window.update(cx, |_, window, cx| window.dispatch_keystroke(keys, cx));
    });
}

fn watch_options(model: &Model) -> clipboard::WatchOptions {
    let capture = &model.settings().capture;
    clipboard::WatchOptions {
        paused: capture.paused,
        text: capture.text,
        formatting: capture.formatting,
        images: capture.images,
        files: capture.files,
        max_text: capture.max_text,
        // A PNG is usually well below a quarter of its pixels.
        max_pixels: capture.max_image.saturating_mul(8),
        respect_private: capture.respect_private,
        ignored_apps: capture.ignored_apps.clone(),
    }
}

/// Where the clips are, next to the settings.
pub fn clips_dir() -> PathBuf {
    copyard_platform::dirs::data().join("clips")
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use copyard_core::Store;
    use gpui::{Modifiers, TestAppContext, VisualTestContext, point};

    use super::*;
    use crate::testing;

    /// A shell that has not begun, so it takes nothing from the system.
    async fn shell(cx: &mut TestAppContext) -> Entity<Shell> {
        let model = cx.update(Model::empty);
        shell_of(model, cx).await
    }

    async fn shell_of(model: Entity<Model>, cx: &mut TestAppContext) -> Entity<Shell> {
        let panel = PanelWindow::new(&model, &mut cx.to_async()).await.unwrap();
        cx.new(|cx| Shell::new(model, mpsc::unbounded(), panel, cx))
    }

    fn toggle(shell: &Entity<Shell>, cx: &mut TestAppContext) {
        shell.update(cx, |shell, cx| shell.toggle_panel(cx));
        cx.run_until_parked();
    }

    fn is_open(shell: &Entity<Shell>, cx: &mut TestAppContext) -> bool {
        shell.read_with(cx, |shell, cx| shell.panel.is_open(cx))
    }

    fn enter(shell: &Entity<Shell>, cx: &mut TestAppContext) {
        let window = shell.read_with(cx, |shell, _| shell.panel.handle);
        window.update(cx, |_, window, _| window.activate_window()).unwrap();
        cx.run_until_parked();
    }

    fn leave(shell: &Entity<Shell>, cx: &mut TestAppContext) {
        let window = shell.read_with(cx, |shell, _| shell.panel.handle);
        VisualTestContext::from_window(*window, cx).deactivate_window();
    }

    /// The mouse button goes down on the tray icon, and comes up again.
    fn click_tray(shell: &Entity<Shell>, event: TrayEvent, cx: &mut TestAppContext) {
        leave(shell, cx);
        shell.update(cx, |shell, cx| shell.on_signal(Signal::Tray(event), cx));
        cx.run_until_parked();
    }

    #[gpui::test]
    async fn alt_f4_only_hides_the_panel(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        toggle(&shell, cx);
        let window = shell.read_with(cx, |shell, _| shell.panel.handle);
        assert!(is_open(&shell, cx));
        assert!(!VisualTestContext::from_window(*window, cx).simulate_close());
        cx.run_until_parked();
        assert!(!is_open(&shell, cx));
        assert!(cx.windows().contains(&window));
    }

    #[gpui::test]
    async fn the_panel_opens_again_when_its_window_was_gone(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        toggle(&shell, cx);
        let window = shell.read_with(cx, |shell, _| shell.panel.handle);
        window.update(cx, |_, window, _| window.remove_window()).unwrap();
        assert!(!is_open(&shell, cx));
        toggle(&shell, cx);
        assert!(is_open(&shell, cx));
        // The new one is heard as well.
        shell.read_with(cx, |shell, _| shell.panel.view.clone()).update(cx, |_, cx| cx.emit(Request::Close));
        assert!(!is_open(&shell, cx));
    }

    #[gpui::test]
    async fn nobody_is_welcomed_again_while_the_settings_cannot_be_read(cx: &mut TestAppContext) {
        let path = std::env::temp_dir().join(format!("copyard-shell-{}", std::process::id()));
        // Nobody can read a folder as a file.
        std::fs::create_dir_all(&path).unwrap();
        let model = cx.update(|cx| Model::with_settings_in(&path, cx));
        std::fs::remove_dir(&path).unwrap();
        let shell = shell_of(model.clone(), cx).await;
        shell.update(cx, |shell, cx| shell.welcome(cx));
        assert!(!model.read_with(cx, |model, _| model.settings().general.welcomed));
    }

    #[gpui::test]
    async fn nothing_opens_during_a_screenshot(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        cx.update(crate::shot::begin);
        cx.run_until_parked();
        let windows = cx.windows().len();
        let shortcuts =
            [Slot::OpenPanel, Slot::OpenOther].map(|slot| Signal::Hotkey(slot as u32, Instant::now()));
        let orders = [Order::Open, Order::Hybrid, Order::Compact, Order::Toggle, Order::Settings];
        for signal in shortcuts.into_iter().chain(orders.map(Signal::Order)) {
            shell.update(cx, |shell, cx| shell.on_signal(signal, cx));
            cx.run_until_parked();
            assert!(!is_open(&shell, cx));
            assert_eq!(cx.windows().len(), windows);
        }
    }

    #[gpui::test]
    async fn the_shortcut_closes_a_kept_panel_only_when_the_user_is_in_it(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        toggle(&shell, cx);
        shell
            .read_with(cx, |shell, _| shell.panel.view.clone())
            .update(cx, |panel, cx| panel.toggle_keep_open(cx));
        enter(&shell, cx);
        leave(&shell, cx);
        toggle(&shell, cx);
        assert!(is_open(&shell, cx), "it comes to the front");
        enter(&shell, cx);
        toggle(&shell, cx);
        assert!(!is_open(&shell, cx));
    }

    #[gpui::test]
    async fn the_panel_is_found_while_it_has_the_keyboard(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        assert_eq!(cx.update(window_with_keys), None);
        enter(&shell, cx);
        let panel = shell.read_with(cx, |shell, _| shell.panel.handle);
        assert_eq!(cx.update(window_with_keys), Some(*panel));
        leave(&shell, cx);
        assert_eq!(cx.update(window_with_keys), None);
    }

    #[gpui::test]
    async fn a_click_on_the_tray_icon_closes_an_open_panel(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        toggle(&shell, cx);
        enter(&shell, cx);
        click_tray(&shell, TrayEvent::Open, cx);
        assert!(!is_open(&shell, cx));
        click_tray(&shell, TrayEvent::Open, cx);
        assert!(is_open(&shell, cx));

        // The panel closed because the user went somewhere else, long before the click.
        enter(&shell, cx);
        leave(&shell, cx);
        cx.executor().advance_clock(CLICK);
        click_tray(&shell, TrayEvent::Open, cx);
        assert!(is_open(&shell, cx));
    }

    #[gpui::test]
    async fn a_double_click_on_the_tray_icon_counts_as_one(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        click_tray(&shell, TrayEvent::Open, cx);
        enter(&shell, cx);
        click_tray(&shell, TrayEvent::OpenAgain, cx);
        assert!(is_open(&shell, cx));

        enter(&shell, cx);
        click_tray(&shell, TrayEvent::Open, cx);
        click_tray(&shell, TrayEvent::OpenAgain, cx);
        assert!(!is_open(&shell, cx));
    }

    #[gpui::test]
    async fn a_closed_panel_forgets_where_the_user_was(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        toggle(&shell, cx);
        toggle(&shell, cx);
        shell.read_with(cx, |shell, _| assert_eq!(shell.target, None));
    }

    /// An open panel shows messages itself, and this one is hidden.
    #[gpui::test]
    async fn the_panel_opens_unseen_after_the_messages_of_the_start(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        let was_open = Rc::new(Cell::new(None));
        shell.update(cx, |shell, cx| {
            let (panel, was_open) = (shell.panel.view.clone(), was_open.clone());
            let on_change = move |_: &mut Shell, _, change: &Change, cx: &mut Context<Shell>| {
                if matches!(change, Change::Problem(_)) {
                    was_open.set(Some(panel.read(cx).is_open()));
                }
            };
            shell._subscriptions.push(cx.subscribe(&shell.model, on_change));
            shell.tell("The start went wrong", cx);
            shell.rehearse(cx);
        });
        assert_eq!(was_open.get(), Some(false));
    }

    #[gpui::test]
    async fn an_error_is_told_with_a_capital_at_the_start(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        let model = shell.read_with(cx, |shell, _| shell.model.clone());
        let mut changes = cx.events(&model);
        shell.update(cx, |shell, cx| shell.tell(Error::ClipboardBusy.to_string(), cx));
        let Some(Change::Problem(text)) = changes.next().await else { panic!("nothing was told") };
        assert_eq!(&*text, "The clipboard is in use by another app");
    }

    #[gpui::test]
    async fn a_second_click_is_taken_only_where_something_is_gone(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        let panel = shell.read_with(cx, |shell, _| shell.panel.handle);
        let mut panel = VisualTestContext::from_window(*panel, cx);
        let clicked_away = |request: Request, cx: &mut TestAppContext| {
            shell.update(cx, |shell, cx| shell.was_clicked_away(&request, cx))
        };
        let paste = || Request::Paste(Vec::new(), Form::Original);

        toggle(&shell, cx);
        panel.simulate_mouse_move(point(px(1.), px(1.)), None, Modifiers::none());
        assert!(!clicked_away(paste(), cx), "the panel is still there");
        assert!(clicked_away(Request::Open, cx), "the pointer is beside the panel");
        toggle(&shell, cx);
        assert!(clicked_away(paste(), cx));
        assert!(!clicked_away(Request::Close, cx));

        toggle(&shell, cx);
        panel.simulate_keystrokes("down");
        toggle(&shell, cx);
        assert!(!clicked_away(paste(), cx));
    }

    #[gpui::test]
    async fn the_text_on_the_clipboard_is_newer_than_the_history(cx: &mut TestAppContext) {
        let fill = |store: &mut Store| testing::copy_all(&["old", "new"], store);
        let shell = shell_of(testing::model(Settings::default(), fill, cx), cx).await;
        let text = |text| vec![Payload::text(text)];
        shell.update(cx, |shell, cx| {
            let new = shell.newest_plain(None, cx).unwrap();
            assert!(new.0.is_some());
            assert_eq!(new.1, text("new"));
            assert_eq!(shell.newest_plain(Some(text("new")), cx), Some(new));
            let private = text("not in the history");
            assert_eq!(shell.newest_plain(Some(private.clone()), cx), Some((None, private)));
        });
    }

    #[gpui::test]
    async fn the_paste_keys_are_free_while_the_user_pastes_by_hand(cx: &mut TestAppContext) {
        let shell = shell(cx).await;
        shell.update(cx, |shell, cx| {
            let stack = Stack::of(vec![Entry::Clip(ClipId(1))]);
            shell.model.update(cx, |model, cx| model.set_stack(Some(stack), cx));
            assert!(shell.holds_paste_keys(cx));
            shell.pasting = 1;
            shell.leave_to_user(Target::current(), true, cx);
            assert!(!shell.holds_paste_keys(cx));
        });
        cx.run_until_parked();
        cx.executor().advance_clock(BY_HAND);
        cx.run_until_parked();
        shell.read_with(cx, |shell, cx| assert!(shell.holds_paste_keys(cx)));
    }

    #[test]
    fn a_substitute_does_not_take_a_character_away() {
        let substitutes = |typed: &'static str| {
            substitutes(move |shortcut| typed.parse() == Ok(*shortcut)).collect::<Vec<_>>()
        };
        assert_eq!(substitutes("ctrl+alt+q"), SIMILAR);
        // On Windows the first one types "@" on a Czech keyboard, for example.
        assert_eq!(substitutes(SIMILAR[0]), SIMILAR[1..]);
    }

    #[test]
    fn a_taken_shortcut_is_told_once_and_again_when_it_is_free() {
        let news = |before, now| shortcut_news("ctrl+shift+v", before, now);
        let [wanted, other] = ["ctrl+shift+v", "ctrl+alt+v"].map(shortcut_label);
        let taken = format!("Another app uses {wanted}. Until it is free, {other} opens Copyard.");
        assert_eq!(news("ctrl+shift+v", "ctrl+alt+v"), Some(taken));
        assert_eq!(news("ctrl+alt+v", "ctrl+alt+v"), None, "still taken");
        let free = format!("{wanted} is free again and opens Copyard.");
        assert_eq!(news("ctrl+alt+v", "ctrl+shift+v"), Some(free));

        assert_eq!(news("ctrl+shift+v", "ctrl+shift+v"), None, "never taken");
        let nothing_left = format!("Another app uses {wanted}. Choose a different shortcut.");
        assert_eq!(news("ctrl+shift+v", ""), Some(nothing_left));
    }
}
