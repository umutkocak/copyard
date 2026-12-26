//! Hidden windows that receive messages on a thread of their own.

use std::{
    ffi::c_void,
    os::windows::io::AsRawHandle,
    sync::mpsc,
    thread::{self, JoinHandle},
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM,
        },
        System::{LibraryLoader::GetModuleHandleW, Threading::WaitForSingleObject},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA, GetMessageW,
            GetWindowLongPtrW, HWND_MESSAGE, MSG, PostMessageW, PostQuitMessage, RegisterClassExW,
            SetWindowLongPtrW, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_NCDESTROY, WNDCLASSEXW,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};

/// The class of every hidden window. [`super::instance`] looks windows up by it.
pub const CLASS: PCWSTR = w!("CopyardMessages");

/// Ends the thread of the window.
const WM_STOP: u32 = WM_APP;
/// Messages from here up to 0xBFFF are free for the owner of a window.
pub const WM_OWN: u32 = WM_APP + 1;

/// How long dropping a window waits for its thread. The thread may itself wait for another
/// program, which can take half a minute when that hangs.
const PATIENCE: Duration = Duration::from_secs(2);

/// Answers a message, or returns `None` to leave it to Windows.
type Handler = Box<dyn Fn(u32, WPARAM, LPARAM) -> Option<LRESULT>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Gets only what is sent or posted to it.
    MessageOnly,
    /// An invisible top-level window, which also gets broadcasts such as the news that
    /// Explorer restarted.
    TopLevel,
}

/// A window handle that may move between threads. Windows accepts posted messages from
/// any of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowId(isize);

impl WindowId {
    pub fn new(window: HWND) -> WindowId {
        WindowId(window.0 as isize)
    }

    pub fn hwnd(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }

    pub fn post(self, message: u32, wparam: usize, lparam: isize) -> Result<()> {
        unsafe { PostMessageW(Some(self.hwnd()), message, WPARAM(wparam), LPARAM(lparam)) }
    }
}

/// A hidden window. Dropping it destroys the window and ends its thread.
pub struct MessageWindow {
    window: WindowId,
    thread: JoinHandle<()>,
}

impl MessageWindow {
    /// Creates the window on a new thread. `build` runs there too and returns what answers
    /// the messages; its error is passed on.
    ///
    /// The handler can be entered again while it runs, for example by a menu that is open,
    /// so it must not hold on to its state while it calls Windows.
    pub fn spawn<H>(
        title: &str,
        kind: Kind,
        build: impl FnOnce(WindowId) -> Result<H> + Send + 'static,
    ) -> Result<MessageWindow>
    where
        H: Fn(u32, WPARAM, LPARAM) -> Option<LRESULT> + 'static,
    {
        let (ready, started) = mpsc::channel();
        let window_title = HSTRING::from(title);
        let thread = thread::Builder::new().name(title.to_owned()).spawn(move || {
            let handler = create(&window_title, kind)
                .and_then(|window| build(window).map(|handler| (window, Box::new(handler) as Handler)));
            match handler {
                Ok((window, handler)) => {
                    let _ = ready.send(Ok(window));
                    run(window, handler);
                }
                Err(error) => {
                    let _ = ready.send(Err(error));
                }
            }
        })?;
        let window =
            started.recv().map_err(|_| Error::from_hresult(windows::Win32::Foundation::E_FAIL))??;
        Ok(MessageWindow { window, thread })
    }

    pub fn id(&self) -> WindowId {
        self.window
    }

    /// Whether the caller runs on the thread of the window, so inside its handler. Waiting
    /// for the window there would take forever.
    pub fn runs_here(&self) -> bool {
        self.thread.thread().id() == thread::current().id()
    }
}

impl Drop for MessageWindow {
    fn drop(&mut self) {
        let is_told = self.window.post(WM_STOP, 0, 0).is_ok();
        if is_told && !self.runs_here() {
            let thread = HANDLE(self.thread.as_raw_handle());
            unsafe { WaitForSingleObject(thread, PATIENCE.as_millis() as u32) };
        }
    }
}

fn create(title: &HSTRING, kind: Kind) -> Result<WindowId> {
    let (parent, style, extended) = match kind {
        Kind::MessageOnly => (Some(HWND_MESSAGE), Default::default(), WINDOW_EX_STYLE::default()),
        Kind::TopLevel => (None, WS_POPUP, WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE),
    };
    unsafe {
        let instance = HINSTANCE::from(GetModuleHandleW(None)?);
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(Error::from_thread());
        }
        let window =
            CreateWindowExW(extended, CLASS, title, style, 0, 0, 0, 0, parent, None, Some(instance), None)?;
        Ok(WindowId::new(window))
    }
}

fn run(window: WindowId, handler: Handler) {
    let handler = Box::new(handler);
    unsafe {
        SetWindowLongPtrW(window.hwnd(), GWLP_USERDATA, &raw const *handler as isize);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
}

extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if message == WM_STOP {
            let _ = DestroyWindow(window);
            return LRESULT(0);
        }
        let handler = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Handler;
        // `run` owns the handler until the message loop ends, which is after WM_NCDESTROY.
        let answer = handler.as_ref().and_then(|handler| handler(message, wparam, lparam));
        match message {
            WM_DESTROY => PostQuitMessage(0),
            WM_NCDESTROY => {
                SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            }
            // Windows would destroy it, and nothing would arrive here any more. Some programs
            // send this to every window they find.
            WM_CLOSE => return answer.unwrap_or_default(),
            _ => {}
        }
        answer.unwrap_or_else(|| DefWindowProcW(window, message, wparam, lparam))
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::SendMessageW;

    use super::*;

    #[test]
    fn a_window_ends_only_with_its_owner() {
        let window = MessageWindow::spawn("copyard-test-window", Kind::MessageOnly, |_| {
            Ok(|message, _: WPARAM, _: LPARAM| (message == WM_OWN).then_some(LRESULT(7)))
        })
        .unwrap();
        let ask = |message| unsafe { SendMessageW(window.id().hwnd(), message, None, None) }.0;
        assert_eq!([ask(WM_OWN), ask(WM_CLOSE), ask(WM_OWN)], [7, 0, 7]);
    }
}
