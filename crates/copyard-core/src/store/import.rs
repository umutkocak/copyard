//! Clips that come from another program, from files or from an export.
//!
//! They are marked, for two reasons. An import can be taken back as a whole. And the limits
//! of the history treat it in their own way, because what was brought in on purpose must not
//! disappear an hour later: imported clips do not count towards the number and the size of
//! the history, and every age limit counts from the day of the import. A clip that is copied
//! again loses the mark and is a copy like every other.

use std::collections::HashMap;

use rusqlite::{Connection, params};

use super::{
    Result, SkipReason, Store,
    blobs::Blobs,
    content::{self, Content, Reading},
    groups,
    ingest::{self, Extras, Origin},
    payloads, texts,
};
use crate::{
    Capture, ClipId, Condition, GroupColor, GroupId, Import, ImportId, Millis, page,
    settings::Capture as Settings,
};

/// Folders deeper than this are put into the last one that is allowed.
const MAX_DEPTH: usize = 32;

/// A clip from elsewhere, with what is known about it there.
#[derive(Clone, Debug)]
pub struct Newcomer {
    pub capture: Capture,
    /// When it was last used, if that is known and later than the copy.
    pub used_at: Option<Millis>,
    pub uses: u32,
    pub title: Option<String>,
    pub note: Option<String>,
    pub pinned: bool,
    /// The names of the folders it is in, the outermost first.
    pub folder: Vec<String>,
    /// Words that were found in an image. Empty when there are none.
    pub image_text: Option<String>,
}

impl Newcomer {
    pub fn new(capture: Capture) -> Newcomer {
        Newcomer {
            capture,
            used_at: None,
            uses: 0,
            title: None,
            note: None,
            pinned: false,
            folder: Vec::new(),
            image_text: None,
        }
    }
}

/// A folder from elsewhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewFolder {
    /// Its name behind the names of the folders around it.
    pub path: Vec<String>,
    /// `None` lets Copyard choose.
    pub color: Option<GroupColor>,
    pub auto: bool,
    pub rules: Vec<Condition>,
}

/// Does the slow part of storing clips from elsewhere: recognises them, makes thumbnails and
/// writes large content to its files. Works on any thread, and on several at once.
#[derive(Clone)]
pub struct Preparer {
    blobs: Blobs,
    settings: Settings,
}

/// A clip that only has to be written into the database.
pub struct Prepared {
    clip: Newcomer,
    content: Content<'static>,
    /// Names of the files that hold the payloads of the content, `None` for small ones.
    files: Vec<Option<String>>,
    thumbnail: Option<Vec<u8>>,
}

impl Preparer {
    pub fn prepare(&self, mut clip: Newcomer) -> Result<std::result::Result<Prepared, SkipReason>> {
        let mut content = match content::read(&clip.capture, &self.settings)? {
            Reading::Content(content) => content.into_owned(),
            Reading::Skip(reason) => return Ok(Err(reason)),
        };
        // The content holds what is kept of it.
        clip.capture.payloads.clear();
        let page = clip.capture.source_url.take().filter(|_| self.settings.pages);
        clip.capture.source_url = page.and_then(|page| page::keep(&page));
        let thumbnail = match &mut content.picture {
            Some(picture) => {
                let thumbnail = picture.thumbnail()?;
                picture.forget_pixels();
                thumbnail
            }
            None => None,
        };
        let placed = payloads::place(&self.blobs, &content.payloads)?;
        let files = placed.iter().map(|placed| placed.file().map(str::to_owned)).collect();
        Ok(Ok(Prepared { clip, content, files, thumbnail }))
    }
}

/// What became of some clips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrived {
    pub added: usize,
    /// The same content was in the history already.
    pub known: usize,
}

impl Store {
    pub fn preparer(&self, settings: &Settings) -> Preparer {
        Preparer { blobs: self.blobs.clone(), settings: settings.clone() }
    }

    /// Starts an import and makes the folders it brings along, unless folders with these
    /// names are there already.
    pub fn start_import(&mut self, source: &str, folders: &[NewFolder], now: Millis) -> Result<ImportId> {
        let transaction = self.conn.transaction()?;
        transaction.execute("INSERT INTO imports (source, at) VALUES (?, ?)", (source, now))?;
        let import = ImportId(transaction.last_insert_rowid());
        let mut tree = Tree::read(&transaction)?;
        for folder in folders {
            tree.add(&transaction, folder, import)?;
        }
        transaction.commit()?;
        Ok(import)
    }

