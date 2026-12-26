use std::{
    os::windows::io::{FromRawHandle, OwnedHandle},
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM,
        },
        System::{DataExchange::COPYDATASTRUCT, Threading::CreateMutexW},
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, ChangeWindowMessageFilterEx, FindWindowExW, HWND_MESSAGE, MSGFLT_ALLOW,
            ReplyMessage, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_COPYDATA,
        },
    },
    core::{HSTRING, Result},
};

use crate::instance::Sent;

use super::{
    message_window::{CLASS, Kind, MessageWindow},
    process,
};

/// How long to wait for a running copy that is just starting or ending.
const PATIENCE: Duration = Duration::from_secs(4);
/// Marks our messages among those other programs could send.
const SIGNATURE: usize = 0x4359_4d53;

pub struct Instance {
    /// Exists for as long as this copy runs.
    _lock: Option<OwnedHandle>,
    /// Receives what later copies have to say. Its title is the id of the app.
    _window: Option<MessageWindow>,
}

impl Instance {
    pub fn acquire(
        id: &str,
        message: &str,
        on_message: impl Fn(String) + Send + 'static,
    ) -> Option<Instance> {
        let start = Instant::now();
        loop {
            match create_lock(id) {
                Ok(Some(lock)) => return Some(Instance::first(id, Some(lock), on_message)),
                Ok(None) if send_to_window(id, message) => return None,
                Ok(None) if start.elapsed() < PATIENCE => thread::sleep(Duration::from_millis(50)),
                Ok(None) => {
                    log::error!("Copyard is already running but does not answer");
                    return None;
                }
                Err(error) => {
                    log::error!("could not check for another running copy: {error}");
                    return Some(Instance::first(id, None, on_message));
                }
            }
        }
    }

    fn first(id: &str, lock: Option<OwnedHandle>, on_message: impl Fn(String) + Send + 'static) -> Instance {
        let window = MessageWindow::spawn(id, Kind::MessageOnly, move |window| {
            unsafe { ChangeWindowMessageFilterEx(window.hwnd(), WM_COPYDATA, MSGFLT_ALLOW, None)? };
            Ok(move |message, _: WPARAM, lparam| {
                if message != WM_COPYDATA {
                    return None;
                }
                let text = unsafe { received_text(lparam) }?;
                // Lets the other copy go before the message is dealt with.
                let _ = unsafe { ReplyMessage(LRESULT(1)) };
                on_message(text);
                Some(LRESULT(1))
            })
        });
        let window =
            window.inspect_err(|error| log::error!("later starts cannot reach this copy: {error}")).ok();
        Instance { _lock: lock, _window: window }
    }
}

pub fn send(id: &str, message: &str) -> Sent {
    let start = Instant::now();
    loop {
        if send_to_window(id, message) {
            return Sent::Delivered;
        }
        // The lock is let go of at once.
        if create_lock(id).is_ok_and(|lock| lock.is_some()) {
            return Sent::NotRunning;
        }
        if start.elapsed() > PATIENCE {
            return Sent::NoAnswer;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

pub fn is_running(id: &str) -> bool {
    matches!(create_lock(id), Ok(None))
}

/// `None` when another copy in this session already has the lock.
fn create_lock(id: &str) -> Result<Option<OwnedHandle>> {
    let name = HSTRING::from(format!(r"Local\{id}"));
    unsafe {
        let lock = match CreateMutexW(None, false, &name) {
            // The other copy runs as administrator.
            Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => return Ok(None),
            lock => lock?,
        };
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        let lock = OwnedHandle::from_raw_handle(lock.0);
        Ok((!exists).then_some(lock))
    }
}

/// Hands the message to the running copy. False when it has no window (yet).
fn send_to_window(id: &str, message: &str) -> bool {
    let window = unsafe { FindWindowExW(Some(HWND_MESSAGE), None, CLASS, &HSTRING::from(id)) };
    window.is_ok_and(|window| send_to(window, message))
}

fn send_to(window: HWND, message: &str) -> bool {
    let data = COPYDATASTRUCT {
        dwData: SIGNATURE,
        cbData: message.len() as u32,
        lpData: message.as_ptr().cast_mut().cast(),
    };
    let mut answer = 0;
    unsafe {
        // The user started this copy, so this copy may open a window in front. Pass that on.
        if let Some(process) = process::id_of_window(window) {
            let _ = AllowSetForegroundWindow(process);
        }
        let content = LPARAM(&raw const data as isize);
        let limit = PATIENCE.as_millis() as u32;
        SendMessageTimeoutW(
            window,
            WM_COPYDATA,
            WPARAM(0),
            content,
            SMTO_ABORTIFHUNG,
            limit,
            Some(&mut answer),
        );
    }
    answer == 1
}

/// # Safety
/// `lparam` must be the one of a `WM_COPYDATA` message that is being handled.
unsafe fn received_text(lparam: LPARAM) -> Option<String> {
    let data = unsafe { (lparam.0 as *const COPYDATASTRUCT).as_ref() }?;
    if data.dwData != SIGNATURE {
        return None;
    }
    if data.lpData.is_null() || data.cbData == 0 {
        return Some(String::new());
    }
    let bytes = unsafe { std::slice::from_raw_parts(data.lpData.cast::<u8>(), data.cbData as usize) };
    Some(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    #[test]
    fn a_second_start_reaches_the_first() {
        let id = format!("copyard-test-{}", std::process::id());
        let (sender, messages) = channel();
        let first = Instance::acquire(&id, "", move |text| sender.send(text).unwrap()).unwrap();
        for message in ["open", "", "aç: ışık 🙂"] {
            assert!(Instance::acquire(&id, message, |_| {}).is_none());
            assert_eq!(messages.recv().unwrap(), message);
        }
        drop(first);
        assert!(Instance::acquire(&id, "open", |_| {}).is_some());
    }

    #[test]
    fn a_message_only_reaches_a_running_copy() {
        let id = format!("copyard-test-send-{}", std::process::id());
        assert_eq!(send(&id, "copy 1"), Sent::NotRunning);
        assert!(!is_running(&id));
        let (sender, messages) = channel();
        let first = Instance::acquire(&id, "", move |text| sender.send(text).unwrap()).unwrap();
        let long = "ğ".repeat(3 << 20);
        for message in ["copy 1", &long] {
            assert_eq!(send(&id, message), Sent::Delivered);
            assert!(messages.recv().unwrap() == message);
        }
        assert!(is_running(&id));
        drop(first);
        assert_eq!(send(&id, "copy 1"), Sent::NotRunning);
    }

    #[test]
    fn different_ids_do_not_meet() {
        let id = |name: &str| format!("copyard-test-{name}-{}", std::process::id());
        let one = Instance::acquire(&id("one"), "", |_| {});
        let two = Instance::acquire(&id("two"), "", |_| {});
        assert!(one.is_some() && two.is_some());
    }
}
