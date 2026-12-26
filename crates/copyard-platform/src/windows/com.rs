//! Threads on which Windows is asked something through COM.

use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    sync::Arc,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::HANDLE,
        System::{
            Com::{
                COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, COWAIT_DISPATCH_CALLS,
                COWAIT_DISPATCH_WINDOW_MESSAGES, CoInitializeEx, CoUninitialize, CoWaitForMultipleHandles,
            },
            Threading::{CreateEventW, SetEvent},
        },
    },
    core::{Result, RuntimeType},
};
use windows_future::{AsyncOperationCompletedHandler, AsyncStatus, IAsyncOperation};

/// An answer that takes longer does not come any more.
const PATIENCE: Duration = Duration::from_secs(10);

/// Keeps COM running on this thread, in the mode that windows need too.
pub struct Com {
    started: bool,
}

impl Com {
    pub fn start() -> Com {
        // Fails when the thread already runs COM in the other mode, which is just as good.
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Com { started: result.is_ok() }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.started {
            unsafe { CoUninitialize() };
        }
    }
}

/// Waits for an answer on a thread with [`Com`]. The thread lets calls and messages through
/// meanwhile, because the answer can depend on them.
pub fn wait<T: RuntimeType + 'static>(operation: &IAsyncOperation<T>) -> Result<T> {
    if operation.Status()? == AsyncStatus::Started {
        let done = Arc::new(Event::new()?);
        let teller = done.clone();
        operation.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| teller.set()))?;
        let let_through = COWAIT_DISPATCH_CALLS.0 | COWAIT_DISPATCH_WINDOW_MESSAGES.0;
        let limit = PATIENCE.as_millis() as u32;
        unsafe { CoWaitForMultipleHandles(let_through as u32, limit, &[done.handle()]) }?;
    }
    operation.GetResults()
}

/// Something that happens once.
struct Event(OwnedHandle);

impl Event {
    fn new() -> Result<Event> {
        unsafe { Ok(Event(OwnedHandle::from_raw_handle(CreateEventW(None, true, false, None)?.0))) }
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    fn set(&self) -> Result<()> {
        unsafe { SetEvent(self.handle()) }
    }
}
