//! Reading the databases of other programs without leaving a trace next to them.

use std::{
    env, fs,
    io::{self, Read},
    ops::Deref,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use rusqlite::{Connection, OpenFlags, Row, config::DbConfig, types::ValueRef};

use super::Result;
use crate::Millis;

const MAGIC: &[u8] = b"SQLite format 3\0";

/// How long to wait for the other program to finish what it is writing.
const PATIENCE: Duration = Duration::from_secs(5);

/// Dates before the year 2001 in seconds would be before 1971 in milliseconds.
const SMALLEST_MILLIS: i64 = 100_000_000_000;

/// How the names of our copies begin.
const COPY: &str = "copyard-import-";

/// Until then a copy may belong to an import that is still running.
const IN_USE: Duration = Duration::from_secs(60 * 60);

/// A connection that only reads.
pub struct Foreign {
    // Closed before the copy it reads is removed.
    conn: Connection,
    _copy: Option<Copy>,
}

impl Deref for Foreign {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        &self.conn
    }
}

pub fn is_database(path: &Path) -> io::Result<bool> {
    Ok(header(path)?.starts_with(MAGIC))
}

/// Opens a database, also while another program is using it.
///
/// With a write-ahead log even a reader would make an index file next to the database, unless
/// it is there. Without a running program there are two ways around that: when the log is
/// empty the database can be read as a file nobody changes, otherwise both are copied.
pub fn open(path: &Path) -> Result<Foreign> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let has_log = header(path)?.get(18..20).is_some_and(|versions| versions.contains(&2));
    let (log, index) = (beside(path, "-wal"), beside(path, "-shm"));
    let (conn, copy) = if !has_log || index.exists() {
        (Connection::open_with_flags(path, flags)?, None)
    } else if log.metadata().is_ok_and(|log| log.len() > 0) {
        let copy = Copy::of(path, &log)?;
        (Connection::open(copy.0.join("copy.db"))?, Some(copy))
    } else {
        (Connection::open_with_flags(immutable(path), flags | OpenFlags::SQLITE_OPEN_URI)?, None)
    };
    conn.busy_timeout(PATIENCE)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    // The file can come from anywhere, so nothing in it may do more than hold data.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    conn.pragma_update(None, "query_only", true)?;
    Ok(Foreign { conn, _copy: copy })
}

fn header(path: &Path) -> io::Result<Vec<u8>> {
    let mut start = Vec::new();
    fs::File::open(path)?.take(100).read_to_end(&mut start)?;
    Ok(start)
}

/// The path of a file SQLite keeps next to the database.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

fn immutable(path: &Path) -> String {
    let mut uri = "file:".to_owned();
    let path = path.to_string_lossy();
    // Windows paths begin with a drive or, in a network, with two slashes.
    let path = if cfg!(windows) { path.replace('\\', "/") } else { path.into_owned() };
    if !path.starts_with('/') {
        uri.push('/');
    } else if path.starts_with("//") {
        uri.push_str("//");
    }
    for c in path.chars() {
        match c {
            '%' => uri.push_str("%25"),
            '?' => uri.push_str("%3f"),
            '#' => uri.push_str("%23"),
            c => uri.push(c),
        }
    }
    uri + "?immutable=1"
}

/// A copy of a database in the folder for temporary files, removed when it is dropped.
struct Copy(PathBuf);

impl Copy {
    fn of(path: &Path, log: &Path) -> io::Result<Copy> {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let copy = Copy(env::temp_dir().join(format!("{COPY}{}-{number}", process::id())));
        fs::create_dir_all(&copy.0)?;
        // On Linux everyone shares the temporary folder.
        #[cfg(unix)]
        fs::set_permissions(&copy.0, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
        fs::copy(path, copy.0.join("copy.db"))?;
        fs::copy(log, copy.0.join("copy.db-wal"))?;
        Ok(copy)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            log::warn!("a copy of a database stays in the temporary folder: {error}");
        }
    }
}

/// Removes the copies of imports that did not come to their end, because Copyard quit.
pub fn remove_leftovers() {
    remove_copies(&env::temp_dir(), IN_USE);
}

fn remove_copies(folder: &Path, age: Duration) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_copy = entry.file_name().to_string_lossy().starts_with(COPY);
        if is_copy && is_older(&entry, age) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn is_older(entry: &fs::DirEntry, age: Duration) -> bool {
    let changed = entry.metadata().and_then(|metadata| metadata.modified());
    changed.is_ok_and(|changed| changed.elapsed().is_ok_and(|passed| passed >= age))
}

pub fn has_columns(conn: &Connection, table: &str, columns: &[&str]) -> bool {
    let Ok(mut statement) = conn.prepare("SELECT name FROM pragma_table_info(?)") else { return false };
    let Ok(names) = statement.query_map([table], |row| row.get::<_, String>(0)) else { return false };
    let names: Vec<String> = names.flatten().collect();
    columns.iter().all(|column| names.iter().any(|name| name.eq_ignore_ascii_case(column)))
}

