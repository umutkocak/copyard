//! Texts that are put into the history by hand instead of being copied.

use serde::{Deserialize, Serialize};

use super::{
    Ingested, Result, Store,
    content::Content,
    ingest::{self, Origin},
};
use crate::{
    Capture, ClipRow, GroupId, Millis, SourceApp,
    assistants::Access,
    settings::{self, Settings},
};

/// A text for the history, from the command line or from an assistant.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewClip {
    pub text: String,
    pub title: Option<String>,
    pub folder: Option<GroupId>,
    /// The name of the assistant it comes from.
    pub assistant: Option<String>,
    pub at: Millis,
}

impl NewClip {
    fn source(&self) -> Option<SourceApp> {
        let name = self.assistant.as_deref()?.trim();
        (!name.is_empty())
            .then(|| SourceApp { key: format!("assistant:{}", name.to_lowercase()), name: name.to_owned() })
    }
}

impl Store {
    /// Stores a text with its title and folder. The switches for what is recorded do not
    /// matter, because the user asked for this one; the limits do.
    ///
    /// A text that is there already moves to the top, and keeps the title and the folder it
    /// has unless it gets new ones. An assistant only gives them to a clip that has none.
    pub fn save(&mut self, clip: &NewClip, settings: &Settings) -> Result<Ingested> {
        if let Some(folder) = clip.folder {
            self.expect_group(folder)?;
        }
        let text = clip.text.replace("\r\n", "\n");
        let capture = Capture { source: clip.source(), ..Capture::text(&text, clip.at) };
        let limits = settings::Capture { text: true, ..settings.capture.clone() };
        let stored = match clip.assistant {
            None => self.ingest(&capture, &limits)?,
            Some(_) => self.ingest_with(&capture, &limits, |store, content, origin| {
                store.keep_for_assistant(content, origin, settings)
            })?,
        };
        let (row, is_new) = match stored {
            Ingested::Added(row) => (row, true),
            Ingested::Bumped(row) => (row, false),
            skipped => return Ok(skipped),
        };
        let may_change = is_new || clip.assistant.is_none();
        let title = clip.title.as_deref().filter(|title| !title.trim().is_empty());
        if let Some(title) = title.filter(|_| may_change || row.title.is_none()) {
            self.set_title(row.id, title)?;
        }
        if clip.folder.is_some() && (may_change || row.group.is_none()) {
            self.set_group(&[row.id], clip.folder)?;
        }
        let row = self.row(row.id)?;
        Ok(if is_new { Ingested::Added(row) } else { Ingested::Bumped(row) })
    }

    /// Adds a clip, or moves one with the same text to the top, if the assistant may see it.
    /// The app and the page it was copied from stay, because an assistant changes no clip.
    ///
    /// A hidden clip with the same text stays where it is, and the text is there twice then.
    /// With the number of a clip that is there already, the assistant would learn of it.
    fn keep_for_assistant(
        &mut self,
        content: &Content<'_>,
        origin: &Origin<'_>,
        settings: &Settings,
    ) -> Result<(ClipRow, bool)> {
        let access = Access::new(self, settings)?;
        let known =
            ingest::find_all_same(&self.conn, content)?.into_iter().find(|id| access.clip(*id).is_ok());
        let id = match known {
            Some(id) => {
                let transaction = self.conn.transaction()?;
                ingest::move_up(&transaction, id, origin.at)?;
                transaction.commit()?;
                id
            }
            None => self.add(content, origin)?,
        };
        Ok((self.row(id)?, known.is_none()))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{SkipReason, StoreError, tests::check},
        *,
    };
    use crate::GroupColor;

    #[test]
    fn a_text_gets_its_title_folder_and_source() {
        let mut store = Store::in_memory().unwrap();
        let folder = store.add_group("Work", GroupColor::Blue, None).unwrap();
        let mut settings = Settings::default();
        settings.capture.text = false;
        let clip = NewClip {
            text: "ship\r\non Friday".to_owned(),
            title: Some(" Plan ".to_owned()),
            folder: Some(folder),
            assistant: Some("Claude Code".to_owned()),
            at: 7,
        };
        let Ingested::Added(row) = store.save(&clip, &settings).unwrap() else { panic!() };
        assert_eq!((row.title.as_deref(), row.group, row.used_at), (Some("Plan"), Some(folder), 7));
        assert_eq!(store.text(row.id).unwrap(), "ship\non Friday");
        let app = &store.apps().unwrap()[0];
        assert_eq!((&*app.key, &*app.name), ("assistant:claude code", "Claude Code"));

        let again = NewClip { text: clip.text, at: 9, ..NewClip::default() };
        let Ingested::Bumped(row) = store.save(&again, &settings).unwrap() else { panic!() };
        assert_eq!((row.title.as_deref(), row.group, row.used_at), (Some("Plan"), Some(folder), 9));
        check(&store);
    }

