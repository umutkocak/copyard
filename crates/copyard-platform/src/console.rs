//! The terminal a command of Copyard was typed into.

/// Connects standard output and errors with the terminal this was started from. Copyard is
/// a windowed program on Windows, which gets no terminal by itself. What goes to a file or
/// to another program stays as it is.
#[cfg(windows)]
pub fn attach() {
    use windows::Win32::{
        Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType},
        System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
            SetStdHandle,
        },
    };
    let is_missing = |stream| unsafe {
        GetStdHandle(stream)
            .map_or(true, |handle| handle.is_invalid() || GetFileType(handle) == FILE_TYPE_UNKNOWN)
    };
    let missing = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].into_iter().filter(|stream| is_missing(*stream));
    let missing: Vec<_> = missing.collect();
    if missing.is_empty() || unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_err() {
        return;
    }
    for stream in missing {
        if let Some(screen) = screen() {
            let _ = unsafe { SetStdHandle(stream, screen) };
        }
    }
}

#[cfg(unix)]
pub fn attach() {}

/// The columns of the terminal that standard output goes to. `None` when it goes to a file
/// or to another program.
#[cfg(windows)]
pub fn width() -> Option<usize> {
    use windows::Win32::System::Console::{
        CONSOLE_SCREEN_BUFFER_INFO, GetConsoleScreenBufferInfo, GetStdHandle, STD_OUTPUT_HANDLE,
    };
    let mut screen = CONSOLE_SCREEN_BUFFER_INFO::default();
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE).ok()?;
        GetConsoleScreenBufferInfo(output, &mut screen).ok()?;
    }
    usize::try_from(screen.srWindow.Right - screen.srWindow.Left + 1).ok()
}

#[cfg(unix)]
pub fn width() -> Option<usize> {
    let mut size: libc::winsize = unsafe { std::mem::zeroed() };
    let answer = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &raw mut size) };
    (answer == 0 && size.ws_col > 0).then_some(size.ws_col.into())
}

/// Whether the terminal understands colours. Turns them on where that is needed.
#[cfg(windows)]
pub fn allow_colors() -> bool {
    use windows::Win32::System::Console::{
        CONSOLE_MODE, ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_OUTPUT_HANDLE,
        SetConsoleMode,
    };
    unsafe {
        let Ok(output) = GetStdHandle(STD_OUTPUT_HANDLE) else { return false };
        let mut mode = CONSOLE_MODE::default();
        GetConsoleMode(output, &mut mode).is_ok()
            && SetConsoleMode(output, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING).is_ok()
    }
}

#[cfg(unix)]
pub fn allow_colors() -> bool {
    std::env::var_os("TERM").is_some_and(|terminal| !terminal.is_empty() && terminal != "dumb")
}

/// What the terminal shows, even while standard output goes elsewhere.
#[cfg(windows)]
fn screen() -> Option<windows::Win32::Foundation::HANDLE> {
    use std::os::windows::io::IntoRawHandle;

    let screen = std::fs::File::options().read(true).write(true).open("CONOUT$").ok()?;
    // Belongs to the process from here on, like every standard handle.
    Some(windows::Win32::Foundation::HANDLE(screen.into_raw_handle()))
}
