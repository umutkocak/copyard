//! One Copyard per user session.

use std::mem;

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained,
    runtime::{AnyObject, NSObject},
    sel,
};
use objc2_foundation::NSAppleEventManager;

use super::unix;

/// The event for an app that runs already and is opened once more. Apple's headers call it
/// `kCoreEventClass` and `kAEReopenApplication`.
const OPENED_AGAIN: (u32, u32) = (u32::from_be_bytes(*b"aevt"), u32::from_be_bytes(*b"rapp"));

pub struct Instance {
    _lock: unix::instance::Instance,
}

impl Instance {
    pub fn acquire(
        id: &str,
        message: &str,
        on_message: impl Fn(String) + Send + 'static,
    ) -> Option<Instance> {
        // Not in the folder for temporary files: macOS removes old ones, and with the lock
        // gone a second copy could start.
        let dir = crate::dirs::data();
        unix::instance::Instance::acquire(&dir, id, message, on_message).map(|lock| Instance { _lock: lock })
    }
}

pub fn send(id: &str, message: &str) -> crate::instance::Sent {
    unix::instance::send(&crate::dirs::data(), id, message)
}

/// AppKit has an answer of its own, which GPUI passes on only while no window is on the screen. With
/// the settings open, nothing would happen when the user opens Copyard.
pub fn on_opened_again(on_open: impl Fn() + 'static) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let ivars: Box<dyn Fn()> = Box::new(on_open);
    let listener = Listener::alloc(mtm).set_ivars(ivars);
    // SAFETY: `NSObject` has this `init`.
    let listener: Retained<Listener> = unsafe { msg_send![super(listener), init] };
    let (class, id) = OPENED_AGAIN;
    // SAFETY: the listener has the method, which takes the two events, and it is never freed.
    unsafe {
        let _: () = msg_send![
            &*NSAppleEventManager::sharedAppleEventManager(),
            setEventHandler: &*listener,
            andSelector: sel!(openedAgain:withReply:),
            forEventClass: class,
            andEventID: id,
        ];
    }
    mem::forget(listener);
}

define_class!(
    // SAFETY: `NSObject` has no rules for subclasses, and this one does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Box<dyn Fn()>]
    struct Listener;

    impl Listener {
        #[unsafe(method(openedAgain:withReply:))]
        fn opened_again(&self, _event: Option<&AnyObject>, _reply: Option<&AnyObject>) {
            (self.ivars())();
        }
    }
);

pub fn is_running(id: &str) -> bool {
    unix::instance::is_running(&crate::dirs::data(), id)
}