    /// Stores clips from elsewhere, all of them or, after an error, none.
    ///
    /// They keep their own times. A clip that is there already stays as it is and only gets
    /// what it does not have yet: a folder, a pin, a title or a note.
    pub fn take_over(&mut self, import: ImportId, clips: &[Prepared]) -> Result<Arrived> {
        let transaction = self.conn.transaction()?;
        let mut tree = Tree::read(&transaction)?;
        let mut arrived = Arrived::default();
        let mut unused = Vec::new();
        for clip in clips {
            let group = tree.find_or_add(&transaction, &clip.clip.folder, import)?;
            match ingest::find_same(&transaction, &clip.content)? {
                Some(id) => {
                    add_to(&transaction, id, clip, group, import)?;
                    arrived.known += 1;
                    unused.extend(clip.files.iter().flatten().cloned());
                }
                None => {
                    write_missing(&self.blobs, clip)?;
                    insert(&transaction, clip, group, import)?;
                    arrived.added += 1;
                }
            }
        }
        // The clips that were there already have their own files.
        let unused = payloads::unnamed(&transaction, unused)?;
        transaction.commit()?;
        self.blobs.remove(&unused);
        Ok(arrived)
    }

    /// Every import that still has clips, the newest first.
    pub fn imports(&self) -> Result<Vec<Import>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT imports.id, source, at, count(*) FROM imports JOIN clips ON import = imports.id
             WHERE import IS NOT NULL AND deleted_at IS NULL GROUP BY imports.id ORDER BY imports.id DESC",
        )?;
        let imports = statement.query_map([], |row| {
            Ok(Import { id: ImportId(row.get(0)?), source: row.get(1)?, at: row.get(2)?, clips: row.get(3)? })
        })?;
        Ok(imports.collect::<rusqlite::Result<_>>()?)
    }

    /// Takes an import back. Returns how many clips went.
    ///
    /// Clips that were copied again since stay, and so do the folders that something else is
    /// in by now. What the import wrote on other clips goes if nobody has changed it.
    pub fn remove_import(&mut self, import: ImportId, now: Millis) -> Result<usize> {
        let transaction = self.conn.transaction()?;
        let removed = transaction.execute(
            "UPDATE clips SET deleted_at = ?2 WHERE import = ?1 AND deleted_at IS NULL",
            (import.0, now),
        )?;
        take_back_additions(&transaction, import)?;
        remove_empty_folders(&transaction, import)?;
        transaction.commit()?;
        Ok(removed)
    }
}

/// The file of a prepared clip is gone if a clip with the same content was erased since.
fn write_missing(blobs: &Blobs, clip: &Prepared) -> Result<()> {
    for (payload, file) in clip.content.payloads.iter().zip(&clip.files) {
        if file.as_ref().is_some_and(|file| !blobs.has(file)) {
            blobs.place(&payload.data)?;
        }
    }
    Ok(())
}

fn insert(conn: &Connection, clip: &Prepared, group: Option<GroupId>, import: ImportId) -> Result<ClipId> {
    let Prepared { clip, content, files, thumbnail } = clip;
    let origin = Origin {
        app: clip.capture.source.as_ref().filter(|app| !app.key.is_empty()),
        url: clip.capture.source_url.as_deref(),
        at: clip.capture.at,
    };
    let extras = Extras {
        import: Some(import.0),
        group: group.map(|group| group.0),
        pinned: clip.pinned,
        used_at: clip.used_at.map(|used_at| used_at.max(clip.capture.at)),
        uses: clip.uses,
        title: words(&clip.title),
        note: words(&clip.note),
        image_text: clip.image_text.as_deref().filter(|_| content.picture.is_some()),
    };
    let placed = payloads::placed(&content.payloads, files);
    ingest::insert(conn, content, &origin, &extras, &placed, thumbnail.as_deref())
}

/// Something the user wrote, unless it is blank.
fn words(text: &Option<String>) -> Option<&str> {
    text.as_deref().map(str::trim).filter(|text| !text.is_empty())
}

