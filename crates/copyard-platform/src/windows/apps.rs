//! Which app a window belongs to, what it is called and what it looks like.

use std::{
    collections::BTreeMap,
    ffi::c_void,
    sync::{Mutex, PoisonError},
};

use copyard_core::SourceApp;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, SIZE},
        Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, HBITMAP, ReleaseDC,
        },
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::Com::CoTaskMemFree,
        UI::{
            Shell::{
                IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY,
                SIIGBF_ICONONLY,
            },
            WindowsAndMessaging::EnumChildWindows,
        },
    },
    core::{BOOL, HSTRING, Owned},
};

use super::{
    com::Com,
    pixels,
    process::{self, Process},
};

/// Where Windows lists its packaged apps. The key of such an app starts with it, because
/// the folder of its executable gets a new name with every update.
const APPS_FOLDER: &str = "shell:appsfolder\\";

/// Hosts the windows of packaged apps that have no window of their own.
const FRAME_HOST: &str = "applicationframehost.exe";

const ICON_SIZE: i32 = 64;

/// Names found so far, by [`SourceApp::key`]. Reading one from disk can take milliseconds,
/// and most copies come from the same few apps.
static NAMES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// The app a window belongs to.
pub fn of_window(window: HWND) -> Option<SourceApp> {
    of_process(process_behind(window)?)
}

/// The process of the app that shows a window. Packaged apps draw inside a window of a
/// Windows process, which is not what anyone means by the app.
pub fn process_behind(window: HWND) -> Option<u32> {
    let id = process::id_of_window(window)?;
    if program_of(id).is_some_and(|program| program == FRAME_HOST) {
        framed_process(window, id)
    } else {
        Some(id)
    }
}

pub fn of_process(id: u32) -> Option<SourceApp> {
    let process = Process::open(id)?;
    let path = process.path()?;
    let package = process.package_app_id();
    let key = match &package {
        Some(id) => format!("{APPS_FOLDER}{}", lower_case(id)),
        None => program_key(&path),
    };
    let names = || NAMES.lock().unwrap_or_else(PoisonError::into_inner);
    let known = names().get(&key).cloned();
    let name = known.unwrap_or_else(|| {
        let name = package.and_then(|id| display_name(&id)).unwrap_or_else(|| program_name(&path));
        names().insert(key.clone(), name.clone());
        name
    });
    Some(SourceApp { key, name })
}

/// The file name of the program a process runs, in lower case.
pub fn program_of(id: u32) -> Option<String> {
    let path = Process::open(id)?.path()?;
    Some(file_name(&path).to_ascii_lowercase())
}

fn file_name(path: &str) -> &str {
    path.rsplit('\\').next().unwrap_or(path)
}

/// The process of the app that draws inside a frame: the first window in it that does not
/// belong to the frame.
fn framed_process(frame: HWND, host: u32) -> Option<u32> {
    struct Search {
        host: u32,
        found: Option<u32>,
    }
    extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        let search = unsafe { &mut *(search.0 as *mut Search) };
        search.found = process::id_of_window(window).filter(|id| *id != search.host);
        search.found.is_none().into()
    }
    let mut search = Search { host, found: None };
    unsafe {
        let _ = EnumChildWindows(Some(frame), Some(visit), LPARAM(&raw mut search as isize));
    }
    search.found
}

/// The path in lower case, with `app-*` for a folder like `app-1.0.9175`. The installer many
/// Electron apps use makes such a folder for every update; without this the app would lose
/// its rules, its icon and its place on the ignore list each time.
fn program_key(path: &str) -> String {
    let parts: Vec<String> = path
        .split('\\')
        .map(|part| if is_version_folder(part) { "app-*".to_owned() } else { lower_case(part) })
        .collect();
    parts.join("\\")
}

fn is_version_folder(name: &str) -> bool {
    let version = name.strip_prefix("app-").unwrap_or_default();
    version.contains('.') && version.starts_with(|c: char| c.is_ascii_digit())
}

/// Lower case without changing the number of letters. "İ" stays, because Windows would not
/// find the file under the two characters its lower-case form has.
fn lower_case(text: &str) -> String {
    text.chars()
        .map(|letter| {
            let mut lower = letter.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(lower), None) => lower,
                _ => letter,
            }
        })
        .collect()
}

