//! The clip database.
//!
//! One SQLite file in WAL mode. [`Store`] owns the connection; the app keeps one for
//! writing on its worker thread and a second one, from [`Store::open_reader`], for lists.
//!
//! Next to the file is a folder for large content, one file each. A store in memory keeps
//! everything in its tables.

use std::{cell::RefCell, fs, io, path::Path, time::Duration};

use rusqlite::{Connection, OpenFlags, TransactionBehavior};

use crate::{ClipId, ClipRow, t};
use blobs::Blobs;
pub use close::Close;

mod apps;
mod blobs;
mod change;
mod cleanup;
mod close;
mod content;
mod export;
mod filter;
mod find;
mod groups;
mod habits;
mod import;
mod ingest;
mod list;
mod payloads;
mod picture;
mod preview;
mod read;
mod save;
mod schema;
pub mod sync;
#[cfg(test)]
pub(crate) mod tests;
mod texts;
mod topics;

pub use export::Leaver;
pub use groups::DeletedGroup;
pub use import::{Arrived, NewFolder, Newcomer, Prepared, Preparer};
pub(crate) use picture::MAX_PIXELS;

const DATABASE: &str = "clips.db";
const BLOBS: &str = "blobs";

/// How long a connection waits for another one to finish.
const PATIENCE: Duration = Duration::from_secs(5);

/// SQLite keeps this many statements ready to run again.
const STATEMENTS: usize = 64;

/// `auto_vacuum` has to come before the first table. `synchronous = NORMAL` can lose the
/// last few copies in a power cut, but never damages the file. `secure_delete` overwrites
/// what was deleted, and `temp_store` keeps clips out of temporary files.
const WRITER: &str = "
    PRAGMA auto_vacuum = INCREMENTAL;
    PRAGMA journal_mode = WAL;
    PRAGMA synchronous = NORMAL;
    PRAGMA foreign_keys = ON;
    PRAGMA secure_delete = ON;
    PRAGMA temp_store = MEMORY;";

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{}", t!("the clip database could not be used: {error}", error = .0))]
    Database(#[from] rusqlite::Error),
    #[error("{}", t!("a clip file could not be read or written: {error}", error = .0))]
    File(#[from] io::Error),
    #[error("{}", t!("the image could not be decoded: {error}", error = .0))]
    Image(#[from] image::ImageError),
    #[error("{}", t!("this clip no longer exists"))]
    Missing,
    #[error("{}", t!("this database was written by a newer version of Copyard"))]
    TooNew,
    /// Only a reader says this. [`Store::open`] brings the database up to date.
    #[error("{}", t!("this database was written by an older version of Copyard"))]
    TooOld,
}

impl StoreError {
    /// The database file itself is damaged, so trying again will not help.
    pub fn is_corrupt(&self) -> bool {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match self {
            StoreError::Database(error) => {
                matches!(error.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase))
            }
            _ => false,
        }
    }

    /// Another program holds the files, or the user may not change them.
    pub fn is_denied(&self) -> bool {
        use io::ErrorKind::{PermissionDenied, ReadOnlyFilesystem, ResourceBusy};
        use rusqlite::ErrorCode::{self, CannotOpen, DatabaseBusy, DatabaseLocked, ReadOnly};
        match self {
            StoreError::Database(error) => {
                let codes = [CannotOpen, DatabaseBusy, DatabaseLocked, ErrorCode::PermissionDenied, ReadOnly];
                error.sqlite_error_code().is_some_and(|code| codes.contains(&code))
            }
            StoreError::File(error) => {
                matches!(error.kind(), PermissionDenied | ReadOnlyFilesystem | ResourceBusy)
            }
            _ => false,
        }
    }

    pub fn is_disk_full(&self) -> bool {
        use io::ErrorKind::{QuotaExceeded, StorageFull};
        match self {
            StoreError::Database(error) => {
                error.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull)
                    // No room for the small file that the connections share.
                    || error.sqlite_extended_error_code() == Some(rusqlite::ffi::SQLITE_IOERR_SHMSIZE)
            }
            StoreError::File(error) => matches!(error.kind(), QuotaExceeded | StorageFull),
            _ => false,
        }
    }
}

pub use save::NewClip;

pub type Result<T> = std::result::Result<T, StoreError>;

/// What happened to a capture.
#[derive(Clone, Debug, PartialEq)]
pub enum Ingested {
    /// Stored as a new clip.
    Added(ClipRow),
    /// The same content was already there; that clip moved to the top and kept its
    /// title, group and pin.
    Bumped(ClipRow),
    Skipped(SkipReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// Nothing but whitespace, or no format we store.
    Empty,
    /// The user turned this type off.
    TypeOff,
    TooLarge,
    /// It looks like a secret and the user asked not to keep those.
    Secret,
}

/// Clips removed by [`Store::prune`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pruned {
    pub clips: Vec<ClipId>,
    pub bytes: u64,
}

/// All clips, groups, rules and apps.
///
/// A deleted clip counts as [`StoreError::Missing`] until it is restored. Changes to
/// several clips at once leave out the ones that do not exist.
pub struct Store {
    conn: Connection,
    blobs: Blobs,
    searches: RefCell<find::Cache>,
}

impl Store {
    /// Opens or creates the database in `dir` and brings its schema up to date.
    pub fn open(dir: &Path) -> Result<Store> {
        fs::create_dir_all(dir)?;
        let conn = Connection::open(dir.join(DATABASE))?;
        conn.busy_timeout(PATIENCE)?;
        schema::refuse_newer(&conn)?;
        let store = Store::writer(conn, Blobs::new(Some(dir.join(BLOBS))))?;
        store.remove_orphans()?;
        Ok(store)
    }

    /// A store that lives in memory, for tests and demos.
    pub fn in_memory() -> Result<Store> {
        Store::writer(Connection::open_in_memory()?, Blobs::new(None))
    }

    /// A second connection to the same database that never writes.
    ///
    /// [`Store::open`] has to come first, because this one cannot create anything.
    pub fn open_reader(dir: &Path) -> Result<Store> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(dir.join(DATABASE), flags)?;
        conn.busy_timeout(PATIENCE)?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        schema::require_current(&conn)?;
        Ok(Store::new(conn, Blobs::new(Some(dir.join(BLOBS)))))
    }

    fn writer(mut conn: Connection, blobs: Blobs) -> Result<Store> {
        conn.execute_batch(WRITER)?;
        // Another process may be writing. SQLite only waits for it at the start of a transaction
        // that is going to write, not when one that began with reading wants to write.
        conn.set_transaction_behavior(TransactionBehavior::Immediate);
        schema::migrate(&mut conn)?;
        Ok(Store::new(conn, blobs))
    }

    fn new(conn: Connection, blobs: Blobs) -> Store {
        conn.set_prepared_statement_cache_capacity(STATEMENTS);
        Store { conn, blobs, searches: RefCell::default() }
    }
}