/// A number, however it was stored. Zero stands for nothing.
pub fn number(row: &Row<'_>, column: &str) -> i64 {
    match row.get_ref(column) {
        Ok(ValueRef::Integer(number)) => number,
        Ok(ValueRef::Real(number)) => number as i64,
        Ok(ValueRef::Text(text)) => {
            std::str::from_utf8(text).ok().and_then(|text| text.trim().parse().ok()).unwrap_or(0)
        }
        _ => 0,
    }
}

/// A text, unless there is nothing to read in it.
pub fn text(row: &Row<'_>, column: &str) -> Option<String> {
    let text = match row.get_ref(column).ok()? {
        ValueRef::Text(bytes) | ValueRef::Blob(bytes) => String::from_utf8_lossy(bytes).into_owned(),
        ValueRef::Integer(number) => number.to_string(),
        ValueRef::Real(number) => number.to_string(),
        ValueRef::Null => return None,
    };
    (!text.trim().is_empty()).then_some(text)
}

/// Seconds or milliseconds since 1970 as milliseconds, `None` for nothing.
pub fn time(number: i64) -> Option<Millis> {
    match number {
        ..=0 => None,
        1..SMALLEST_MILLIS => Some(number * 1000),
        _ => Some(number),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Folder;

    fn names(folder: &Folder) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn write(path: &Path, mode: &str) -> Connection {
        let conn = Connection::open(path).unwrap();
        conn.pragma_update(None, "journal_mode", mode).unwrap();
        conn.execute_batch("CREATE TABLE a (x); INSERT INTO a VALUES (7);").unwrap();
        conn
    }

    fn read(path: &Path) -> i64 {
        open(path).unwrap().query_row("SELECT sum(x) FROM a", [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn reading_leaves_no_trace() {
        for mode in ["DELETE", "WAL"] {
            let folder = Folder::new();
            let path =
                folder.path().join("Masaüstü %20#1?.db".replace('?', if cfg!(windows) { "" } else { "?" }));
            let writer = write(&path, mode);
            // The other program is running.
            let before = names(&folder);
            assert_eq!((read(&path), names(&folder)), (7, before), "{mode}");
            writer.execute("INSERT INTO a VALUES (1)", []).unwrap();
            assert_eq!(read(&path), 8);
            drop(writer);
            // It is not running any more.
            let before = (names(&folder), fs::read(&path).unwrap());
            assert_eq!(before.0.len(), 1);
            assert_eq!(read(&path), 8);
            assert!((names(&folder), fs::read(&path).unwrap()) == before, "{mode}");
        }
    }

    #[test]
    fn a_log_that_was_left_behind_is_read_from_a_copy() {
        let (folder, left) = (Folder::new(), Folder::new());
        let writer = write(&folder.path().join("a.db"), "WAL");
        for name in ["a.db", "a.db-wal"] {
            fs::copy(folder.path().join(name), left.path().join(name)).unwrap();
        }
        drop(writer);
        let copy = {
            let database = open(&left.path().join("a.db")).unwrap();
            assert_eq!(database.query_row("SELECT x FROM a", [], |row| row.get::<_, i64>(0)).unwrap(), 7);
            database._copy.as_ref().unwrap().0.clone()
        };
        assert!(!copy.exists());
        assert_eq!(names(&left), ["a.db", "a.db-wal"]);
    }

    #[test]
    fn copies_that_were_left_behind_go() {
        let folder = Folder::new();
        for name in ["copyard-import-7-0", "another"] {
            fs::create_dir(folder.path().join(name)).unwrap();
            fs::write(folder.path().join(name).join("copy.db"), "clips").unwrap();
        }
        remove_copies(folder.path(), IN_USE);
        assert_eq!(names(&folder), ["another", "copyard-import-7-0"]);
        remove_copies(folder.path(), Duration::ZERO);
        assert_eq!(names(&folder), ["another"]);
    }

    #[test]
    fn nothing_can_be_written() {
        let folder = Folder::new();
        let path = folder.path().join("a.db");
        drop(write(&path, "DELETE"));
        assert!(open(&path).unwrap().execute("INSERT INTO a VALUES (1)", []).is_err());
        assert!(is_database(&path).unwrap());
        fs::write(folder.path().join("b.db"), "no").unwrap();
        assert!(!is_database(&folder.path().join("b.db")).unwrap());
    }

    #[test]
    fn seconds_and_milliseconds_are_told_apart() {
        assert_eq!(time(1_798_200_000), Some(1_798_200_000_000));
        assert_eq!(time(1_798_200_000_123), Some(1_798_200_000_123));
        assert_eq!((time(0), time(-5)), (None, None));
    }
}
