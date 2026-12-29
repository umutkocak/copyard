//! The programs Windows starts at login, kept in the registry.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR},
        System::Registry::{
            HKEY_CURRENT_USER, REG_ROUTINE_FLAGS, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ,
            RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
        },
    },
    core::HSTRING,
};

use crate::{Error, Result, dirs};

const VALUE: &str = "Copyard";

/// The installer leaves this next to the program.
const UNINSTALLER: &str = "unins000.exe";

pub fn is_enabled() -> bool {
    Program::this().is_ok_and(|this| Startup::of_user().starts(&this, Kind::of(&this)))
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    let startup = Startup::of_user();
    if enabled {
        let this = Program::this().map_err(|error| Error::System(error.to_string()))?;
        startup.add(&this)
    } else {
        startup.remove()
    }
}

/// A copy of Copyard, as an entry names it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Program {
    program: PathBuf,
    /// Where its clips are, if it has a folder of its own. The entry has to say so. Otherwise
    /// Windows starts it with another history, and the user believes that the clips are gone.
    data: Option<PathBuf>,
}

impl Program {
    fn this() -> io::Result<Program> {
        let data = dirs::own_data().map(std::path::absolute).transpose()?;
        Ok(Program { program: env::current_exe()?, data })
    }

    /// Whether it keeps its clips next to itself, as `copyard-portable.cmd` starts it. A folder
    /// that is elsewhere may only be there for a test, and never changes an entry unasked.
    fn is_portable(&self) -> bool {
        let own = self.program.with_file_name("data");
        self.data.as_ref().is_some_and(|data| is_same(data, &own)) && !self.is_installed()
    }

    fn is_installed(&self) -> bool {
        self.program.is_file() && self.program.with_file_name(UNINSTALLER).is_file()
    }

    fn has_clips_of(&self, other: &Program) -> bool {
        match (&self.data, &other.data) {
            (Some(one), Some(other)) => is_same(one, other),
            (one, other) => one.is_none() && other.is_none(),
        }
    }