/// The path of a program's newest version, for a key made by [`program_key`].
fn installed_path(key: &str) -> Option<String> {
    let Some((parent, rest)) = key.split_once("\\app-*\\") else {
        return Some(key.to_owned());
    };
    std::fs::read_dir(parent)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_name().to_str().is_some_and(is_version_folder))
        .map(|entry| entry.path().join(rest))
        .filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path)))
        .max()
        .and_then(|(_, path)| path.into_os_string().into_string().ok())
}

/// The name of a packaged app as the Start menu shows it.
fn display_name(app_id: &str) -> Option<String> {
    let _com = Com::start();
    unsafe {
        let path = HSTRING::from(format!("{APPS_FOLDER}{app_id}"));
        let item: IShellItem = SHCreateItemFromParsingName(&path, None).ok()?;
        let name = item.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?;
        let text = name.to_string().ok();
        CoTaskMemFree(Some(name.0 as *const c_void));
        tidy_name(&text?)
    }
}

/// The name a program gives itself, or its file name made readable.
fn program_name(path: &str) -> String {
    let info = VersionInfo::read(path);
    let entry = |name| info.as_ref().and_then(|info| info.text(name)).and_then(|text| tidy_name(&text));
    match (entry("FileDescription"), entry("ProductName")) {
        // Some programs put a whole sentence into the description.
        (Some(description), Some(product))
            if description.chars().count() > 40 && product.len() < description.len() =>
        {
            product
        }
        (Some(name), _) | (None, Some(name)) => name,
        (None, None) => name_from_file(file_name(path)),
    }
}

fn tidy_name(name: &str) -> Option<String> {
    let name = name
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let name = strip_exe(&name);
    (!name.is_empty()).then(|| name.to_owned())
}

fn strip_exe(name: &str) -> &str {
    let cut = name.len().saturating_sub(4);
    match name.get(cut..) {
        Some(end) if end.eq_ignore_ascii_case(".exe") => &name[..cut],
        _ => name,
    }
}

fn name_from_file(file: &str) -> String {
    let words = strip_exe(file).replace(['_', '-'], " ");
    let mut letters = words.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => file.to_owned(),
    }
}

/// The version resource of a program. Its texts are UTF-16, so it needs aligned memory.
struct VersionInfo(Vec<u32>);

impl VersionInfo {
    fn read(path: &str) -> Option<VersionInfo> {
        let path = HSTRING::from(path);
        unsafe {
            let size = GetFileVersionInfoSizeW(&path, None);
            if size == 0 {
                return None;
            }
            let mut data = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
            GetFileVersionInfoW(&path, None, size, data.as_mut_ptr().cast()).ok()?;
            Some(VersionInfo(data))
        }
    }

    /// A text entry in the first language that has it.
    fn text(&self, name: &str) -> Option<String> {
        // American English with Unicode, then with the Western code page, then neutral.
        // Programs sometimes store their texts under these without saying so.
        let usual = [(0x0409, 0x04b0), (0x0409, 0x04e4), (0, 0x04b0)];
        self.languages().into_iter().chain(usual).find_map(|(language, code_page)| {
            let text = self.query(&format!("\\StringFileInfo\\{language:04x}{code_page:04x}\\{name}"))?;
            let end = text.iter().position(|unit| *unit == 0).unwrap_or(text.len());
            Some(String::from_utf16_lossy(&text[..end])).filter(|text| !text.trim().is_empty())
        })
    }

    fn languages(&self) -> Vec<(u16, u16)> {
        let pairs = self.query("\\VarFileInfo\\Translation").unwrap_or_default();
        let (pairs, _) = pairs.as_chunks::<2>();
        pairs.iter().map(|[language, code_page]| (*language, *code_page)).collect()
    }

    fn query(&self, path: &str) -> Option<&[u16]> {
        let mut value = std::ptr::null_mut();
        let mut length = 0;
        let found =
            unsafe { VerQueryValueW(self.0.as_ptr().cast(), &HSTRING::from(path), &mut value, &mut length) };
        if !found.as_bool() || value.is_null() {
            return None;
        }
        // Texts count their length in characters, everything else in bytes.
        let units = if path.starts_with("\\StringFileInfo") { length } else { length / 2 };
        let start = (value as usize).checked_sub(self.0.as_ptr() as usize)?;
        let available = size_of_val(self.0.as_slice()).checked_sub(start)? / 2;
        Some(unsafe { std::slice::from_raw_parts(value.cast(), (units as usize).min(available)) })
    }
}

