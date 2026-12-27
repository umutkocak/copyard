//! The icon in the menu bar.

use std::{cell::RefCell, sync::mpsc, thread};

use dispatch2::MainThreadBound;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventMask, NSEventModifierFlags,
    NSEventType, NSImage, NSMenu, NSMenuItem, NSSquareStatusItemLength, NSStatusBar, NSStatusItem,
};
use objc2_foundation::NSString;

use super::menu_key;
use crate::{
    Error, Result,
    hotkey::Shortcut,
    tray::{self, MenuItem, TrayEvent, TrayState},
};

/// Two sheets, one behind the other. Apple's own picture for copying.
const SYMBOL: &str = "doc.on.doc";

pub struct Tray {
    icon: MainThreadBound<Retained<Icon>>,
}

impl Tray {
    pub fn new(state: TrayState, on_event: impl Fn(TrayEvent) + Send + 'static) -> Result<Tray> {
        let mtm = MainThreadMarker::new().ok_or(Error::Unsupported(copyard_core::mark!(
            "the menu bar icon can only be made on the main thread"
        )))?;
        let (events, chosen) = mpsc::channel();
        thread::Builder::new()
            .name("copyard-tray".to_owned())
            .spawn(move || chosen.iter().for_each(on_event))
            .map_err(|error| Error::System(error.to_string()))?;
        Ok(Tray { icon: MainThreadBound::new(Icon::new(state, events, mtm), mtm) })
    }

    pub fn update(&self, state: TrayState) {
        self.icon.get_on_main(|icon| icon.update(state));
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.icon.get_on_main(|icon| {
            NSStatusBar::systemStatusBar().removeStatusItem(&icon.ivars().item);
        });
    }
}

struct Ivars {
    item: Retained<NSStatusItem>,
    state: RefCell<TrayState>,
    events: mpsc::Sender<TrayEvent>,
}

define_class!(
    // SAFETY: `NSObject` has no rules for subclasses, and this one does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Icon;

    impl Icon {
        #[unsafe(method(iconClicked:))]
        fn icon_clicked(&self, _sender: Option<&AnyObject>) {
            match self.event() {
                Some(event) if is_menu_click(&event) => self.show_menu(),
                Some(event) if is_second_click(&event) => self.choose(TrayEvent::OpenAgain),
                _ => self.choose(TrayEvent::Open),
            }
        }

        #[unsafe(method(lineChosen:))]
        fn line_chosen(&self, line: &NSMenuItem) {
            let state = self.ivars().state.borrow();
            let menu = tray::menu(&state);
            if let Some(item) = usize::try_from(line.tag()).ok().and_then(|index| menu.get(index)) {
                self.choose(item.event);
            }
        }
    }
);

impl Icon {
    fn new(state: TrayState, events: mpsc::Sender<TrayEvent>, mtm: MainThreadMarker) -> Retained<Icon> {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
        // macOS keeps the place the user has moved it to under this name.
        item.setAutosaveName(Some(&NSString::from_str("Copyard")));
        let ivars = Ivars { item, state: RefCell::default(), events };
        let icon = Icon::alloc(mtm).set_ivars(ivars);
        // SAFETY: `NSObject` has this `init`.
        let icon: Retained<Icon> = unsafe { msg_send![super(icon), init] };
        icon.set_up_button();
        icon.update(state);
        icon
    }

    fn set_up_button(&self) {
        let Some(button) = self.ivars().item.button(self.mtm()) else {
            return;
        };
        let name = NSString::from_str("Copyard");
        let symbol = NSString::from_str(SYMBOL);
        match NSImage::imageWithSystemSymbolName_accessibilityDescription(&symbol, Some(&name)) {
            Some(symbol) => {
                // macOS then draws it in the colour that suits the menu bar.
                symbol.setTemplate(true);
                button.setImage(Some(&symbol));
            }
            None => button.setTitle(&name),
        }
        // SAFETY: the target has the method and lives longer than the item in the menu bar.
        unsafe {
            button.setTarget(Some(self));
            button.setAction(Some(sel!(iconClicked:)));
        }
        button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
    }

    fn update(&self, state: TrayState) {
        if let Some(button) = self.ivars().item.button(self.mtm()) {
            button.setAppearsDisabled(state.paused);
            button.setToolTip(Some(&NSString::from_str(&tray::tooltip(&state))));
        }
        *self.ivars().state.borrow_mut() = state;
    }

    fn choose(&self, event: TrayEvent) {
        // Without a receiver the app is about to quit.
        let _ = self.ivars().events.send(event);
    }

    /// What macOS is telling the app right now.
    fn event(&self) -> Option<Retained<NSEvent>> {
        NSApplication::sharedApplication(self.mtm()).currentEvent()
    }

    /// An item with a menu opens it by itself, in the right place. It gets the menu only for
    /// this click, because otherwise the left button would open it too.
    fn show_menu(&self) {
        let item = &self.ivars().item;
        let menu = self.menu();
        item.setMenu(Some(&menu));
        if let Some(button) = item.button(self.mtm()) {
            // SAFETY: there is no sender of a wrong type. Returns when the menu is closed.
            unsafe { button.performClick(None) };
        }
        item.setMenu(None);
    }

    fn menu(&self) -> Retained<NSMenu> {
        let mtm = self.mtm();
        let state = self.ivars().state.borrow();
        let menu = NSMenu::new(mtm);
        for (index, item) in tray::menu(&state).iter().enumerate() {
            if item.starts_section {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
            }
            menu.addItem(&self.line(index, item, menu_key::read(item.shortcut)));
        }
        menu
    }

    fn line(&self, index: usize, item: &MenuItem, shortcut: Option<Shortcut>) -> Retained<NSMenuItem> {
        let title = NSString::from_str(item.label);
        let key = shortcut.map(|shortcut| menu_key::key_equivalent(shortcut.key)).unwrap_or_default();
        // SAFETY: the target has the method and lives longer than the menu.
        let line = unsafe {
            let line = NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm()),
                &title,
                Some(sel!(lineChosen:)),
                &NSString::from_str(&key),
            );
            line.setTarget(Some(self));
            line
        };
        line.setTag(index as isize);
        line.setState(if item.checked { NSControlStateValueOn } else { NSControlStateValueOff });
        line.setKeyEquivalentModifierMask(shortcut.map_or(NSEventModifierFlags::empty(), modifiers));
        line
    }
}

/// The right button, or the left one with Control as on every Mac.
fn is_menu_click(event: &NSEvent) -> bool {
    event.r#type() == NSEventType::RightMouseUp
        || event.modifierFlags().contains(NSEventModifierFlags::Control)
}

/// The other half of a double click. Only clicks have a count: macOS throws an exception when a
/// key is asked for it, and keys can press the icon too.
fn is_second_click(event: &NSEvent) -> bool {
    event.r#type() == NSEventType::LeftMouseUp && event.clickCount() == 2
}

fn modifiers(shortcut: Shortcut) -> NSEventModifierFlags {
    let mut flags = NSEventModifierFlags::empty();
    flags.set(NSEventModifierFlags::Control, shortcut.ctrl);
    flags.set(NSEventModifierFlags::Option, shortcut.alt);
    flags.set(NSEventModifierFlags::Shift, shortcut.shift);
    flags.set(NSEventModifierFlags::Command, shortcut.meta);
    flags
}
