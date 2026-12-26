//! What a program finds when it looks at the clips that are dragged over it.

use std::{
    cell::OnceCell,
    fs,
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    sync::Arc,
};

use copyard_core::Format;
use windows::{
    Win32::{
        Foundation::{DV_E_FORMATETC, E_INVALIDARG, E_NOTIMPL, OLE_E_ADVISENOTSUPPORTED, S_OK},
        System::{
            Com::{
                DATADIR_GET, DVASPECT_CONTENT, FORMATETC, IAdviseSink, IDataObject, IDataObject_Impl,
                IEnumFORMATETC, IEnumSTATDATA, STGMEDIUM, STGMEDIUM_0, TYMED_HGLOBAL,
            },
            DataExchange::RegisterClipboardFormatW,
            Ole::{CF_DIBV5, CF_HDROP, ReleaseStgMedium},
        },
        UI::Shell::SHCreateStdEnumFmtEtc,
    },
    core::{BOOL, Error, HRESULT, PCWSTR, Ref, Result, implement, w},
};

use crate::{
    drag::{File, Goods},
    windows::clipboard::{Memory, Names, bitmap, files_memory, prepare, wide_text},
};

/// How browsers and Explorer hand each other an address.
const ADDRESS: PCWSTR = w!("UniformResourceLocatorW");

enum Content {
    Ready(Memory),
    /// A bitmap made from this PNG when a program asks for it. That takes a moment.
    Bitmap(Arc<[u8]>),
}

#[implement(IDataObject)]
pub struct Offer {
    formats: Vec<(u32, Content)>,
    files: Vec<File>,
    files_for_all: bool,
    folder: PathBuf,
    /// The list of the files, once they are made.
    made: OnceCell<Option<String>>,
    /// Whether the pointer is over something that shows a folder.
    is_over_folder: Box<dyn Fn() -> bool>,
}

impl Offer {
    pub fn of(goods: Goods, is_over_folder: impl Fn() -> bool + 'static) -> crate::Result<IDataObject> {
        let names = Names::register();
        let mut formats = Vec::new();
        for payload in &goods.payloads {
            if payload.format == Format::Png {
                formats.push((names.png, Content::Ready(Memory::copy(&payload.data)?)));
                formats.push((CF_DIBV5.0.into(), Content::Bitmap(payload.data.clone())));
                continue;
            }
            let mut ready = Vec::new();
            prepare(payload, &names, &mut ready)?;
            let ready = ready.into_iter();
            formats.extend(ready.map(|(format, memory)| (format, Content::Ready(memory))));
        }
        if let Some(link) = &goods.link {
            let address = unsafe { RegisterClipboardFormatW(ADDRESS) };
            formats.push((address, Content::Ready(wide_text(link)?)));
        }
        Ok(Offer {
            formats,
            files: goods.files,
            files_for_all: goods.files_for_all,
            folder: goods.folder,
            made: OnceCell::new(),
            is_over_folder: Box::new(is_over_folder),
        }
        .into())
    }

    /// Whether the files are for the program under the pointer.
    fn offers_files(&self) -> bool {
        !self.files.is_empty() && (self.files_for_all || (self.is_over_folder)())
    }

    /// Makes the files, the first time that a program wants them, and lists where they are.
    fn list(&self) -> Option<&str> {
        self.made
            .get_or_init(|| {
                make(&self.files, &self.folder)
                    .inspect_err(|error| log::error!("no files for the clips: {error}"))
                    .ok()
            })
            .as_deref()
    }

    fn find(&self, wanted: *const FORMATETC) -> Result<Memory> {
        let wanted = unsafe { wanted.as_ref() }.ok_or(E_INVALIDARG)?;
        let format = u32::from(wanted.cfFormat);
        if format == u32::from(CF_HDROP.0)
            && self.offers_files()
            && let Some(list) = self.list()
        {
            return files_memory(list);
        }
        let (_, content) =
            self.formats.iter().find(|(offered, _)| *offered == format).ok_or(DV_E_FORMATETC)?;
        match content {
            Content::Ready(memory) => memory.duplicate(),
            Content::Bitmap(png) => bitmap(png).map_err(|error| {
                log::warn!("an image is dragged only as PNG: {error}");
                DV_E_FORMATETC.into()
            }),
        }
    }

