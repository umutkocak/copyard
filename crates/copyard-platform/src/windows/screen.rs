use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf, ptr, slice};

use copyard_core::SourceApp;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, TRUE},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmFlush, DwmGetWindowAttribute},
            Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GdiFlush, GetDC,
                GetMonitorInfoW, HBITMAP, HDC, HMONITOR, MONITORINFO, ReleaseDC, SRCCOPY, SelectObject,
            },
        },
        System::Com::CoTaskMemFree,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor,
                MDT_EFFECTIVE_DPI, SetThreadDpiAwarenessContext,
            },
            Shell::{FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
            WindowsAndMessaging::{
                EnumWindows, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetWindowDisplayAffinity,
                GetWindowLongPtrW, IsIconic, IsWindowVisible, WDA_EXCLUDEFROMCAPTURE, WS_EX_TRANSPARENT,
            },
        },
    },
    core::BOOL,
};

use crate::{
    Error, Result,
    screen::{AppWindow, Screen},
    window::Frame,
};

/// Smaller windows are helpers of an app that nobody wants a picture of.
const SMALLEST: i32 = 24;

/// Lets a thread see real pixels, whatever the program around it asked for.
struct RealPixels(DPI_AWARENESS_CONTEXT);

impl RealPixels {
    fn new() -> RealPixels {
        RealPixels(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for RealPixels {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

pub fn is_available() -> bool {
    true
}

pub fn screens() -> Result<Vec<Screen>> {
    let _pixels = RealPixels::new();
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe { EnumDisplayMonitors(None, None, Some(collect_monitor), LPARAM(&raw mut monitors as isize)) }
        .ok()?;
    let screens: Vec<Screen> = monitors.into_iter().filter_map(screen_of).collect();
    if screens.is_empty() {
        return Err(Error::System("no screen is switched on".into()));
    }
    Ok(screens)
}

unsafe extern "system" fn collect_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
    unsafe { &mut *(list.0 as *mut Vec<HMONITOR>) }.push(monitor);
    TRUE
}

fn screen_of(monitor: HMONITOR) -> Option<Screen> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(monitor, &mut info) }.ok().ok()?;
    let (mut dpi, mut vertical) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut vertical) };
    Some(Screen { id: monitor.0 as u64, frame: frame_of(info.rcMonitor), scale: dpi as f32 / 96. })
}

fn frame_of(rect: RECT) -> Frame {
    Frame { x: rect.left, y: rect.top, width: rect.right - rect.left, height: rect.bottom - rect.top }
}

pub fn capture(screen: &Screen) -> Result<Vec<u8>> {
    capture_area(screen.frame)
}

/// The same for any part of the screens.
pub fn capture_area(frame: Frame) -> Result<Vec<u8>> {
    let _pixels = RealPixels::new();
    let Frame { x, y, width, height } = frame;
    if width <= 0 || height <= 0 {
        return Err(Error::System("the screen has no size".into()));
    }
    let desktop = Desktop::open()?;
    let canvas = Canvas::new(&desktop, width, height)?;
    unsafe { BitBlt(canvas.context, 0, 0, width, height, Some(desktop.0), x, y, SRCCOPY) }?;
    Ok(canvas.into_pixels())
}

/// The picture of all screens together, as the system hands it out.
struct Desktop(HDC);

impl Desktop {
    fn open() -> Result<Desktop> {
        let context = unsafe { GetDC(None) };
        if context.is_invalid() {
            return Err(Error::System("the screen cannot be read".into()));
        }
        Ok(Desktop(context))
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        unsafe { ReleaseDC(None, self.0) };
    }
}

/// A bitmap in our own memory that Windows can draw into.
struct Canvas {
    context: HDC,
    bitmap: HBITMAP,
    bits: *mut u8,
    size: usize,
}

impl Canvas {
    fn new(desktop: &Desktop, width: i32, height: i32) -> Result<Canvas> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative: the first line is the top one.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = ptr::null_mut();
        let bitmap = unsafe { CreateDIBSection(Some(desktop.0), &info, DIB_RGB_COLORS, &mut bits, None, 0) }?;
        let context = unsafe { CreateCompatibleDC(Some(desktop.0)) };
        unsafe { SelectObject(context, bitmap.into()) };
        let size = width as usize * height as usize * 4;
        Ok(Canvas { context, bitmap, bits: bits.cast(), size })
    }

    fn into_pixels(self) -> Vec<u8> {
        // Windows may still be drawing. It leaves the opacity empty.
        let _ = unsafe { GdiFlush() };
        let mut pixels = unsafe { slice::from_raw_parts(self.bits, self.size) }.to_vec();
        pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[3] = 255);
        pixels
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteDC(self.context);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

pub fn windows() -> Vec<AppWindow> {
    let mut windows: Vec<AppWindow> = Vec::new();
    let _ = unsafe { EnumWindows(Some(collect_window), LPARAM(&raw mut windows as isize)) };
    windows
}