    fn command(&self) -> String {
        let command = format!("\"{}\" --background", self.program.display());
        let Some(data) = &self.data else { return command };
        let data = data.display().to_string();
        // A single one would take the quotation mark behind it along.
        let end = if data.ends_with('\\') { r"\" } else { "" };
        format!("{command} \"{}{data}{end}\"", dirs::ARGUMENT)
    }

    /// The copy in such a command. Whoever wrote another one had a reason for it.
    fn in_command(command: &str) -> Option<Program> {
        let (program, rest) = command.strip_prefix('"')?.split_once("\" --background")?;
        let data = match rest {
            "" => None,
            rest => {
                let data = rest.strip_prefix(" \"")?.strip_prefix(dirs::ARGUMENT)?.strip_suffix('"')?;
                Some(data.strip_suffix(r"\\").map_or_else(|| data.into(), |data| format!(r"{data}\").into()))
            }
        };
        Some(Program { program: program.into(), data })
    }
}

/// What this copy of the program has to do with others on the same computer.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// It can take the place of another one.
    Usual,
    /// It runs from inside of a zip file, or somebody is working on it.
    Passing,
    /// It has clips of its own.
    Separate,
}

impl Kind {
    fn of(this: &Program) -> Kind {
        if this.data.is_some() {
            Kind::Separate
        } else if cfg!(debug_assertions) || is_temporary(&this.program) {
            Kind::Passing
        } else {
            Kind::Usual
        }
    }
}

/// Programs that are opened inside of a zip file run from here.
fn is_temporary(program: &Path) -> bool {
    let folder = fs::canonicalize(env::temp_dir());
    let program = fs::canonicalize(program);
    program.is_ok_and(|program| folder.is_ok_and(|folder| program.starts_with(folder)))
}

/// What the entry means for this copy.
#[derive(Debug, PartialEq, Eq)]
enum Entry {
    On,
    Off,
    /// The program was moved, or this copy is newer. The entry has to start this one.
    Outdated,
}

/// `other` is the copy in the entry, if there is one. An installed copy only makes room for
/// another installed one: anything else may have been started just to have a look at it.
fn judge(other: Option<&Program>, this: &Program, kind: Kind) -> Entry {
    let Some(other) = other else {
        return Entry::Off;
    };
    let (is_same_program, is_gone) = (is_same(&other.program, &this.program), !other.program.is_file());
    match kind {
        Kind::Separate if is_same_program && other.has_clips_of(this) => Entry::On,
        // Versions before 0.2.1 forgot the folder, or it has another name or drive letter now.
        Kind::Separate if this.is_portable() && (is_same_program || (is_gone && other.data.is_some())) => {
            Entry::Outdated
        }
        Kind::Separate => Entry::Off,
        _ if is_same_program => Entry::On,
        // Somebody opened the program of a portable copy, or a second one next to it.
        Kind::Usual if other.data.is_some() && !is_gone && !this.is_installed() => Entry::Off,
        Kind::Usual if !other.is_installed() || this.is_installed() => Entry::Outdated,
        Kind::Usual | Kind::Passing if !is_gone => Entry::On,
        _ => Entry::Off,
    }
}

fn is_same(one: &Path, other: &Path) -> bool {
    one.as_os_str().eq_ignore_ascii_case(other)
        || fs::canonicalize(one).is_ok_and(|one| fs::canonicalize(other).is_ok_and(|other| one == other))
}

struct Startup {
    /// Every value is a command to run at login.
    run: HSTRING,
    /// What the user switched off in Task Manager or in the Settings app. A value whose first
    /// byte is odd means off; no value means on.
    approved: HSTRING,
}

impl Startup {
    fn of_user() -> Startup {
        const VERSION: &str = r"Software\Microsoft\Windows\CurrentVersion";
        Startup {
            run: format!(r"{VERSION}\Run").into(),
            approved: format!(r"{VERSION}\Explorer\StartupApproved\Run").into(),
        }
    }

    /// Whether this copy starts at login, or another one that does the same for the user.
    fn starts(&self, this: &Program, kind: Kind) -> bool {
        match judge(self.copy().as_ref(), this, kind) {
            Entry::On => true,
            Entry::Off => false,
            Entry::Outdated => self.add(this).is_ok(),
        }
    }

    /// The copy in the entry, unless the user switched it off.
    fn copy(&self) -> Option<Program> {
        let stored = read(&self.run, RRF_RT_REG_SZ)?;
        let units: Vec<u16> = stored
            .as_chunks()
            .0
            .iter()
            .map(|unit| u16::from_le_bytes(*unit))
            .take_while(|unit| *unit != 0)
            .collect();
        let switched_off = read(&self.approved, RRF_RT_REG_BINARY)
            .is_some_and(|state| state.first().is_some_and(|flags| flags & 1 == 1));
        Program::in_command(&String::from_utf16_lossy(&units)).filter(|_| !switched_off)
    }

    fn add(&self, copy: &Program) -> Result<()> {
        let units: Vec<u16> = copy.command().encode_utf16().chain([0]).collect();
        let size = size_of_val(units.as_slice()) as u32;
        let data = Some(units.as_ptr().cast());
        check(unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, &self.run, &HSTRING::from(VALUE), REG_SZ.0, data, size)
        })?;
        delete(&self.approved)
    }

    fn remove(&self) -> Result<()> {
        delete(&self.run)?;
        delete(&self.approved)
    }
}

fn read(key: &HSTRING, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let name = HSTRING::from(VALUE);
    let mut size = 0;
    unsafe {
        let status = RegGetValueW(HKEY_CURRENT_USER, key, &name, kind, None, None, Some(&mut size));
        if status != ERROR_SUCCESS {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        let start = Some(data.as_mut_ptr().cast());
        let status = RegGetValueW(HKEY_CURRENT_USER, key, &name, kind, None, start, Some(&mut size));
        data.truncate(size as usize);
        (status == ERROR_SUCCESS).then_some(data)
    }
}

fn delete(key: &HSTRING) -> Result<()> {
    let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, &HSTRING::from(VALUE)) };
    if status == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(status) }
}