/// Gives a clip that was there already what it does not have yet, and remembers that for
/// [`Store::remove_import`]. Its time only changes if the other one is later.
fn add_to(
    conn: &Connection,
    id: ClipId,
    clip: &Prepared,
    group: Option<GroupId>,
    import: ImportId,
) -> Result<()> {
    let clip = &clip.clip;
    let used_at = clip.used_at.unwrap_or(clip.capture.at).max(clip.capture.at);
    conn.prepare_cached(
        "UPDATE clips SET copied_at = max(copied_at, ?2), used_at = max(used_at, ?3) WHERE id = ?1",
    )?
    .execute((id.0, clip.capture.at, used_at))?;

    let missing = conn
        .prepare_cached("SELECT import, group_id IS NULL, pinned = 0, title IS NULL, note IS NULL FROM clips WHERE id = ?")?
        .query_row([id.0], |row| {
            let owner: Option<i64> = row.get(0)?;
            Ok((owner, [row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?]))
        })?;
    let (owner, [no_group, not_pinned, no_title, no_note]): (Option<i64>, [bool; 4]) = missing;
    let group = group.filter(|_| no_group).map(|group| group.0);
    let pinned = clip.pinned && not_pinned;
    let title = words(&clip.title).filter(|_| no_title);
    let note = words(&clip.note).filter(|_| no_note);
    if group.is_none() && !pinned && title.is_none() && note.is_none() {
        return Ok(());
    }
    conn.prepare_cached(
        "UPDATE clips SET group_id = ifnull(group_id, ?2), pinned = max(pinned, ?3),
             title = ifnull(title, ?4), note = ifnull(note, ?5)
         WHERE id = ?1",
    )?
    .execute(params![id.0, group, pinned, title, note])?;
    if title.is_some() || note.is_some() {
        texts::update(conn, id.0, None)?;
    }
    // A clip of this import goes as a whole when it is taken back.
    if owner != Some(import.0) {
        conn.prepare_cached(
            "INSERT INTO import_additions (clip, import, group_id, pinned, title, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT DO UPDATE SET group_id = ifnull(group_id, ?3), pinned = max(pinned, ?4),
                 title = ifnull(title, ?5), note = ifnull(note, ?6)",
        )?
        .execute(params![id.0, import.0, group, pinned, title, note])?;
    }
    Ok(())
}

fn take_back_additions(conn: &Connection, import: ImportId) -> Result<()> {
    let clips: Vec<i64> = conn
        .prepare("SELECT clip FROM import_additions WHERE import = ?")?
        .query_map([import.0], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut undo = conn.prepare(
        "UPDATE clips SET group_id = nullif(clips.group_id, added.group_id),
             title = nullif(clips.title, added.title), note = nullif(clips.note, added.note),
             pinned = clips.pinned AND NOT added.pinned
         FROM import_additions AS added
         WHERE clips.id = ?1 AND added.clip = ?1 AND added.import = ?2",
    )?;
    for clip in clips {
        undo.execute((clip, import.0))?;
        texts::update(conn, clip, None)?;
    }
    conn.execute("DELETE FROM import_additions WHERE import = ?", [import.0])?;
    Ok(())
}

fn remove_empty_folders(conn: &Connection, import: ImportId) -> Result<()> {
    // Each round takes the innermost ones.
    loop {
        let removed = conn.execute(
            "DELETE FROM groups WHERE import = ?1
                 AND NOT EXISTS (SELECT 1 FROM clips WHERE group_id = groups.id AND deleted_at IS NULL)
                 AND NOT EXISTS (SELECT 1 FROM groups AS inner_group WHERE inner_group.parent = groups.id)",
            [import.0],
        )?;
        if removed == 0 {
            break;
        }
    }
    let parents: Vec<Option<i64>> = conn
        .prepare("SELECT DISTINCT parent FROM groups")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for parent in parents {
        groups::close_gaps(conn, parent)?;
    }
    Ok(())
}

/// The folders by their names, for finding the ones of new clips.
struct Tree {
    folders: HashMap<(Option<i64>, String), i64>,
    colors: Vec<GroupColor>,
}

impl Tree {
    fn read(conn: &Connection) -> Result<Tree> {
        let mut tree = Tree { folders: HashMap::new(), colors: Vec::new() };
        // Of two folders with the same name the older one counts.
        let mut statement =
            conn.prepare_cached("SELECT parent, name, id, color FROM groups ORDER BY id DESC")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let (parent, name): (Option<i64>, String) = (row.get(0)?, row.get(1)?);
            tree.folders.insert((parent, same_name(&name)), row.get(2)?);
            tree.colors.push(GroupColor::from_u8(row.get(3)?));
        }
        Ok(tree)
    }

    /// The folder at the end of a path. The ones that are not there yet are made.
    fn find_or_add(
        &mut self,
        conn: &Connection,
        path: &[String],
        import: ImportId,
    ) -> Result<Option<GroupId>> {
        let folder = NewFolder { path: path.to_vec(), ..NewFolder::default() };
        self.add(conn, &folder, import)
    }

    fn add(&mut self, conn: &Connection, folder: &NewFolder, import: ImportId) -> Result<Option<GroupId>> {
        let mut parent = None;
        let names = folder.path.iter().map(|name| name.trim()).filter(|name| !name.is_empty());
        let mut names = names.take(MAX_DEPTH).peekable();
        while let Some(name) = names.next() {
            let key = (parent, same_name(name));
            if let Some(id) = self.folders.get(&key) {
                parent = Some(*id);
                continue;
            }
            let is_last = names.peek().is_none();
            let color = folder.color.filter(|_| is_last).unwrap_or_else(|| GroupColor::next(&self.colors));
            let id = groups::add(conn, name, color, parent.map(GroupId), Some(import.0))?.0;
            if is_last {
                complete(conn, id, folder)?;
            }
            self.colors.push(color);
            self.folders.insert(key, id);
            parent = Some(id);
        }
        Ok(parent.map(GroupId))
    }
}

