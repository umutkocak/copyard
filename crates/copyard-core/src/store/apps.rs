//! The applications clips were copied from.

use rusqlite::{Connection, OptionalExtension};

use super::{Result, Store};
use crate::{App, AppId, SourceApp};

/// The id of an app, which gets one when it is seen for the first time. Its newest name
/// replaces the old one.
pub(super) fn remember(conn: &Connection, app: &SourceApp) -> Result<i64> {
    let known: Option<(i64, String)> = conn
        .prepare_cached("SELECT id, name FROM apps WHERE key = ?")?
        .query_row([&app.key], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((id, name)) = known else {
        conn.execute("INSERT INTO apps (key, name) VALUES (?, ?)", (&app.key, &app.name))?;
        return Ok(conn.last_insert_rowid());
    };
    if name != app.name {
        conn.execute("UPDATE apps SET name = ? WHERE id = ?", (&app.name, id))?;
    }
    Ok(id)
}

impl Store {
    /// Every app clips ever came from, the ones with the most clips first.
    pub fn apps(&self) -> Result<Vec<App>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, key, name, ifnull(clips, 0) AS count
             FROM apps LEFT JOIN (SELECT app, sum(clips) AS clips FROM tallies GROUP BY app)
                 ON app = id
             ORDER BY count DESC, name, id",
        )?;
        let apps = statement.query_map([], |row| {
            let id = AppId(row.get(0)?);
            Ok(App { id, key: row.get(1)?, name: row.get(2)?, count: row.get(3)? })
        })?;
        Ok(apps.collect::<rusqlite::Result<_>>()?)
    }

    /// Whether an icon is stored for this application key, so the platform layer only
    /// has to extract it once.
    pub fn has_app_icon(&self, key: &str) -> Result<bool> {
        let mut statement =
            self.conn.prepare_cached("SELECT 1 FROM apps WHERE key = ? AND icon IS NOT NULL")?;
        Ok(statement.exists([key])?)
    }

    pub fn set_app_icon(&mut self, app: &SourceApp, png: &[u8]) -> Result<AppId> {
        let transaction = self.conn.transaction()?;
        let id = remember(&transaction, app)?;
        transaction.execute("UPDATE apps SET icon = ? WHERE id = ?", (png, id))?;
        transaction.commit()?;
        Ok(AppId(id))
    }

    pub fn app_icon(&self, id: AppId) -> Result<Option<Vec<u8>>> {
        let icon = self
            .conn
            .prepare_cached("SELECT icon FROM apps WHERE id = ?")?
            .query_row([id.0], |row| row.get(0))
            .optional()?;
        Ok(icon.flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{app, stored},
        *,
    };
    use crate::Capture;

    #[test]
    fn apps_are_known_by_their_key() {
        let mut store = Store::in_memory().unwrap();
        for (text, name) in [("one", "Old name"), ("two", "New name")] {
            let mut copied = Capture::text(text, 1);
            copied.source = Some(app("mail", name));
            stored(&mut store, &copied);
        }
        store.set_app_icon(&app("chat", "Chat"), b"png").unwrap();

        let apps = store.apps().unwrap();
        let found: Vec<_> = apps.iter().map(|app| (&*app.key, &*app.name, app.count)).collect();
        assert_eq!(found, [("mail", "New name", 2), ("chat", "Chat", 0)]);
    }

    #[test]
    fn an_app_without_a_key_is_no_app() {
        let mut store = Store::in_memory().unwrap();
        let mut copied = Capture::text("text", 1);
        copied.source = Some(app("", "?"));
        assert_eq!(stored(&mut store, &copied).app, None);
        assert_eq!(store.apps().unwrap(), []);
    }

    #[test]
    fn an_icon_is_stored_once_for_an_app() {
        let mut store = Store::in_memory().unwrap();
        let mail = app("mail", "Mail");
        assert!(!store.has_app_icon("mail").unwrap());
        let mut copied = Capture::text("text", 1);
        copied.source = Some(mail.clone());
        let id = stored(&mut store, &copied).app.unwrap();
        assert!(!store.has_app_icon("mail").unwrap());
        assert_eq!(store.app_icon(id).unwrap(), None);

        assert_eq!(store.set_app_icon(&mail, b"png").unwrap(), id);
        assert!(store.has_app_icon("mail").unwrap());
        assert_eq!(store.app_icon(id).unwrap().unwrap(), b"png");
        assert_eq!(store.app_icon(AppId(99)).unwrap(), None);
    }
}