fn check(status: WIN32_ERROR) -> Result<()> {
    Ok(status.ok()?)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW};

    use super::*;

    /// A copy without a folder of its own.
    fn plain(program: impl Into<PathBuf>) -> Program {
        Program { program: program.into(), data: None }
    }

    fn with_data(program: &Path, data: impl Into<PathBuf>) -> Program {
        Program { program: program.into(), data: Some(data.into()) }
    }

    /// As `copyard-portable.cmd` starts it.
    fn portable(program: &Path) -> Program {
        with_data(program, program.with_file_name("data"))
    }

    /// Keys only this test uses, removed at the end.
    struct TestKey(String);

    impl TestKey {
        fn startup(&self) -> Startup {
            Startup {
                run: format!(r"{}\Run", self.0).into(),
                approved: format!(r"{}\Approved", self.0).into(),
            }
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(&self.0)) };
        }
    }

    #[test]
    fn adds_and_removes_the_command() {
        let key = TestKey(format!(r"Software\Copyard-Test-{}", std::process::id()));
        let startup = key.startup();
        let starts = |program: &str| startup.starts(&plain(program), Kind::Usual);
        let program = r"C:\Programlar\Işık\copyard.exe";
        assert!(!starts(program));
        startup.remove().unwrap();

        startup.add(&plain(program)).unwrap();
        assert!(starts(program));

        // The folder gets another name.
        let program = r"C:\Programlar\Gölge\copyard.exe";
        assert!(starts(program));
        assert_eq!(startup.copy(), Some(plain(program)));

        // The user switches it off in Task Manager, then on again in Copyard.
        let off = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &startup.approved,
                &HSTRING::from(VALUE),
                REG_BINARY.0,
                Some(off.as_ptr().cast()),
                off.len() as u32,
            )
        };
        check(status).unwrap();
        assert!(!starts(program));
        assert!(!starts(r"C:\Programlar\Işık\copyard.exe"));
        startup.add(&plain(program)).unwrap();
        assert!(starts(program));

        startup.remove().unwrap();
        assert!(!starts(program));
    }

    #[test]
    fn a_command_names_its_program() {
        let program = Path::new(r"C:\Program Files\Copyard\copyard.exe");
        let command = plain(program).command();
        assert_eq!(command, r#""C:\Program Files\Copyard\copyard.exe" --background"#);
        assert_eq!(Program::in_command(&command), Some(plain(program)));
        for own in ["", "\"", r#""C:\copyard.exe""#, r#"wscript.exe "C:\copyard.vbs""#] {
            assert_eq!(Program::in_command(own), None, "{own}");
        }
    }

    #[test]
    fn a_command_names_the_folder_with_the_clips() {
        let program = Path::new(r"E:\My tools\copyard.exe");
        let copy = portable(program);
        let command = copy.command();
        assert_eq!(command, r#""E:\My tools\copyard.exe" --background "--data=E:\My tools\data""#);
        assert_eq!(Program::in_command(&command), Some(copy));

        let root = with_data(program, r"E:\");
        assert!(root.command().ends_with(r#""--data=E:\\""#), "{}", root.command());
        assert_eq!(Program::in_command(&root.command()), Some(root));
    }

    /// Windows started such a copy without its folder, so the history was empty after every login.
    #[test]
    fn a_portable_copy_starts_with_its_own_clips() {
        let key = TestKey(format!(r"Software\Copyard-Test-portable-{}", std::process::id()));
        let (startup, copies) = (key.startup(), Copies::new("portable"));
        let copy = portable(&copies.add("stick"));
        startup.add(&copy).unwrap();
        assert_eq!(startup.copy(), Some(copy.clone()));
        assert!(startup.starts(&copy, Kind::Separate));

        // An entry of an earlier version, and one from before the folder was moved.
        for entry in [plain(&copy.program), portable(&copies.0.join("gone").join("copyard.exe"))] {
            startup.add(&entry).unwrap();
            assert!(startup.starts(&copy, Kind::Separate), "{entry:?}");
            assert_eq!(startup.copy(), Some(copy.clone()), "{entry:?}");
        }

        // The program was opened without the folder, or another one was. That changes nothing.
        assert!(startup.starts(&plain(&copy.program), Kind::Usual));
        assert!(!startup.starts(&plain(copies.add("other")), Kind::Usual));
        assert_eq!(startup.copy(), Some(copy));
    }

    /// A test may run the installed program with a folder that is gone a minute later.
    #[test]
    fn a_folder_for_a_test_never_gets_into_the_entry() {
        let copies = Copies::new("test");
        for program in [copies.add("copy"), copies.install("setup")] {
            let test = with_data(&program, copies.0.join("elsewhere"));
            assert_eq!(judge(Some(&plain(&program)), &test, Kind::Separate), Entry::Off);
        }
        let setup = copies.install("setup");
        assert_eq!(judge(Some(&plain(&setup)), &portable(&setup), Kind::Separate), Entry::Off);
    }

    /// Folders with what looks like copies of the program, removed at the end.
    struct Copies(PathBuf);

    impl Copies {
        fn new(test: &str) -> Copies {
            let name = format!("copyard-autostart-{test}-{}", std::process::id());
            Copies(env::temp_dir().join(name))
        }

        fn add(&self, name: &str) -> PathBuf {
            let program = self.0.join(name).join("copyard.exe");
            fs::create_dir_all(self.0.join(name)).unwrap();
            fs::write(&program, "").unwrap();
            program
        }

        fn install(&self, name: &str) -> PathBuf {
            let program = self.add(name);
            fs::write(program.with_file_name(UNINSTALLER), "").unwrap();
            program
        }
    }

    impl Drop for Copies {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_copy_takes_the_place_of_one_that_is_gone_or_older() {
        let copies = Copies::new("place");
        let gone = copies.0.join("gone").join("copyard.exe");
        let (old, new) = (copies.add("old"), copies.add("new"));
        let (old_setup, new_setup) = (copies.install("old setup"), copies.install("new setup"));

        let usual = |other: &Path, this: &Path| judge(Some(&plain(other)), &plain(this), Kind::Usual);
        assert_eq!(usual(&gone, &new), Entry::Outdated);
        assert_eq!(usual(&old, &new), Entry::Outdated);
        assert_eq!(usual(&old, &new_setup), Entry::Outdated);
        assert_eq!(usual(&old_setup, &new_setup), Entry::Outdated);
        // This one may only be there for a look at it.
        assert_eq!(usual(&old_setup, &new), Entry::On);
        fs::remove_file(&old_setup).unwrap();
        assert_eq!(usual(&old_setup, &new), Entry::Outdated);
        assert_eq!(judge(None, &plain(&new), Kind::Usual), Entry::Off);
        // The user installed Copyard after trying the portable copy.
        assert_eq!(judge(Some(&portable(&old)), &plain(&new_setup), Kind::Usual), Entry::Outdated);
    }

    #[test]
    fn some_copies_never_take_the_place_of_another() {
        let copies = Copies::new("guest");
        let gone = copies.0.join("gone").join("copyard.exe");
        let (old, new) = (copies.add("old"), copies.add("new"));
        assert!(is_temporary(&new));
        assert!(!is_temporary(copies.0.parent().unwrap().parent().unwrap()));

        let guest = |other: &Path, kind| judge(Some(&plain(other)), &plain(&new), kind);
        assert_eq!(guest(&old, Kind::Passing), Entry::On);
        assert_eq!(guest(&gone, Kind::Passing), Entry::Off);
        assert_eq!(guest(&old, Kind::Separate), Entry::Off);
        assert_eq!(guest(&gone, Kind::Separate), Entry::Off);
    }

    #[test]
    fn a_program_has_more_than_one_path() {
        let copies = Copies::new("path");
        let program = copies.add("copy");
        let shouted = PathBuf::from(program.as_os_str().to_ascii_uppercase());
        let detour = copies.0.join("copy").join("..").join("copy").join("copyard.exe");
        for path in [&program, &shouted, &detour] {
            for kind in [Kind::Usual, Kind::Passing, Kind::Separate] {
                let entry = judge(Some(&plain(path)), &plain(&program), kind);
                assert_eq!(entry, Entry::On, "{path:?} {kind:?}");
            }
        }
    }
}
