//! Opening the clipboard and moving bytes in and out of it.

use std::{
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
                GetOpenClipboardWindow, OpenClipboard, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
    },
    core::Result,
};

use crate::{
    Error,
    windows::{apps, process},
};

/// Nobody opened the clipboard for this long, so nobody is about to read it any more.
const QUIET: Duration = Duration::from_millis(10);
/// Nobody waits for a program that reads for longer than this.
const LONGEST_READING: Duration = Duration::from_millis(250);

pub fn is_allowed() -> bool {
    true
}

/// Waits until the programs that read every copy are done with it.
pub fn wait_for_readers() {
    let start = Instant::now();
    let mut free_since = start;
    while start.elapsed() < LONGEST_READING {
        let is_free = unsafe { GetOpenClipboardWindow() }.is_err();
        if is_free && free_since.elapsed() >= QUIET && can_be_opened() {
            return;
        }
        if !is_free || free_since.elapsed() >= QUIET {
            free_since = Instant::now();
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// Also notices a program that opened the clipboard without a window.
fn can_be_opened() -> bool {
    let opened = unsafe { OpenClipboard(None) }.is_ok();
    if opened {
        let _ = unsafe { CloseClipboard() };
    }
    opened
}

/// The clipboard, open for this program until it is dropped. Nobody else can use it for so
/// long, so keep it short.
pub struct Clipboard(());

impl Clipboard {
    /// Opens the clipboard for `owner`, a window of this thread. While another program has
    /// it open, tries again with growing waits until `patience` runs out.
    pub fn open(owner: HWND, patience: Duration) -> crate::Result<Clipboard> {
        let start = Instant::now();
        let mut wait = Duration::from_millis(4);
        loop {
            if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
                return Ok(Clipboard(()));
            }
            if start.elapsed() + wait > patience {
                log::warn!("the clipboard stayed in use by {}", current_user());
                return Err(Error::ClipboardBusy);
            }
            thread::sleep(wait);
            wait = (wait * 2).min(Duration::from_millis(100));
        }
    }

    /// The formats on the clipboard in the order their program offered them, the ones
    /// Windows can make from those last.
    pub fn formats(&self) -> Vec<u32> {
        let next = |format: &u32| Some(unsafe { EnumClipboardFormats(*format) }).filter(|next| *next != 0);
        std::iter::successors(next(&0), next).collect()
    }

    /// Hands out the bytes of a format. This can take long: some programs only make the
    /// data when somebody asks for it.
    pub fn read<T>(&self, format: u32, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
        let memory = HGLOBAL(self.handle(format)?.0);
        unsafe {
            let start = GlobalLock(memory);
            if start.is_null() {
                return None;
            }
            let value = read(std::slice::from_raw_parts(start.cast(), GlobalSize(memory)));
            let _ = GlobalUnlock(memory);
            Some(value)
        }
    }

    /// The raw handle of a format. It belongs to the clipboard.
    pub fn handle(&self, format: u32) -> Option<HANDLE> {
        unsafe { GetClipboardData(format) }.ok()
    }

    pub fn clear(&self) -> Result<()> {
        unsafe { EmptyClipboard() }
    }

    pub fn put(&self, format: u32, memory: Memory) -> Result<()> {
        unsafe { SetClipboardData(format, Some(HANDLE(memory.0.0)))? };
        // The clipboard owns the memory now.
        std::mem::forget(memory);
        Ok(())
    }
}

impl Drop for Clipboard {
    fn drop(&mut self) {
        if let Err(error) = unsafe { CloseClipboard() } {
            log::warn!("could not close the clipboard: {error}");
        }
    }
}

/// Global memory, which is what the clipboard takes.
pub struct Memory(HGLOBAL);

impl Memory {
    /// Allocates `size` bytes and lets `fill` write all of them.
    pub fn new(size: usize, fill: impl FnOnce(&mut [u8])) -> Result<Memory> {
        unsafe {
            let memory = Memory(GlobalAlloc(GMEM_MOVEABLE, size)?);
            let start = GlobalLock(memory.0);
            if start.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            start.write_bytes(0, size);
            fill(std::slice::from_raw_parts_mut(start.cast(), size));
            let _ = GlobalUnlock(memory.0);
            Ok(memory)
        }
    }

    pub fn copy(bytes: &[u8]) -> Result<Memory> {
        Memory::new(bytes.len(), |target| target.copy_from_slice(bytes))
    }

    pub fn read<T>(&self, read: impl FnOnce(&[u8]) -> T) -> Result<T> {
        unsafe {
            let start = GlobalLock(self.0);
            if start.is_null() {
                return Err(windows::core::Error::from_thread());
            }
            let value = read(std::slice::from_raw_parts(start.cast(), GlobalSize(self.0)));
            let _ = GlobalUnlock(self.0);
            Ok(value)
        }
    }

    pub fn duplicate(&self) -> Result<Memory> {
        self.read(Memory::copy)?
    }

    #[cfg(test)]
    pub fn from_raw(memory: HGLOBAL) -> Memory {
        Memory(memory)
    }

    /// Whoever gets this has to free it.
    pub fn into_raw(self) -> HGLOBAL {
        let memory = self.0;
        std::mem::forget(self);
        memory
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

/// The program that has the clipboard open.
fn current_user() -> String {
    unsafe { GetOpenClipboardWindow() }
        .ok()
        .and_then(process::id_of_window)
        .and_then(apps::program_of)
        .unwrap_or_else(|| "an unknown program".to_owned())
}
