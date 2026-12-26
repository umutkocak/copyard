//! Putting a clip on the clipboard.

use std::time::Duration;

use copyard_core::{Format, Payload};
use windows::{
    Win32::{
        Foundation::HWND,
        System::{
            DataExchange::RegisterClipboardFormatW,
            Ole::{CF_DIBV5, CF_HDROP, CF_UNICODETEXT},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
        },
    },
    core::{HSTRING, w},
};

use super::{
    Names,
    access::{Clipboard, Memory},
    cf_html, dib,
};
use crate::{Error, Result, windows::pixels};

/// How long to try when another program has the clipboard open.
const PATIENCE: Duration = Duration::from_millis(500);

/// The size of the `DROPFILES` header in front of a list of paths.
const DROP_HEADER: usize = 20;

pub fn write(payloads: &[Payload]) -> Result<()> {
    // All data is made before the clipboard is opened, so nobody has to wait for it.
    let names = Names::register();
    let mut formats = Vec::new();
    for payload in payloads {
        prepare(payload, &names, &mut formats)?;
    }
    if formats.is_empty() {
        return Err(Error::System("this clip has nothing to copy".to_owned()));
    }

    let mark = Memory::copy(&[1])?;

    let owner = Owner::create()?;
    let clipboard = Clipboard::open(owner.0, PATIENCE)?;
    clipboard.clear()?;
    let result = formats.into_iter().try_for_each(|(format, memory)| clipboard.put(format, memory));
    // Also when something failed, so that the watcher does not record half a clip.
    clipboard.put(names.own, mark)?;
    Ok(result?)
}

/// Adds the Windows formats for one payload. Text that is not valid is left out.
pub fn prepare(payload: &Payload, names: &Names, formats: &mut Vec<(u32, Memory)>) -> Result<()> {
    match &payload.format {
        Format::Text => {
            if let Some(text) = payload.as_str() {
                formats.push((CF_UNICODETEXT.0.into(), wide_text(text)?));
            }
        }
        Format::Html => {
            if let Some(html) = payload.as_str() {
                formats.push((names.html, Memory::copy(&cf_html::build(html))?));
            }
        }
        Format::Rtf => formats.push((names.rtf, zero_terminated(&payload.data)?)),
        Format::Png => {
            formats.push((names.png, Memory::copy(&payload.data)?));
            match bitmap(&payload.data) {
                Ok(bitmap) => formats.push((CF_DIBV5.0.into(), bitmap)),
                Err(error) => log::warn!("an image is copied only as PNG: {error}"),
            }
        }
        Format::Files => {
            if let Some(paths) = payload.as_str() {
                formats.push((CF_HDROP.0.into(), files_memory(paths)?));
            }
        }
        Format::Other(name) => {
            let format = unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) };
            if format != 0 {
                formats.push((format, Memory::copy(&payload.data)?));
            }
        }
    }
    Ok(())
}

/// The image as programs that know no PNG want it.
pub fn bitmap(png: &[u8]) -> Result<Memory> {
    let image = pixels::decode_png(png).map_err(|error| Error::System(error.to_string()))?;
    Ok(Memory::new(dib::v5_size(&image), |target| dib::fill_v5(&image, target))?)
}

/// UTF-16 with Windows line endings and a zero at the end.
pub fn wide_text(text: &str) -> Result<Memory> {
    let mut previous = '\0';
    let mut units = Vec::with_capacity(text.len() + 1);
    for letter in text.chars() {
        if letter == '\n' && previous != '\r' {
            units.push(u16::from(b'\r'));
        }
        units.extend_from_slice(letter.encode_utf16(&mut [0; 2]));
        previous = letter;
    }
    units.push(0);
    Ok(utf16_memory(&[], &units)?)
}

/// The paths, one per line, as the shell wants them: a header, then every path with a zero
/// behind it, then one more zero.
pub fn files_memory(paths: &str) -> windows::core::Result<Memory> {
    let mut header = [0u8; DROP_HEADER];
    header[0] = DROP_HEADER as u8; // Where the paths begin.
    header[16] = 1; // They are UTF-16.
    let mut units: Vec<u16> = paths
        .lines()
        .filter(|path| !path.is_empty())
        .flat_map(|path| path.encode_utf16().chain([0]))
        .collect();
    units.push(0);
    utf16_memory(&header, &units)
}

fn utf16_memory(header: &[u8], units: &[u16]) -> windows::core::Result<Memory> {
    Memory::new(header.len() + units.len() * 2, |target| {
        let (start, rest) = target.split_at_mut(header.len());
        start.copy_from_slice(header);
        for (target, unit) in rest.as_chunks_mut().0.iter_mut().zip(units) {
            *target = unit.to_le_bytes();
        }
    })
}

fn zero_terminated(data: &[u8]) -> Result<Memory> {
    Ok(Memory::new(data.len() + 1, |target| target[..data.len()].copy_from_slice(data))?)
}

/// The window that owns the clipboard while it is written. Without one, Windows refuses the
/// data. It only has to live that long.
pub struct Owner(pub HWND);

impl Owner {
    pub fn create() -> Result<Owner> {
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                None,
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )?
        };
        Ok(Owner(window))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}
