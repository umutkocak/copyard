//! The version of a database file, and how an older file becomes a current one.

use rusqlite::{Connection, config::DbConfig};

use super::{Result, StoreError};

/// Each step takes the database one version further. A new version adds a step; steps that
/// were released stay as they are.
const STEPS: &[&str] = &[
    include_str!("schema.sql"),
    include_str!("habits.sql"),
    include_str!("schema/imports.sql"),
    include_str!("schema/loose.sql"),
    include_str!("schema/topics.sql"),
    include_str!("schema/sync.sql"),
];

/// Refuses a file from a newer Copyard before anything could write to it.
pub(super) fn refuse_newer(conn: &Connection) -> Result<()> {
    if version(conn)? <= STEPS.len() {
        return Ok(());
    }
    // Closing would otherwise move changes from the log into the file.
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    Err(StoreError::TooNew)
}

/// A reader cannot bring the file up to date, so it only accepts a current one.
pub(super) fn require_current(conn: &Connection) -> Result<()> {
    refuse_newer(conn)?;
    if version(conn)? < STEPS.len() { Err(StoreError::TooOld) } else { Ok(()) }
}

pub(super) fn migrate(conn: &mut Connection) -> Result<()> {
    run(conn, STEPS)
}

fn run(conn: &mut Connection, steps: &[&str]) -> Result<()> {
    if version(conn)? == steps.len() {
        return Ok(());
    }
    let transaction = conn.transaction()?;
    // Another process may have brought it up to date while this one waited.
    let done = version(&transaction)?;
    for step in steps.get(done..).ok_or(StoreError::TooNew)? {
        transaction.execute_batch(step)?;
    }
    transaction.pragma_update(None, "user_version", steps.len() as i64)?;
    transaction.commit()?;
    Ok(())
}

fn version(conn: &Connection) -> Result<usize> {
    let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    Ok(usize::try_from(version).unwrap_or(usize::MAX))
}

#[cfg(test)]
mod tests {
    use rusqlite::TransactionBehavior;

    use super::{
        super::{
            DATABASE, Store,
            tests::{Folder, check, copy, search, write_elsewhere},
        },
        *,
    };
    use crate::{ClipId, settings::History};

    #[test]
    fn an_old_database_gets_only_the_missing_steps() {
        let mut conn = Connection::open_in_memory().unwrap();
        let first = "CREATE TABLE a (x); INSERT INTO a VALUES (1);";
        run(&mut conn, &[first]).unwrap();
        run(&mut conn, &[first, "ALTER TABLE a ADD COLUMN y DEFAULT 7;"]).unwrap();

        assert_eq!(version(&conn).unwrap(), 2);
        let row = conn.query_row("SELECT x, y FROM a", [], |row| Ok((row.get(0)?, row.get(1)?)));
        assert_eq!(row.unwrap(), (1, 7));
    }

    #[test]
    fn a_history_of_every_older_version_comes_along() {
        for steps in 1..STEPS.len() {
            let folder = Folder::new();
            let mut conn = Connection::open(folder.path().join(DATABASE)).unwrap();
            run(&mut conn, &STEPS[..steps]).unwrap();
            conn.execute_batch(
                "INSERT INTO groups (position, name, color) VALUES (0, 'Work', 1);
                 INSERT INTO clips (hash, kind, group_id, copied_at, used_at, size, chars, lines, files,
                     rich, sensitive, preview) VALUES (x'01', 0, 1, 1, 2, 3, 3, 1, 0, 0, 0, 'old');
                 INSERT INTO payloads VALUES (1, 0, 'text/plain', 3, CAST('old' AS BLOB), NULL);
                 INSERT INTO texts VALUES (1, 'old', '');
                 INSERT INTO search (rowid, body, extra) VALUES (1, 'old', '');",
            )
            .unwrap();
            drop(conn);

            let mut store = Store::open(folder.path()).unwrap();
            check(&store);
            assert_eq!((search(&store, "old"), &*store.text(ClipId(1)).unwrap()), (vec![ClipId(1)], "old"));
            assert_eq!(store.groups().unwrap()[0].count, 1);
            let newer = copy(&mut store, "newer");
            store.set_group(&[ClipId(1)], None).unwrap();
            let one = History { max_clips: 1, ..History::default() };
            assert_eq!(store.prune(&one, 3).unwrap().clips, [newer], "from version {steps}");
        }
    }

    #[test]
    fn two_processes_can_bring_it_up_to_date_at_once() {
        let folder = Folder::new();
        let mut conn = Connection::open(folder.path().join("a.db")).unwrap();
        conn.set_transaction_behavior(TransactionBehavior::Immediate);
        let steps = ["CREATE TABLE a (x);", "ALTER TABLE a ADD COLUMN y;"];
        run(&mut conn, &steps[..1]).unwrap();

        write_elsewhere(&mut conn, "ALTER TABLE a ADD COLUMN y; PRAGMA user_version = 2; COMMIT");
        run(&mut conn, &steps).unwrap();
        assert_eq!(version(&conn).unwrap(), 2);

        conn.pragma_update(None, "user_version", 1).unwrap();
        write_elsewhere(&mut conn, "PRAGMA user_version = 3; COMMIT");
        assert!(matches!(run(&mut conn, &steps), Err(StoreError::TooNew)));
        assert_eq!(version(&conn).unwrap(), 3);
    }

    #[test]
    fn a_failing_step_changes_nothing() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert!(run(&mut conn, &["CREATE TABLE a (x);", "not SQL"]).is_err());

        assert_eq!(version(&conn).unwrap(), 0);
        assert!(conn.prepare("SELECT * FROM a").is_err());
    }
}