    fn has(&self, wanted: *const FORMATETC) -> bool {
        let Some(wanted) = (unsafe { wanted.as_ref() }) else {
            return false;
        };
        fits(wanted) && self.offered().contains(&u32::from(wanted.cfFormat))
    }

    /// All formats, the best one for most programs first.
    fn offered(&self) -> Vec<u32> {
        let files = self.offers_files().then_some(u32::from(CF_HDROP.0));
        files.into_iter().chain(self.formats.iter().map(|(format, _)| *format)).collect()
    }
}

fn fits(wanted: &FORMATETC) -> bool {
    wanted.dwAspect == DVASPECT_CONTENT.0 && wanted.tymed & TYMED_HGLOBAL.0 as u32 != 0
}

fn make(files: &[File], folder: &Path) -> std::io::Result<String> {
    fs::create_dir_all(folder)?;
    let mut list = Vec::with_capacity(files.len());
    for file in files {
        let path = folder.join(&file.name);
        fs::write(&path, &file.content)?;
        list.push(path.to_string_lossy().into_owned());
    }
    Ok(list.join("\n"))
}

impl IDataObject_Impl for Offer_Impl {
    fn GetData(&self, wanted: *const FORMATETC) -> Result<STGMEDIUM> {
        if !self.has(wanted) {
            return Err(DV_E_FORMATETC.into());
        }
        let memory = self.find(wanted)?;
        Ok(STGMEDIUM {
            tymed: TYMED_HGLOBAL.0 as u32,
            u: STGMEDIUM_0 { hGlobal: memory.into_raw() },
            // The program that asked frees the memory.
            pUnkForRelease: ManuallyDrop::new(None),
        })
    }

    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn QueryGetData(&self, wanted: *const FORMATETC) -> HRESULT {
        if self.has(wanted) { S_OK } else { DV_E_FORMATETC }
    }

    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, same: *mut FORMATETC) -> HRESULT {
        if let Some(same) = unsafe { same.as_mut() } {
            same.ptd = std::ptr::null_mut();
        }
        E_NOTIMPL
    }

    /// Programs leave notes here about how the drag looks and how it went. Nobody needs them.
    fn SetData(&self, _: *const FORMATETC, medium: *const STGMEDIUM, release: BOOL) -> Result<()> {
        if release.as_bool() {
            unsafe { ReleaseStgMedium(medium.cast_mut()) };
        }
        Ok(())
    }

    fn EnumFormatEtc(&self, direction: u32) -> Result<IEnumFORMATETC> {
        if direction != DATADIR_GET.0 as u32 {
            return Err(E_NOTIMPL.into());
        }
        let formats: Vec<FORMATETC> = self
            .offered()
            .into_iter()
            .map(|format| FORMATETC {
                // Windows hands out no numbers above 0xffff.
                cfFormat: format as u16,
                ptd: std::ptr::null_mut(),
                dwAspect: DVASPECT_CONTENT.0,
                lindex: -1,
                tymed: TYMED_HGLOBAL.0 as u32,
            })
            .collect();
        unsafe { SHCreateStdEnumFmtEtc(&formats) }
    }

    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Ref<IAdviseSink>) -> Result<u32> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn DUnadvise(&self, _: u32) -> Result<()> {
        Err(OLE_E_ADVISENOTSUPPORTED.into())
    }

    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> {
        Err(Error::from_hresult(OLE_E_ADVISENOTSUPPORTED))
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use copyard_core::Payload;
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    use super::*;
    use crate::windows::pixels::{self, Effort};

    fn wanted(format: u32) -> FORMATETC {
        FORMATETC {
            cfFormat: format as u16,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        }
    }

    fn formats(offer: &IDataObject) -> Vec<u32> {
        let list = unsafe { offer.EnumFormatEtc(DATADIR_GET.0 as u32) }.unwrap();
        let mut formats = Vec::new();
        loop {
            let mut next = [FORMATETC::default()];
            let mut count = 0;
            let _ = unsafe { list.Next(&mut next, Some(&mut count)) };
            if count == 0 {
                return formats;
            }
            formats.push(next[0].cfFormat.into());
        }
    }

    fn get(offer: &IDataObject, format: u32) -> Result<Vec<u8>> {
        let medium = unsafe { offer.GetData(&wanted(format)) }?;
        let memory = Memory::from_raw(unsafe { medium.u.hGlobal });
        memory.read(<[u8]>::to_vec)
    }

    fn wide(bytes: &[u8]) -> String {
        let units = bytes.as_chunks::<2>().0.iter().copied();
        String::from_utf16(&units.map(u16::from_le_bytes).collect::<Vec<_>>()).unwrap()
    }

    fn folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("copyard-drag-{name}-{}", std::process::id()))
    }

    #[test]
    fn a_link_comes_as_text_and_as_an_address() {
        let link = "https://example.com/a";
        let goods =
            Goods { payloads: vec![Payload::text(link)], link: Some(link.to_owned()), ..Goods::default() };
        let offer = Offer::of(goods, || true).unwrap();
        let formats = formats(&offer);
        assert_eq!(formats.len(), 2);
        assert_eq!(formats[0], u32::from(CF_UNICODETEXT.0));
        for format in formats {
            assert_eq!(wide(&get(&offer, format).unwrap()), format!("{link}\0"));
            assert_eq!(unsafe { offer.QueryGetData(&wanted(format)) }, S_OK);
        }
        let error = get(&offer, CF_HDROP.0.into()).unwrap_err();
        assert_eq!(error.code(), DV_E_FORMATETC);
    }

    #[test]
    fn a_picture_is_a_file_for_everyone() {
        let folder = folder("picture");
        let png = pixels::encode_png(2, 1, &[1, 2, 3, 4, 5, 6], Effort::Fast).unwrap();
        let goods = Goods {
            payloads: vec![Payload::new(Format::Png, png.as_slice())],
            files: vec![File { name: "Hike.png".to_owned(), content: png.as_slice().into() }],
            files_for_all: true,
            folder: folder.clone(),
            ..Goods::default()
        };
        let offer = Offer::of(goods, || false).unwrap();
        let formats = formats(&offer);
        assert_eq!(formats[0], u32::from(CF_HDROP.0));
        assert!(!folder.exists(), "nobody asked for the file yet");
        assert_eq!(get(&offer, formats[1]).unwrap(), png);
        assert!(get(&offer, CF_DIBV5.0.into()).unwrap().len() > 124);

        let list = get(&offer, CF_HDROP.0.into()).unwrap();
        let path = wide(&list[20..]);
        let path = Path::new(path.trim_end_matches('\0'));
        assert_eq!(path.file_name().unwrap(), "Hike.png");
        assert_eq!(fs::read(path).unwrap(), png);
        assert_eq!(get(&offer, CF_HDROP.0.into()).unwrap(), list, "made once");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_text_is_a_file_only_where_folders_are_shown() {
        let folder = folder("text");
        let goods = Goods {
            payloads: vec![Payload::text("a\nb")],
            files: vec![File { name: "a.txt".to_owned(), content: b"a\nb".as_slice().into() }],
            folder: folder.clone(),
            ..Goods::default()
        };
        let is_over_folder = Rc::new(Cell::new(false));
        let asked = is_over_folder.clone();
        let offer = Offer::of(goods, move || asked.get()).unwrap();
        assert_eq!(formats(&offer), [u32::from(CF_UNICODETEXT.0)]);
        assert!(get(&offer, CF_HDROP.0.into()).is_err());
        is_over_folder.set(true);
        assert_eq!(formats(&offer)[0], u32::from(CF_HDROP.0));
        assert!(get(&offer, CF_HDROP.0.into()).is_ok());
        assert_eq!(wide(&get(&offer, CF_UNICODETEXT.0.into()).unwrap()), "a\r\nb\0");
        fs::remove_dir_all(folder).unwrap();
    }
}
