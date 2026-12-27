//! Which clips are about what. See [`crate::topics`].

use rusqlite::params;

use super::{Result, Store};
use crate::{
    Kind,
    topics::{About, Knowledge, Topic},
};

/// The clips Copyard greets people with are about Copyard.
const OWN: &str = "copyard";

impl Store {
    /// Finds the topics of the newest clips nobody has looked at yet, at most `limit` of them. Returns
    /// how many there were, and whether one of them has a topic now.
    pub fn sort_by_topic(&mut self, limit: usize) -> Result<(usize, bool)> {
        let transaction = self.conn.transaction()?;
        let mut found: Vec<(i64, u8)> = Vec::new();
        {
            let mut statement = transaction.prepare_cached(
                "SELECT clips.id, clips.kind, clips.sensitive, clips.title, clips.note,
                     substr(texts.body, 1, 8000), apps.key, apps.name, clips.source_url
                 FROM clips LEFT JOIN texts ON texts.clip = clips.id LEFT JOIN apps ON apps.id = clips.app
                 WHERE clips.deleted_at IS NULL AND clips.topic IS NULL ORDER BY clips.id DESC LIMIT ?",
            )?;
            let mut rows = statement.query([limit as i64])?;
            let mut knowledge = None;
            while let Some(row) = rows.next()? {
                let knowledge = knowledge.get_or_insert_with(Knowledge::load);
                let text = |column: usize| row.get::<_, Option<String>>(column);
                let (title, note, body) = (text(3)?, text(4)?, text(5)?.unwrap_or_default());
                let (key, app, page) = (text(6)?, text(7)?, text(8)?);
                let kind = Kind::from_u8(row.get(1)?);
                let is_left_out = row.get::<_, bool>(2)? || key.as_deref() == Some(OWN);
                // The words of a link are its address, so nothing may stand in front of it.
                let parts = [Some(body), title, note];
                let text = parts.into_iter().flatten().collect::<Vec<_>>().join("\n");
                let about = About { kind, text: &text, app: app.as_deref(), page: page.as_deref() };
                let topic = knowledge.topic(&about).filter(|_| !is_left_out);
                found.push((row.get(0)?, topic.map_or(0, |topic| topic as u8)));
            }
        }
        for (clip, topic) in &found {
            transaction
                .prepare_cached("UPDATE clips SET topic = ?2 WHERE id = ?1")?
                .execute(params![clip, topic])?;
        }
        transaction.commit()?;
        Ok((found.len(), found.iter().any(|(_, topic)| *topic > 0)))
    }

    /// How many clips each topic has, the largest first. Topics without clips are left out.
    pub(super) fn topic_counts(&self) -> Result<Vec<(Topic, u32)>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT topic, count(*) AS clips FROM clips WHERE deleted_at IS NULL AND topic > 0
             GROUP BY topic ORDER BY clips DESC, topic",
        )?;
        let counts = statement
            .query_map([], |row| Ok((row.get::<_, u8>(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // A newer Copyard may know more topics.
        Ok(counts.into_iter().filter_map(|(topic, clips)| Some((Topic::from_u8(topic)?, clips))).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Folder;
    use crate::{
        Capture, ClipId, Format, Payload, Query, Scope, SourceApp, Store, settings, store::Ingested,
        topics::Topic,
    };

    fn copy(store: &mut Store, text: &str, app: &str, at: i64) -> ClipId {
        let capture = Capture {
            payloads: vec![Payload::new(Format::Text, text.as_bytes())],
            source: Some(SourceApp { key: app.into(), name: app.into() }),
            source_url: None,
            at,
        };
        match store.ingest(&capture, &settings::Capture::default()).unwrap() {
            Ingested::Added(row) | Ingested::Bumped(row) => row.id,
            Ingested::Skipped(reason) => panic!("{reason:?}"),
        }
    }

    fn clips(store: &Store, topic: Topic) -> Vec<ClipId> {
        let query = Query { scope: Scope::Topic(topic), ..Query::default() };
        store.page(&query, 0, 10).unwrap().rows.into_iter().map(|row| row.id).collect()
    }

    #[test]
    fn clips_find_their_topic_on_their_own() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let recipe = copy(&mut store, "2 tablespoons sugar, 3 eggs, preheat the oven", "Chrome", 1_000);
        let link = copy(&mut store, "https://github.com/umutkocak/copyard", "Chrome", 2_000);
        copy(&mut store, "see you tomorrow", "Chrome", 3_000);
        copy(&mut store, "npm install typescript", "copyard", 4_000);
        assert_eq!(store.sort_by_topic(3).unwrap().0, 3);
        assert_eq!(store.sort_by_topic(3).unwrap(), (1, true));
        assert_eq!(store.sort_by_topic(3).unwrap(), (0, false));
        assert_eq!(clips(&store, Topic::Food), [recipe]);
        assert_eq!(clips(&store, Topic::Code), [link]);
        assert_eq!(store.counts().unwrap().topics, [(Topic::Code, 1), (Topic::Food, 1)]);
    }

    #[test]
    fn a_changed_clip_is_looked_at_again() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let clip = copy(&mut store, "npm install typescript", "Chrome", 1_000);
        store.sort_by_topic(10).unwrap();
        assert_eq!(clips(&store, Topic::Code), [clip]);
        store.set_text(clip, "Rechnung vom 3. Mai, bitte bezahlen").unwrap();
        assert_eq!(store.sort_by_topic(10).unwrap(), (1, true));
        assert_eq!((clips(&store, Topic::Code), clips(&store, Topic::Money)), (vec![], vec![clip]));
    }
}