unsafe extern "system" fn collect_window(window: HWND, list: LPARAM) -> BOOL {
    if can_be_seen(window)
        && let Some(frame) = visible_frame(window)
        && frame.width >= SMALLEST
        && frame.height >= SMALLEST
    {
        unsafe { &mut *(list.0 as *mut Vec<AppWindow>) }.push(AppWindow { frame, id: window.0 as isize });
    }
    TRUE
}

/// Whether the user would say that this is a window in the picture: it is shown, on this virtual
/// desktop, not a helper and not a layer that clicks fall through.
fn can_be_seen(window: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return false;
        }
        let styles = GetWindowLongPtrW(window, GWL_EXSTYLE);
        if styles & WS_EX_TRANSPARENT.0 as isize != 0 {
            return false;
        }
        let mut cloaked = 0u32;
        let size = size_of::<u32>() as u32;
        let asked = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size);
        if asked.is_ok() && cloaked != 0 {
            return false;
        }
    }
    !is_helper(window) && !is_left_out(window)
}

/// Whether a window is only there for technical reasons: the desktop itself, and the one that
/// waits for the pointer in the place of the island.
pub fn is_helper(window: HWND) -> bool {
    let mut name = [0u16; 16];
    let length = unsafe { GetClassNameW(window, &mut name) }.max(0) as usize;
    matches!(String::from_utf16_lossy(&name[..length]).as_str(), "Progman" | "WorkerW" | "CopyardSensor")
}

/// Whether a window is not in the picture, because its program does not want that. Copyard can do
/// this with its own windows, and then only what is behind them can be seen and chosen.
pub fn is_left_out(window: HWND) -> bool {
    let mut affinity = 0;
    let asked = unsafe { GetWindowDisplayAffinity(window, &mut affinity) };
    asked.is_ok() && affinity == WDA_EXCLUDEFROMCAPTURE.0
}

/// The frame without the shadow and without the invisible border for resizing.
fn visible_frame(window: HWND) -> Option<Frame> {
    let mut rect = RECT::default();
    let size = size_of::<RECT>() as u32;
    unsafe { DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut rect).cast(), size) }
        .ok()?;
    Some(frame_of(rect))
}

pub fn app(window: &AppWindow) -> Option<SourceApp> {
    super::apps::of_window(HWND(window.id as *mut _))
}

pub fn pointer() -> Option<(i32, i32)> {
    let _pixels = RealPixels::new();
    let mut point = POINT::default();
    unsafe { GetCursorPos(&mut point) }.ok()?;
    Some((point.x, point.y))
}

pub fn settle() {
    // The first one can end with a picture that was already on its way.
    for _ in 0..2 {
        let _ = unsafe { DwmFlush() };
    }
}

/// It may not exist yet: Windows only makes it for the first screenshot it saves itself.
pub fn folder() -> Result<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, None)?;
        let folder = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0.cast_const().cast()));
        Ok(PathBuf::from(folder))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    /// Reads the real screens, and only looks at sizes and at whether there is anything.
    #[test]
    fn takes_a_picture_of_every_screen() {
        for screen in screens().unwrap() {
            let start = Instant::now();
            let pixels = match capture(&screen) {
                Ok(pixels) => pixels,
                // Nobody is signed in where the tests run.
                Err(error) => return eprintln!("no picture: {error}"),
            };
            let took = start.elapsed();
            let Frame { width, height, .. } = screen.frame;
            println!("{width} x {height} at {}: {took:?}", screen.scale);
            assert_eq!(pixels.len(), width as usize * height as usize * 4);
            let pixels = pixels.as_chunks::<4>().0;
            assert!(pixels.iter().all(|pixel| pixel[3] == 255));
            assert!(pixels.iter().any(|pixel| *pixel != pixels[0]));
        }
    }

    /// Where the time goes, to be read with `--nocapture`.
    #[test]
    #[ignore = "a measurement"]
    fn measures_the_parts_of_a_picture() {
        let screen = screens().unwrap()[0];
        let Frame { x, y, width, height } = screen.frame;
        for _ in 0..4 {
            let start = Instant::now();
            let desktop = Desktop::open().unwrap();
            let canvas = Canvas::new(&desktop, width, height).unwrap();
            let opened = start.elapsed();
            unsafe { BitBlt(canvas.context, 0, 0, width, height, Some(desktop.0), x, y, SRCCOPY) }.unwrap();
            let drawn = start.elapsed();
            let _ = unsafe { GdiFlush() };
            let flushed = start.elapsed();
            let pixels = canvas.into_pixels();
            let copied = start.elapsed();
            drop(pixels);
            println!(
                "open {opened:?}, draw {:?}, flush {:?}, copy {:?}, free {:?}",
                drawn - opened,
                flushed - drawn,
                copied - flushed,
                start.elapsed() - copied
            );
        }
    }

    #[test]
    fn windows_have_a_size() {
        let start = Instant::now();
        let windows = windows();
        println!("{} windows: {:?}", windows.len(), start.elapsed());
        assert!(
            windows.iter().all(|window| window.frame.width >= SMALLEST && window.frame.height >= SMALLEST)
        );
    }

    #[test]
    fn screenshots_have_a_folder() {
        assert!(folder().unwrap().is_absolute());
    }
}