    #[test]
    fn an_assistant_changes_no_clip_that_is_there() {
        let mut store = Store::in_memory().unwrap();
        let settings = Settings::default();
        let [private, shared] =
            ["Private", "Shared"].map(|name| store.add_group(name, GroupColor::Blue, None).unwrap());
        let copied = Capture {
            source: Some(SourceApp { key: "browser".to_owned(), name: "Browser".to_owned() }),
            source_url: Some("https://example.com/rent".to_owned()),
            ..Capture::text("TR33 0006 1005", 1)
        };
        let Ingested::Added(mine) = store.ingest(&copied, &settings.capture).unwrap() else { panic!() };
        store.set_title(mine.id, "IBAN of the landlord").unwrap();
        store.set_group(&[mine.id], Some(private)).unwrap();
        let mine = store.row(mine.id).unwrap();

        let theirs = NewClip {
            text: "TR33 0006 1005".to_owned(),
            title: Some("From the web page".to_owned()),
            folder: Some(shared),
            assistant: Some("Claude".to_owned()),
            at: 2,
        };
        let stored = store.save(&theirs, &settings).unwrap();
        assert_eq!(stored, Ingested::Bumped(ClipRow { copied_at: 2, used_at: 2, ..mine.clone() }));
        assert_eq!(store.detail(mine.id).unwrap().source_url.as_deref(), Some("https://example.com/rent"));
        check(&store);
    }

    #[test]
    fn an_assistant_gives_a_clip_the_title_and_the_folder_it_lacks() {
        let mut store = Store::in_memory().unwrap();
        let settings = Settings::default();
        let folder = store.add_group("Work", GroupColor::Blue, None).unwrap();
        let copied = Capture::text("ship on Friday", 1);
        let Ingested::Added(mine) = store.ingest(&copied, &settings.capture).unwrap() else { panic!() };
        let theirs = NewClip {
            text: "ship on Friday".to_owned(),
            title: Some("Plan".to_owned()),
            folder: Some(folder),
            assistant: Some("Claude".to_owned()),
            at: 2,
        };
        let Ingested::Bumped(row) = store.save(&theirs, &settings).unwrap() else { panic!() };
        assert_eq!((row.id, row.title.as_deref(), row.group), (mine.id, Some("Plan"), Some(folder)));
    }

    #[test]
    fn an_assistant_does_not_learn_that_a_hidden_clip_has_the_same_text() {
        let mut store = Store::in_memory().unwrap();
        let mut settings = Settings::default();
        let copied = Capture {
            source: Some(SourceApp { key: "bank".to_owned(), name: "Bank".to_owned() }),
            ..Capture::text("4711", 1)
        };
        let Ingested::Added(hidden) = store.ingest(&copied, &settings.capture).unwrap() else { panic!() };
        store.set_title(hidden.id, "Code of the safe").unwrap();
        settings.capture.ignored_apps.push("bank".to_owned());
        let before = store.row(hidden.id).unwrap();

        let theirs =
            NewClip { text: "4711".to_owned(), assistant: Some(String::new()), at: 2, ..NewClip::default() };
        let Ingested::Added(row) = store.save(&theirs, &settings).unwrap() else { panic!() };
        assert_eq!((row.id > hidden.id, row.title), (true, None));
        assert_eq!(store.row(hidden.id).unwrap(), before);
        // The second time it is the clip that the assistant knows.
        let again = NewClip { at: 3, ..theirs };
        let Ingested::Bumped(known) = store.save(&again, &settings).unwrap() else { panic!() };
        assert_eq!(known.id, row.id);
        assert!(Access::new(&store, &settings).unwrap().clip(hidden.id).is_err());
        check(&store);
    }

    #[test]
    fn what_cannot_be_kept_is_not_kept() {
        let mut store = Store::in_memory().unwrap();
        let settings = Settings::default();
        let empty = NewClip { text: "  \n".to_owned(), ..NewClip::default() };
        assert_eq!(store.save(&empty, &settings).unwrap(), Ingested::Skipped(SkipReason::Empty));
        let lost = NewClip { text: "a".to_owned(), folder: Some(GroupId(4)), ..NewClip::default() };
        assert!(matches!(store.save(&lost, &settings), Err(StoreError::Missing)));
        assert_eq!(store.counts().unwrap().all, 0);
    }
}
