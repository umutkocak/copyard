//! The part of the history an assistant may see. Everything it gets goes through here.

use std::collections::HashSet;

use crate::{
    App, AppId, ClipDetail, ClipId, ClipRow, Group, GroupId, Kind, Millis, Query, Scope, Store, StoreError,
    search, secrets, settings::Settings, store::Result,
};

/// Clips that are read at once while looking for some that may be seen.
const STEP: usize = 100;

pub struct Access<'a> {
    store: &'a Store,
    /// The chosen folders with all folders inside them. `None` means everything.
    folders: Option<HashSet<GroupId>>,
    chosen: Vec<GroupId>,
    groups: Vec<Group>,
    apps: Vec<App>,
    ignored: HashSet<AppId>,
    /// Whether Copyard looks for words in pictures.
    reads_pictures: bool,
}

impl<'a> Access<'a> {
    /// Does not look at whether assistants are allowed at all.
    pub fn new(store: &'a Store, settings: &Settings) -> Result<Access<'a>> {
        let mut groups = store.groups()?;
        let chosen = settings.assistants.folders.clone();
        let folders = chosen.as_ref().map(|chosen| with_inner(chosen, &groups));
        if let Some(folders) = &folders {
            groups.retain(|group| folders.contains(&group.id));
        }
        let is_ignored = |app: &App| settings.capture.ignored_apps.iter().any(|key| *key == *app.key);
        let (ignored, apps): (Vec<App>, Vec<App>) = store.apps()?.into_iter().partition(is_ignored);
        let ignored = ignored.into_iter().map(|app| app.id).collect();
        let reads_pictures = settings.capture.image_text;
        Ok(Access {
            store,
            folders,
            chosen: chosen.unwrap_or_default(),
            groups,
            apps,
            ignored,
            reads_pictures,
        })
    }

    fn allows(&self, row: &ClipRow) -> bool {
        !row.sensitive
            && row.app.is_none_or(|app| !self.ignored.contains(&app))
            && self.folders.as_ref().is_none_or(|folders| row.group.is_some_and(|id| folders.contains(&id)))
            && (row.kind != Kind::Image || self.allows_picture(row.id))
    }

    /// The words in a picture are only known a while after it was stored, so the row says
    /// nothing about a secret in them. All of them count: a list shows only the ones around
    /// what was looked for, and nobody recognizes a key by its second half.
    fn allows_picture(&self, picture: ClipId) -> bool {
        match self.store.image_text(picture) {
            Ok(Some(words)) => secrets::detect(&words).is_none(),
            Ok(None) => !self.reads_pictures,
            Err(_) => false,
        }
    }

    /// The folders it may see.
    pub fn folders(&self) -> &[Group] {
        &self.groups
    }

    pub fn is_limited(&self) -> bool {
        self.folders.is_some()
    }

    pub fn folder(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    /// How many clips it may see in a folder, without the folders inside. The number in
    /// [`Group`] would tell of the others.
    pub fn count(&self, folder: GroupId) -> Result<usize> {
        let query = Query { scope: Scope::Group(folder), ..Query::default() };
        let rows = self.rows(&query, usize::MAX)?;
        Ok(rows.iter().filter(|row| row.group == Some(folder)).count())
    }

    pub fn app(&self, id: AppId) -> Option<&App> {
        self.apps.iter().find(|app| app.id == id)
    }

    /// The words and filters of the search field, as far as they name what may be seen. An app
    /// without any clip of that kind is as unknown as one that was never used.
    pub fn parse(&self, words: &str, base: &Query, now: Millis) -> Query {
        let mut apps = self.apps.clone();
        loop {
            let query = search::parse(words, base, &apps, &self.groups, now);
            let named = query.app.and_then(|named| apps.iter().position(|app| app.id == named));
            match named.filter(|at| !self.sees_app(apps[*at].id)) {
                Some(hidden) => apps.remove(hidden),
                None => return query,
            };
        }
    }

    fn sees_app(&self, app: AppId) -> bool {
        let query = Query { app: Some(app), ..Query::default() };
        self.search(&query, 0, 1).is_ok_and(|(rows, _)| !rows.is_empty())
    }

    /// The newest clips that fit, and whether there are more. Never gives away that
    /// others were left out.
    pub fn search(&self, query: &Query, skip: usize, limit: usize) -> Result<(Vec<ClipRow>, bool)> {
        let wanted = skip.saturating_add(limit).saturating_add(1);
        let mut rows = Vec::new();
        if self.is_limited() && query.scope == Scope::All {
            // Much faster than walking through a long history for one small folder.
            for folder in &self.chosen {
                let query = Query { scope: Scope::Group(*folder), ..query.clone() };
                rows.extend(self.rows(&query, wanted)?);
            }
            rows.sort_by_key(|row| std::cmp::Reverse((row.used_at, row.id)));
            rows.dedup_by_key(|row| row.id);
        } else {
            rows = self.rows(query, wanted)?;
        }
        let has_more = rows.len() >= wanted;
        Ok((rows.into_iter().skip(skip).take(limit).collect(), has_more))
    }

    fn rows(&self, query: &Query, wanted: usize) -> Result<Vec<ClipRow>> {
        let mut rows = Vec::new();
        let mut offset = 0;
        while rows.len() < wanted {
            let page = self.store.page(query, offset, STEP)?.rows;
            offset += page.len();
            let is_last = page.len() < STEP;
            rows.extend(page.into_iter().filter(|row| self.allows(row)));
            if is_last {
                break;
            }
        }
        rows.truncate(wanted);
        Ok(rows)
    }

    /// One clip. A clip that may not be seen is [`StoreError::Missing`], like one that
    /// does not exist.
    pub fn clip(&self, id: ClipId) -> Result<ClipDetail> {
        let row = self.store.row(id)?;
        if !self.allows(&row) {
            return Err(StoreError::Missing);
        }
        self.store.detail(id)
    }
}

/// `chosen` and every folder inside them.
fn with_inner(chosen: &[GroupId], groups: &[Group]) -> HashSet<GroupId> {
    let mut inside: HashSet<GroupId> = chosen.iter().copied().collect();
    loop {
        let before = inside.len();
        let is_inside = |group: &&Group| group.parent.is_some_and(|parent| inside.contains(&parent));
        let inner: Vec<GroupId> = groups.iter().filter(is_inside).map(|group| group.id).collect();
        inside.extend(inner);
        if inside.len() == before {
            return inside;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Capture, Format, GroupColor, Payload, SourceApp, settings,
        store::{Ingested, tests::png},
    };

    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

    fn add(store: &mut Store, text: &str, app: &str, folder: Option<GroupId>, at: Millis) -> ClipId {
        let source = Some(SourceApp { key: app.to_lowercase(), name: app.to_owned() });
        let capture = Capture { source, ..Capture::text(text, at) };
        let Ok(Ingested::Added(row)) = store.ingest(&capture, &settings::Capture::default()) else {
            panic!()
        };
        store.set_group(&[row.id], folder).unwrap();
        row.id
    }

    /// A picture, with the words in it when they are known.
    fn add_picture(store: &mut Store, words: Option<&str>, side: u32) -> ClipId {
        let payloads = vec![Payload::new(Format::Png, png(side, side))];
        let capture = Capture { payloads, ..Capture::text("", 1) };
        let Ok(Ingested::Added(row)) = store.ingest(&capture, &settings::Capture::default()) else {
            panic!()
        };
        if let Some(words) = words {
            store.set_image_text(row.id, words).unwrap();
        }
        row.id
    }

    fn found(access: &Access<'_>, words: &str) -> Vec<ClipId> {
        let query = access.parse(words, &Query::default(), 1_000);
        access.search(&query, 0, 50).unwrap().0.iter().map(|row| row.id).collect()
    }

    #[test]
    fn secrets_and_excluded_apps_do_not_exist() {
        let mut store = Store::in_memory().unwrap();
        let note = add(&mut store, "note about the token", "Notes", None, 1);
        let secret = add(&mut store, TOKEN, "Notes", None, 2);
        let bank = add(&mut store, "note from the bank", "Bank", None, 3);
        let mut settings = Settings::default();
        settings.capture.ignored_apps.push("bank".to_owned());

        let access = Access::new(&store, &settings).unwrap();
        assert_eq!(found(&access, ""), [note]);
        assert_eq!(found(&access, "note"), [note]);
        assert_eq!(found(&access, TOKEN), []);
        assert_eq!(found(&access, "password"), []);
        assert_eq!(found(&access, "app:bank"), [], "the name of an excluded app is only a word");
        for hidden in [secret, bank, ClipId(99)] {
            assert!(matches!(access.clip(hidden), Err(StoreError::Missing)));
        }
        assert_eq!(&*access.clip(note).unwrap().text, "note about the token");
        assert!(access.apps.iter().all(|app| &*app.name != "Bank"));
    }

    #[test]
    fn a_picture_with_a_secret_is_not_even_found_by_other_words_in_it() {
        let mut store = Store::in_memory().unwrap();
        let settings_file = "Settings of the server in the office\n".repeat(12);
        let secret = add_picture(&mut store, Some(&format!("{settings_file}{TOKEN} production")), 2);
        let hike = add_picture(&mut store, Some("Weekend hike, production of the club"), 3);
        let access = Access::new(&store, &Settings::default()).unwrap();
        assert_eq!(found(&access, "production"), [hike]);
        for words in ["7710c838", "server", "type:image server"] {
            assert_eq!(found(&access, words), [], "{words}");
        }
        assert!(access.clip(secret).is_err() && access.clip(hike).is_ok());
    }

    #[test]
    fn a_picture_waits_until_its_words_were_read() {
        let mut store = Store::in_memory().unwrap();
        let picture = add_picture(&mut store, None, 2);
        let mut settings = Settings::default();
        assert_eq!(found(&Access::new(&store, &settings).unwrap(), ""), []);
        assert!(Access::new(&store, &settings).unwrap().clip(picture).is_err());
        // Nobody will read them.
        settings.capture.image_text = false;
        assert_eq!(found(&Access::new(&store, &settings).unwrap(), ""), [picture]);
        settings.capture.image_text = true;
        store.set_image_text(picture, "").unwrap();
        assert_eq!(found(&Access::new(&store, &settings).unwrap(), ""), [picture]);
    }

    #[test]
    fn numbers_and_names_do_not_tell_of_hidden_clips() {
        let mut store = Store::in_memory().unwrap();
        let work = store.add_group("Work", GroupColor::Blue, None).unwrap();
        let inner = store.add_group("Drafts", GroupColor::Blue, Some(work)).unwrap();
        let plan = add(&mut store, "plan", "Notes", Some(work), 1);
        add(&mut store, "draft", "Notes", Some(inner), 2);
        add(&mut store, TOKEN, "Vault", Some(work), 3);
        let recipes = ["soup", "bread", "cake"].map(|text| add(&mut store, text, "Notepad", None, 4));

        let mut settings = Settings::default();
        let access = Access::new(&store, &settings).unwrap();
        assert_eq!([work, inner].map(|folder| access.count(folder).unwrap()), [1, 1]);
        let app = |access: &Access<'_>, words| access.parse(words, &Query::default(), 1_000).app;
        assert_eq!((app(&access, "app:vault"), app(&access, "app:never")), (None, None));
        assert_eq!(app(&access, "app:note"), store.row(recipes[0]).unwrap().app);

        // What lies outside of the folder is as good as gone.
        settings.assistants.folders = Some(vec![work]);
        let access = Access::new(&store, &settings).unwrap();
        assert_eq!(app(&access, "app:notepad"), None);
        assert_eq!(app(&access, "app:note"), store.row(plan).unwrap().app);
    }

    #[test]
    fn only_the_chosen_folders_and_what_is_inside_them() {
        let mut store = Store::in_memory().unwrap();
        let work = store.add_group("Work", GroupColor::Blue, None).unwrap();
        let inner = store.add_group("Drafts", GroupColor::Blue, Some(work)).unwrap();
        let home = store.add_group("Home", GroupColor::Red, None).unwrap();
        let one = add(&mut store, "plan one", "Notes", Some(work), 1);
        let two = add(&mut store, "plan two", "Notes", Some(inner), 2);
        let three = add(&mut store, "plan three", "Notes", Some(home), 3);
        let four = add(&mut store, "plan four", "Notes", None, 4);

        let mut settings = Settings::default();
        settings.assistants.folders = Some(vec![inner, work]);
        let access = Access::new(&store, &settings).unwrap();
        assert_eq!(found(&access, "plan"), [two, one]);
        assert_eq!(found(&access, "in:drafts"), [two]);
        assert_eq!(found(&access, "in:home plan"), []);
        assert_eq!(access.folders().len(), 2);
        assert!(access.clip(three).is_err() && access.clip(four).is_err() && access.clip(one).is_ok());

        settings.assistants.folders = Some(Vec::new());
        let access = Access::new(&store, &settings).unwrap();
        assert_eq!((found(&access, ""), found(&access, "is:pinned")), (vec![], vec![]));
        settings.assistants.folders = Some(vec![GroupId(99)]);
        assert_eq!(found(&Access::new(&store, &settings).unwrap(), "plan"), []);
    }

    #[test]
    fn pages_go_on_behind_what_was_left_out() {
        let mut store = Store::in_memory().unwrap();
        let mut seen = Vec::new();
        for number in 0..230 {
            let app = if number % 3 == 0 { "Bank" } else { "Notes" };
            let id = add(&mut store, &format!("clip {number}"), app, None, number);
            if app == "Notes" {
                seen.insert(0, id);
            }
        }
        let mut settings = Settings::default();
        settings.capture.ignored_apps.push("bank".to_owned());
        let access = Access::new(&store, &settings).unwrap();
        let page = |skip, limit| {
            let (rows, more) = access.search(&Query::default(), skip, limit).unwrap();
            (rows.iter().map(|row| row.id).collect::<Vec<_>>(), more)
        };
        assert_eq!(page(0, 120), (seen[..120].to_vec(), true));
        assert_eq!(page(120, 120), (seen[120..].to_vec(), false));
        assert_eq!(page(0, seen.len()), (seen.clone(), false));
        assert_eq!(page(500, 5), (vec![], false));
    }
}
