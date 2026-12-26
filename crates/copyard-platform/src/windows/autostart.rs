//! The programs Windows starts at login, kept in the registry.

use std::{
    env, fs,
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
    env::current_exe().is_ok_and(|this| Startup::of_user().starts(&this, Kind::of(&this)))
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    let startup = Startup::of_user();
    if enabled {
        let this = env::current_exe().map_err(|error| Error::System(error.to_string()))?;
        startup.add(&this)
    } else {
        startup.remove()
    }
}

/// What this copy of the program has to do with others on the same computer.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// It can take the place of another one.
    Usual,
    /// It runs from inside of a zip file, or somebody is working on it.
    Passing,
    /// It has clips of its own, and Windows would start it without them.
    Separate,
}

impl Kind {
    fn of(this: &Path) -> Kind {
        if dirs::own_data().is_some() {
            Kind::Separate
        } else if cfg!(debug_assertions) || is_temporary(this) {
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

/// `other` is the program in the entry, if there is one. An installed copy only makes room for
/// another installed one: anything else may have been started just to have a look at it.
fn judge(other: Option<&Path>, this: &Path, kind: Kind) -> Entry {
    let Some(other) = other else {
        return Entry::Off;
    };
    if is_same(other, this) {
        return Entry::On;
    }
    let is_installed = |program: &Path| program.is_file() && program.with_file_name(UNINSTALLER).is_file();
    match kind {
        Kind::Usual if !is_installed(other) || is_installed(this) => Entry::Outdated,
        Kind::Usual | Kind::Passing if other.is_file() => Entry::On,
        _ => Entry::Off,
    }
}

fn is_same(one: &Path, other: &Path) -> bool {
    one.as_os_str().eq_ignore_ascii_case(other)
        || fs::canonicalize(one).is_ok_and(|one| fs::canonicalize(other).is_ok_and(|other| one == other))
}

fn command(program: &Path) -> String {
    format!("\"{}\" --background", program.display())
}

/// The program in such a command. Whoever wrote another one had a reason for it.
fn program_in(command: &str) -> Option<PathBuf> {
    let program = command.strip_prefix('"')?.strip_suffix("\" --background")?;
    Some(program.into())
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
    fn starts(&self, this: &Path, kind: Kind) -> bool {
        match judge(self.program().as_deref(), this, kind) {
            Entry::On => true,
            Entry::Off => false,
            Entry::Outdated => self.add(this).is_ok(),
        }
    }

    /// The program in the entry, unless the user switched it off.
    fn program(&self) -> Option<PathBuf> {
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
        program_in(&String::from_utf16_lossy(&units)).filter(|_| !switched_off)
    }

    fn add(&self, program: &Path) -> Result<()> {
        let units: Vec<u16> = command(program).encode_utf16().chain([0]).collect();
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
        let starts = |program: &str| startup.starts(Path::new(program), Kind::Usual);
        let program = r"C:\Programlar\Işık\copyard.exe";
        assert!(!starts(program));
        startup.remove().unwrap();

        startup.add(Path::new(program)).unwrap();
        assert!(starts(program));

        // The folder gets another name.
        let program = r"C:\Programlar\Gölge\copyard.exe";
        assert!(starts(program));
        assert_eq!(startup.program(), Some(program.into()));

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
        startup.add(Path::new(program)).unwrap();
        assert!(starts(program));

        startup.remove().unwrap();
        assert!(!starts(program));
    }

    #[test]
    fn a_command_names_its_program() {
        let program = Path::new(r"C:\Program Files\Copyard\copyard.exe");
        let command = command(program);
        assert_eq!(command, r#""C:\Program Files\Copyard\copyard.exe" --background"#);
        assert_eq!(program_in(&command).as_deref(), Some(program));
        for own in ["", "\"", r#""C:\copyard.exe""#, r#"wscript.exe "C:\copyard.vbs""#] {
            assert_eq!(program_in(own), None, "{own}");
        }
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

        let usual = |other, this| judge(Some(other), this, Kind::Usual);
        assert_eq!(usual(&gone, &new), Entry::Outdated);
        assert_eq!(usual(&old, &new), Entry::Outdated);
        assert_eq!(usual(&old, &new_setup), Entry::Outdated);
        assert_eq!(usual(&old_setup, &new_setup), Entry::Outdated);
        // This one may only be there for a look at it.
        assert_eq!(usual(&old_setup, &new), Entry::On);
        fs::remove_file(&old_setup).unwrap();
        assert_eq!(usual(&old_setup, &new), Entry::Outdated);
        assert_eq!(judge(None, &new, Kind::Usual), Entry::Off);
    }

    #[test]
    fn some_copies_never_take_the_place_of_another() {
        let copies = Copies::new("guest");
        let gone = copies.0.join("gone").join("copyard.exe");
        let (old, new) = (copies.add("old"), copies.add("new"));
        assert!(is_temporary(&new));
        assert!(!is_temporary(copies.0.parent().unwrap().parent().unwrap()));

        assert_eq!(judge(Some(&old), &new, Kind::Passing), Entry::On);
        assert_eq!(judge(Some(&gone), &new, Kind::Passing), Entry::Off);
        assert_eq!(judge(Some(&old), &new, Kind::Separate), Entry::Off);
        assert_eq!(judge(Some(&gone), &new, Kind::Separate), Entry::Off);
    }

    #[test]
    fn a_program_has_more_than_one_path() {
        let copies = Copies::new("path");
        let program = copies.add("copy");
        let shouted = PathBuf::from(program.as_os_str().to_ascii_uppercase());
        let detour = copies.0.join("copy").join("..").join("copy").join("copyard.exe");
        for path in [&program, &shouted, &detour] {
            for kind in [Kind::Usual, Kind::Passing, Kind::Separate] {
                assert_eq!(judge(Some(path), &program, kind), Entry::On, "{path:?} {kind:?}");
            }
        }
    }
}
