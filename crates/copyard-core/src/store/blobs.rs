//! Large content, one file each, in a folder next to the database.
//!
//! A file is written before the row that names it, and removed after that row is gone. A
//! crash in between leaves a file nobody names, never a row without its file. A later
//! start removes such files, once they are too old to belong to a clip that is just being
//! stored by another thread or by `copyard import`.

use std::{
    collections::HashSet,
    fs, io,
    io::{Read, Write},
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

/// Content of this size gets a file. Near 100 KB SQLite reads both equally fast:
/// <https://www.sqlite.org/intern-v-extern-blob.html>
pub(super) const MIN_SIZE: usize = 100 * 1024;

const UNFINISHED: &str = "tmp";

/// Files younger than this may still get their row.
const IN_USE: Duration = Duration::from_secs(60 * 60);

/// Where the bytes of one payload are kept.
#[derive(Debug)]
pub(super) enum Place<'a> {
    Row(&'a [u8]),
    File(String),
}

#[derive(Clone)]
pub(super) struct Blobs {
    /// `None` for a store in memory, which keeps everything in its tables.
    dir: Option<PathBuf>,
}

impl Blobs {
    pub fn new(dir: Option<PathBuf>) -> Blobs {
        Blobs { dir }
    }

    /// Writes large content to its file and says where the bytes are now.
    pub fn place<'a>(&self, data: &'a [u8]) -> io::Result<Place<'a>> {
        match &self.dir {
            Some(dir) if data.len() >= MIN_SIZE => Ok(Place::File(write(dir, data)?)),
            _ => Ok(Place::Row(data)),
        }
    }

    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        fs::read(self.path(name)?)
    }

    /// The first `size` bytes.
    pub fn read_start(&self, name: &str, size: u64) -> io::Result<Vec<u8>> {
        let mut start = Vec::new();
        fs::File::open(self.path(name)?)?.take(size).read_to_end(&mut start)?;
        Ok(start)
    }

    fn path(&self, name: &str) -> io::Result<PathBuf> {
        match &self.dir {
            Some(dir) => Ok(dir.join(name)),
            None => Err(io::ErrorKind::NotFound.into()),
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.path(name).is_ok_and(|path| path.exists())
    }

    pub fn remove(&self, names: &[String]) {
        let Some(dir) = &self.dir else { return };
        for name in names {
            remove_file(&dir.join(name));
        }
    }

    /// Removes the files no row names. Files with other names than ours stay.
    pub fn remove_orphans(&self, named: &HashSet<String>) {
        let Some(Ok(entries)) = self.dir.as_ref().map(fs::read_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_str().is_some_and(|name| is_ours(name) && !named.contains(name)) && !is_young(&entry) {
                remove_file(&entry.path());
            }
        }
    }
}

fn write(dir: &Path, data: &[u8]) -> io::Result<String> {
    let name = blake3::hash(data).to_hex().to_string();
    let path = dir.join(&name);
    if path.exists() {
        return Ok(name);
    }
    fs::create_dir_all(dir)?;
    // Another thread can be writing the same content.
    static LAST: AtomicU32 = AtomicU32::new(0);
    let number = LAST.fetch_add(1, Ordering::Relaxed);
    let unfinished = path.with_extension(format!("{}-{number}.{UNFINISHED}", process::id()));
    let written = fill(&unfinished, data).and_then(|()| fs::rename(&unfinished, &path));
    if let Err(error) = written {
        remove_file(&unfinished);
        if !path.exists() {
            return Err(error);
        }
    }
    Ok(name)
}

fn fill(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(data)?;
    // After a power cut the row could be there and the content not.
    file.sync_all()
}

fn is_young(entry: &fs::DirEntry) -> bool {
    let written = entry.metadata().and_then(|metadata| metadata.modified());
    written.is_ok_and(|written| written.elapsed().is_ok_and(|age| age < IN_USE))
}

fn remove_file(path: &Path) {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            log::warn!("a clip file stays until the next start: {error}");
        }
        _ => {}
    }
}

fn is_ours(name: &str) -> bool {
    let (hash, rest) = name.split_once('.').unwrap_or((name, UNFINISHED));
    hash.len() == 2 * blake3::OUT_LEN
        && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        && rest.rsplit('.').next() == Some(UNFINISHED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_file_names_are_cleaned_up() {
        let hash = blake3::hash(b"x").to_hex().to_string();
        assert!(is_ours(&hash));
        assert!(is_ours(&format!("{hash}.tmp")));
        assert!(is_ours(&format!("{hash}.12-3.tmp")));
        assert!(!is_ours(&format!("{hash}.png")));
        assert!(!is_ours("holiday.tmp"));
        assert!(!is_ours("notes"));
        assert!(!is_ours(&"ü".repeat(32)));
    }

    #[test]
    fn a_store_in_memory_never_writes_files() {
        let data = vec![7; MIN_SIZE];
        assert!(matches!(Blobs::new(None).place(&data), Ok(Place::Row(_))));
    }
}