/// Upper and lower case do not make another folder.
fn same_name(name: &str) -> String {
    name.trim().to_lowercase()
}

fn complete(conn: &Connection, id: i64, folder: &NewFolder) -> Result<()> {
    if folder.auto {
        conn.execute("UPDATE groups SET auto = 1 WHERE id = ?", [id])?;
    }
    for rule in &folder.rules {
        groups::add_rule(conn, GroupId(id), rule)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            picture::tests::png,
            tests::{Folder, app, capture, check, copy, large, list, search, stored},
        },
        *,
    };
    use crate::{Format, Kind, Payload, Query, Scope, settings::History};

    const DAY: Millis = 24 * 60 * 60 * 1000;
    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

    fn text(text: &str, at: Millis) -> Newcomer {
        Newcomer::new(Capture::text(text, at))
    }

    fn in_folder(mut clip: Newcomer, folder: &[&str]) -> Newcomer {
        clip.folder = folder.iter().map(|name| name.to_string()).collect();
        clip
    }

    fn bring(store: &mut Store, clips: Vec<Newcomer>, now: Millis) -> (ImportId, Arrived) {
        let import = store.start_import("Ditto", &[], now).unwrap();
        let preparer = store.preparer(&Settings::default());
        let prepared: Vec<Prepared> =
            clips.into_iter().map(|clip| preparer.prepare(clip).unwrap().unwrap()).collect();
        (import, store.take_over(import, &prepared).unwrap())
    }

    fn folders(store: &Store) -> Vec<String> {
        store.groups().unwrap().iter().map(|group| format!("{} {}", group.name, group.count)).collect()
    }

    fn row(store: &Store, text: &str) -> crate::ClipRow {
        store.row(search(store, text)[0]).unwrap()
    }

    #[test]
    fn clips_land_where_their_time_is() {
        let mut store = Store::in_memory().unwrap();
        let mine = stored(&mut store, &Capture::text("mine", 50)).id;
        let mut old = in_folder(text("old", 10), &["Work", "Letters"]);
        old.title = Some(" Name ".to_owned());
        old.note = Some("  ".to_owned());
        old.pinned = true;
        old.capture.source = Some(app("word.exe", "Word"));
        let mut used = text("used later", 20);
        used.used_at = Some(70);
        used.uses = 3;
        let (_, arrived) = bring(&mut store, vec![old, used, text("between", 30)], 100);

        assert_eq!(arrived, Arrived { added: 3, known: 0 });
        let order = ["used", "mine", "between", "old"].map(|text| search(&store, text)[0]);
        assert_eq!(list(&store, &Query::default()), order);
        assert_eq!(order[1], mine);
        let old = store.row(order[3]).unwrap();
        assert_eq!((old.title.as_deref(), old.has_note, old.pinned), (Some("Name"), false, true));
        assert_eq!((old.copied_at, old.used_at), (10, 10));
        let used = store.row(order[0]).unwrap();
        assert_eq!((used.copied_at, used.used_at, used.uses), (20, 70, 3));
        assert_eq!(folders(&store), ["Work 0", "Letters 1"]);
        assert_eq!(search(&store, "word name"), [order[3]]);
        check(&store);
    }

    #[test]
    fn images_get_a_thumbnail_and_large_content_a_file() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let image = Newcomer {
            image_text: Some("words in it".to_owned()),
            ..Newcomer::new(capture(vec![Payload::new(Format::Png, png(900, 30))], 1))
        };
        let long = large("long");
        bring(&mut store, vec![image, text(&long, 2)], 10);

        let image = row(&store, "words");
        assert_eq!((image.kind, image.image, &*image.preview), (Kind::Image, Some((900, 30)), "words in it"));
        assert!(store.thumbnail(image.id).unwrap().is_some());
        assert_eq!(store.text(row(&store, "long").id).unwrap(), long);
        assert_eq!(folder.blobs().len(), 1);
        check(&store);
    }

    #[test]
    fn a_known_clip_only_gets_what_it_lacks() {
        let mut store = Store::in_memory().unwrap();
        let clip = copy(&mut store, "same");
        let mine = store.add_group("Mine", Default::default(), None).unwrap();
        store.set_title(clip, "My name").unwrap();
        let mut other = in_folder(text("same", 500), &["Theirs"]);
        (other.title, other.note, other.pinned) = (Some("Other".into()), Some("Why".into()), true);
        let (import, arrived) = bring(&mut store, vec![other.clone(), other.clone()], 1_000);
        assert_eq!(arrived, Arrived { added: 0, known: 2 });

        let after = store.row(clip).unwrap();
        assert_eq!(after.title.as_deref(), Some("My name"));
        assert!(after.pinned && after.has_note);
        assert_eq!(after.used_at, 500);
        assert_eq!(folders(&store), ["Mine 0", "Theirs 1"]);

        assert_eq!(store.remove_import(import, 1_100).unwrap(), 0);
        let back = store.row(clip).unwrap();
        assert_eq!((back.title.as_deref(), back.pinned, back.has_note), (Some("My name"), false, false));
        assert_eq!((back.group, folders(&store)), (None, vec!["Mine 0".to_owned()]));

        store.set_group(&[clip], Some(mine)).unwrap();
        bring(&mut store, vec![other], 1_200);
        assert_eq!(store.row(clip).unwrap().group, Some(mine), "it stays where the user put it");
        check(&store);
    }

    #[test]
    fn an_import_can_be_taken_back() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let mine = copy(&mut store, "mine");
        store.add_group("Work", Default::default(), None).unwrap();
        let clips = vec![
            in_folder(text("in a new folder", 5), &["Work", "New"]),
            in_folder(text("in another", 6), &["Else", "Deep", "Deeper"]),
            text(&large("big"), 7),
            text("copied again", 8),
        ];
        let (import, _) = bring(&mut store, clips, 100);
        assert_eq!(folder.blobs().len(), 1);
        let again = stored(&mut store, &Capture::text("copied again", 200)).id;
        assert_eq!(store.imports().unwrap()[0].clips, 3);
        assert_eq!(&*store.imports().unwrap()[0].source, "Ditto");

        assert_eq!(store.remove_import(import, 300).unwrap(), 3);
        assert_eq!(list(&store, &Query::default()), [again, mine]);
        assert_eq!(folders(&store), ["Work 0"]);
        assert_eq!(store.imports().unwrap(), []);
        store.purge_deleted(301).unwrap();
        assert!(folder.blobs().is_empty());
        check(&store);
    }

    #[test]
    fn a_folder_that_got_something_else_stays() {
        let mut store = Store::in_memory().unwrap();
        let (import, _) = bring(&mut store, vec![in_folder(text("theirs", 5), &["Shared"])], 100);
        let mine = copy(&mut store, "mine");
        let shared = store.groups().unwrap()[0].id;
        store.set_group(&[mine], Some(shared)).unwrap();
        store.remove_import(import, 200).unwrap();
        assert_eq!(folders(&store), ["Shared 1"]);
        assert_eq!(list(&store, &Query { scope: Scope::Group(shared), ..Query::default() }), [mine]);
    }

    #[test]
    fn the_history_limits_leave_an_import_alone() {
        let mut store = Store::in_memory().unwrap();
        let clips: Vec<Newcomer> = (0..5).map(|number| text(&format!("imported {number}"), number)).collect();
        let now = 1_000 * DAY;
        let mine = ["1", "2", "3"].map(|text| {
            stored(&mut store, &Capture::text(text, now - 3 + text.parse::<Millis>().unwrap())).id
        });
        bring(&mut store, clips, now);

        let limits = History { max_clips: 2, max_days: 30, max_secret_minutes: 0, ..History::default() };
        assert_eq!(store.prune(&limits, now).unwrap().clips, [mine[0]], "only the newer clips count");
        assert_eq!(store.prune(&limits, now + 29 * DAY).unwrap().clips, []);
        let used = search(&store, "imported 3")[0];
        store.touch(used, now + 20 * DAY).unwrap();
        assert_eq!(store.prune(&limits, now + 31 * DAY).unwrap().clips.len(), 2 + 4);
        assert_eq!(list(&store, &Query::default()), [used], "it was used since");
        check(&store);
    }

    #[test]
    fn the_limit_for_passwords_counts_from_the_import() {
        let mut store = Store::in_memory().unwrap();
        let limits = History { max_secret_minutes: 60, ..History::default() };
        let (now, hour) = (1_000 * DAY, 60 * 60 * 1000);
        bring(&mut store, vec![text(TOKEN, 5)], now);
        assert_eq!(store.next_secret_due(&limits).unwrap(), Some(now + hour));
        assert_eq!(store.prune(&limits, now + hour - 1).unwrap().clips, []);
        assert_eq!(store.prune(&limits, now + hour).unwrap().clips.len(), 1);
        assert_eq!(store.next_secret_due(&limits).unwrap(), None);
    }

    #[test]
    fn folders_bring_their_colour_and_their_rules() {
        let mut store = Store::in_memory().unwrap();
        let path = |names: &[&str]| names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
        let rules = vec![Condition::Site("example.com".to_owned())];
        let new = [
            NewFolder { path: path(&["Work"]), color: Some(GroupColor::Pink), ..NewFolder::default() },
            NewFolder { path: path(&["work", "Alt"]), auto: true, rules: rules.clone(), color: None },
        ];
        store.start_import("Copyard", &new, 1).unwrap();
        store.start_import("Copyard", &new, 2).unwrap();
        let groups = store.groups().unwrap();
        assert_eq!(folders(&store), ["Work 0", "Alt 0"]);
        assert_eq!(
            (groups[0].color, groups[1].parent, groups[1].auto),
            (GroupColor::Pink, Some(groups[0].id), true)
        );
        assert_eq!(store.rules().unwrap().into_iter().map(|rule| rule.when).collect::<Vec<_>>(), rules);
    }

    #[test]
    fn a_file_that_was_erased_meanwhile_is_written_again() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let long = large("the same");
        let clip = copy(&mut store, &long);
        let prepared = store.preparer(&Settings::default()).prepare(text(&long, 1)).unwrap().unwrap();
        store.delete(&[clip], 5).unwrap();
        store.purge_deleted(6).unwrap();
        assert!(folder.blobs().is_empty());

        let import = store.start_import("Files", &[], 7).unwrap();
        store.take_over(import, &[prepared]).unwrap();
        assert_eq!(store.text(list(&store, &Query::default())[0]).unwrap(), long);
    }

    #[test]
    fn a_clip_that_is_not_wanted_is_named() {
        let store = Store::in_memory().unwrap();
        let settings = Settings { skip_secrets: true, max_text: 50, ..Settings::default() };
        let preparer = store.preparer(&settings);
        let skipped = |clip| preparer.prepare(clip).unwrap().err();
        assert_eq!(skipped(text(TOKEN, 1)), Some(SkipReason::Secret));
        assert_eq!(skipped(text(&"x ".repeat(40), 1)), Some(SkipReason::TooLarge));
        assert_eq!(skipped(text(" \n", 1)), Some(SkipReason::Empty));
    }
}
