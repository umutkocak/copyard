//! A history that turned out to be damaged. It is put aside, so Copyard still starts and
//! nothing is thrown away. The panel says where it is until somebody looked.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use copyard_core::{Store, store::Result, time};

/// A file with this name in the folder of a damaged history says that the user knows of it.
const SEEN: &str = "seen";

/// Opens the history in the folder `clips`. A damaged one makes room for a new one.
pub fn open_store(clips: &Path) -> Result<Store> {
    match Store::open(clips) {
        Err(error) if error.is_corrupt() => {
            let aside = clips.with_extension(format!("damaged-{}", time::now()));
            log::error!("{error}; the damaged files are in {}", aside.display());
            fs::rename(clips, &aside)?;
            Store::open(clips)
        }
        other => other,
    }
}

/// The newest damaged history that nobody looked at.
pub fn unseen(clips: &Path) -> Option<PathBuf> {
    let is_unseen = |path: &PathBuf| {
        let ending = path.extension().and_then(OsStr::to_str).unwrap_or_default();
        path.file_stem() == clips.file_name() && ending.starts_with("damaged-") && !path.join(SEEN).exists()
    };
    let entries = fs::read_dir(clips.parent()?).ok()?;
    entries.flatten().map(|entry| entry.path()).filter(is_unseen).max()
}

pub fn set_seen(folder: &Path) -> io::Result<()> {
    fs::write(folder.join(SEEN), "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_history_is_kept_and_told_of_until_somebody_looked() {
        let folder = std::env::temp_dir().join(format!("copyard-damaged-{}", std::process::id()));
        let clips = folder.join("clips");
        fs::create_dir_all(&clips).unwrap();
        fs::write(clips.join("clips.db"), "not a database ".repeat(100)).unwrap();
        let store = open_store(&clips).unwrap();
        assert_eq!(store.counts().unwrap().all, 0);
        drop(store);

        let damaged = unseen(&clips).unwrap();
        assert!(fs::read_to_string(damaged.join("clips.db")).unwrap().starts_with("not a database"));
        drop(open_store(&clips).unwrap());
        assert_eq!(unseen(&clips), Some(damaged.clone()), "nobody has looked yet");
        set_seen(&damaged).unwrap();
        assert_eq!(unseen(&clips), None);
        fs::remove_dir_all(folder).unwrap();
    }
}
