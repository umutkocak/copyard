use std::{path::PathBuf, thread};

use copyard_core::{Capture, Format, Millis, Payload, exchange};
use windows::{
    ApplicationModel::DataTransfer::{
        Clipboard, ClipboardHistoryItem, ClipboardHistoryItemsResultStatus, DataPackageView,
        StandardDataFormats,
    },
    Storage::Streams::DataReader,
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
    },
    core::{Interface, Result, w},
};

use super::{
    clipboard::cf_html,
    com::{Com, wait},
};
use crate::Error;

/// The first of January 1970, counted the way Windows does: in steps of 100 nanoseconds
/// since 1601.
const EPOCH: i64 = 116_444_736_000_000_000;

/// Asks the clipboard of the Windows Runtime something. It only answers a thread that runs COM
/// the way threads with windows do, so it gets one.
fn ask<T: Send + 'static>(question: fn() -> crate::Result<T>) -> crate::Result<T> {
    let thread = thread::spawn(move || {
        let _com = Com::start();
        question()
    });
    thread.join().unwrap_or_else(|_| Err(Error::System("a thread ended early".to_owned())))
}

pub fn clipboard_history() -> crate::Result<Vec<Capture>> {
    ask(read_history)
}

fn read_history() -> crate::Result<Vec<Capture>> {
    if !Clipboard::IsHistoryEnabled()? {
        return Ok(Vec::new());
    }
    let result = wait(&Clipboard::GetHistoryItemsAsync()?)?;
    match result.Status()? {
        ClipboardHistoryItemsResultStatus::Success => {}
        ClipboardHistoryItemsResultStatus::ClipboardHistoryDisabled => return Ok(Vec::new()),
        _ => return Err(Error::System("Windows did not hand over its clipboard history".to_owned())),
    }
    let mut clips = Vec::new();
    for item in result.Items()? {
        match read(&item) {
            Ok(capture) if !capture.payloads.is_empty() => clips.push(capture),
            Ok(_) => {}
            // The others are still good.
            Err(error) => log::warn!("a clip of Windows could not be read: {error}"),
        }
    }
    Ok(clips)
}

fn read(item: &ClipboardHistoryItem) -> Result<Capture> {
    let content = item.Content()?;
    let has = |format: Result<windows::core::HSTRING>| content.Contains(&format?);
    let mut payloads = Vec::new();
    let mut source_url = None;
    if has(StandardDataFormats::Text())? {
        let text = wait(&content.GetTextAsync()?)?.to_string_lossy();
        payloads.push(Payload::text(&text.replace("\r\n", "\n")));
    }
    if has(StandardDataFormats::Html())? {
        let html = wait(&content.GetHtmlFormatAsync()?)?.to_string_lossy();
        if let Some(parsed) = cf_html::parse(html.as_bytes()) {
            payloads.push(Payload::new(Format::Html, parsed.fragment.into_bytes()));
            source_url = parsed.source_url;
        }
    }
    if has(StandardDataFormats::Rtf())? {
        let rtf = wait(&content.GetRtfAsync()?)?.to_string_lossy();
        payloads.push(Payload::new(Format::Rtf, rtf.into_bytes()));
    }
    if has(StandardDataFormats::Bitmap())?
        && let Some(png) = exchange::to_png(bitmap(&content)?)
    {
        payloads.push(Payload::new(Format::Png, png));
    }
    let at = millis(item.Timestamp()?.UniversalTime);
    Ok(Capture { payloads, source: None, source_url, at })
}

/// The bytes of an image file.
fn bitmap(content: &DataPackageView) -> Result<Vec<u8>> {
    let stream = wait(&wait(&content.GetBitmapAsync()?)?.OpenReadAsync()?)?;
    let size = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    let size = wait::<u32>(&reader.LoadAsync(size)?.cast()?)?;
    let mut data = vec![0; size as usize];
    reader.ReadBytes(&mut data)?;
    Ok(data)
}

fn millis(universal: i64) -> Millis {
    (universal - EPOCH) / 10_000
}

pub fn ditto_database() -> Option<PathBuf> {
    let (key, value) = (w!("Software\\Ditto"), w!("DBPath3"));
    let mut path = [0u16; 1024];
    let mut size = size_of_val(&path) as u32;
    let status = unsafe {
        let start = Some(path.as_mut_ptr().cast());
        RegGetValueW(HKEY_CURRENT_USER, key, value, RRF_RT_REG_SZ, None, start, Some(&mut size))
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let length = path.iter().position(|unit| *unit == 0)?;
    (length > 0).then(|| String::from_utf16_lossy(&path[..length]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_count_from_1970() {
        assert_eq!(millis(EPOCH), 0);
        // 2026-12-25 12:00 UTC.
        assert_eq!(millis(134_426_736_000_000_000), 1_798_200_000_000);
    }

    /// Windows does not answer every kind of thread.
    #[test]
    fn the_clipboard_history_can_be_asked_for() {
        assert!(ask(|| Ok(Clipboard::IsHistoryEnabled()?)).is_ok());
    }

    /// Says how much there is and of what kind, and nothing of what it is.
    #[test]
    #[ignore = "reads the clipboard history of whoever runs it"]
    fn reads_the_clipboard_history() {
        let start = std::time::Instant::now();
        let clips = clipboard_history().unwrap();
        println!("{} clips in {:?}", clips.len(), start.elapsed());
        for clip in clips {
            let formats: Vec<_> = clip.payloads.iter().map(|payload| payload.format.clone()).collect();
            println!("{formats:?}");
        }
    }
}