/// The icon of an app as a PNG of 64 by 64 pixels.
pub fn icon(app: &SourceApp) -> Option<Vec<u8>> {
    let _com = Com::start();
    let path = HSTRING::from(installed_path(&app.key)?);
    let size = SIZE { cx: ICON_SIZE, cy: ICON_SIZE };
    let bitmap = unsafe {
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&path, None).ok()?;
        Owned::new(item.GetImage(size, SIIGBF_ICONONLY).ok()?)
    };
    let mut pixels = read_bitmap(*bitmap)?;
    pixels::straighten_alpha(&mut pixels);
    pixels::swap_red_and_blue(&mut pixels);
    pixels::encode_png(ICON_SIZE as u32, ICON_SIZE as u32, &pixels, pixels::Effort::Small)
        .inspect_err(|error| log::warn!("could not encode an app icon: {error}"))
        .ok()
}

/// The pixels of a 64 by 64 bitmap from the top row down, blue first.
fn read_bitmap(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ICON_SIZE,
            biHeight: -ICON_SIZE,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (ICON_SIZE * ICON_SIZE * 4) as usize];
    let rows = unsafe {
        let screen = GetDC(None);
        let target = Some(pixels.as_mut_ptr().cast());
        let rows = GetDIBits(screen, bitmap, 0, ICON_SIZE as u32, target, &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        rows
    };
    (rows == ICON_SIZE).then_some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_survive_updates() {
        let key = program_key(r"C:\Users\Ada\AppData\Local\Discord\app-1.0.9175\Discord.exe");
        assert_eq!(key, r"c:\users\ada\appdata\local\discord\app-*\discord.exe");
        for path in [r"c:\app-store\x.exe", r"c:\app-1\x.exe", r"c:\my.app-1.2\x.exe"] {
            assert_eq!(program_key(path), path);
        }
    }

    #[test]
    fn keys_are_lower_case_but_still_name_the_file() {
        assert_eq!(program_key(r"C:\Araçlar\IŞIK.EXE"), r"c:\araçlar\işik.exe");
        assert_eq!(program_key(r"C:\İşler\A.exe"), r"c:\İşler\a.exe");
    }

    #[test]
    fn finds_the_newest_version_of_a_program() {
        let folder = std::env::temp_dir().join(format!("copyard-apps-{}", std::process::id()));
        let program = |version: &str| folder.join(version).join("tool.exe");
        for version in ["app-1.9.0", "app-1.10.0", "app-old", "other"] {
            std::fs::create_dir_all(folder.join(version)).unwrap();
        }
        std::fs::write(program("app-1.9.0"), "").unwrap();
        let file = std::fs::File::create(program("app-1.10.0")).unwrap();
        file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60)).unwrap();
        let key = program_key(program("app-1.9.0").to_str().unwrap());
        let found = installed_path(&key);
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(found.unwrap().ends_with(r"app-1.10.0\tool.exe"));
        assert_eq!(installed_path(&key), None);
    }

    #[test]
    fn names_are_tidied() {
        assert_eq!(tidy_name("  Visual  Studio Code\r\n").as_deref(), Some("Visual Studio Code"));
        assert_eq!(tidy_name("setup.EXE").as_deref(), Some("setup"));
        assert_eq!(tidy_name(".exe"), None);
        assert_eq!(tidy_name(" \0 ").as_deref(), None);
        assert_eq!(tidy_name("ışık").as_deref(), Some("ışık"));
        assert_eq!(name_from_file("my-little_tool.exe"), "My little tool");
        assert_eq!(name_from_file("-.exe"), "-.exe");
    }

    #[test]
    fn describes_programs_that_come_with_windows() {
        let windows = std::env::var("SystemRoot").unwrap();
        let name = program_name(&format!(r"{windows}\System32\cmd.exe"));
        assert!(!name.is_empty() && !name.ends_with(".exe"), "{name}");
        assert_eq!(program_name(r"C:\nowhere\some_tool.exe"), "Some tool");
    }

    #[test]
    fn icon_is_a_square_png() {
        let windows = std::env::var("SystemRoot").unwrap();
        let app = |key: String| SourceApp { key: key.to_lowercase(), name: String::new() };
        let png = icon(&app(format!(r"{windows}\explorer.exe"))).unwrap();
        assert_eq!(pixels::png_size(&png), Some((64, 64)));
        assert_eq!(icon(&app(r"C:\nowhere\some_tool.exe".to_owned())), None);
    }
}
