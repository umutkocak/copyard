//! New content: from the clipboard, from the editor and from joining clips.

use std::borrow::Cow;

use rusqlite::{Connection, params};

use super::{
    Ingested, Result, Store, StoreError, apps,
    change::clear_the_top,
    content::{self, Content, Reading},
    payloads::{self, Placed},
    preview, texts,
};
use crate::{
    Capture, ClipId, ClipRow, Format, Kind, Millis, Payload, SourceApp, page, settings::Capture as Settings,
};

/// Where and when something was copied.
pub(super) struct Origin<'a> {
    pub app: Option<&'a SourceApp>,
    pub url: Option<&'a str>,
    pub at: Millis,
}

/// What a clip from elsewhere brings along. A new copy has none of it.
#[derive(Default)]
pub(super) struct Extras<'a> {
    pub import: Option<i64>,
    pub group: Option<i64>,
    pub pinned: bool,
    pub used_at: Option<Millis>,
    pub uses: u32,
    pub title: Option<&'a str>,
    pub note: Option<&'a str>,
    /// Words that were found in an image.
    pub image_text: Option<&'a str>,
}

impl Store {
    /// Stores what was copied: recognises it, finds duplicates, makes the thumbnail.
    ///
    /// Of the settings only the types, the size limits, `pages` and `skip_secrets` matter
    /// here. Whether to record at all is for the caller to decide.
    pub fn ingest(&mut self, capture: &Capture, settings: &Settings) -> Result<Ingested> {
        self.ingest_with(capture, settings, Self::keep)
    }

    /// The same, but `keep` decides what becomes of the content. It also says whether the
    /// clip is a new one.
    pub(super) fn ingest_with(
        &mut self,
        capture: &Capture,
        settings: &Settings,
        keep: impl FnOnce(&mut Self, &Content<'_>, &Origin<'_>) -> Result<(ClipRow, bool)>,
    ) -> Result<Ingested> {
        let content = match content::read(capture, settings)? {
            Reading::Content(content) => content,
            Reading::Skip(reason) => return Ok(Ingested::Skipped(reason)),
        };
        let page = capture.source_url.as_deref().filter(|_| settings.pages).and_then(page::keep);
        let origin = Origin {
            app: capture.source.as_ref().filter(|app| !app.key.is_empty()),
            url: page.as_deref(),
            at: capture.at,
        };
        let (row, is_new) = keep(self, &content, &origin)?;
        Ok(if is_new { Ingested::Added(row) } else { Ingested::Bumped(row) })
    }

    /// Joins the text of several clips, in the given order, into a new clip.
    ///
    /// Images without recognised text are left out. If no text remains, or one of the clips
    /// does not exist, this is [`StoreError::Missing`].
    pub fn merge(&mut self, ids: &[ClipId], separator: &str, now: Millis) -> Result<ClipRow> {
        let mut parts = Vec::new();
        for id in ids {
            parts.push(self.text(*id)?);
        }
        parts.retain(|text| !text.is_empty());
        if parts.is_empty() {
            return Err(StoreError::Missing);
        }
        let text = parts.join(separator);
        let content = Content::text(Cow::Borrowed(&text), vec![Payload::text(&text)]);
        let origin = Origin { app: None, url: None, at: now };
        let (row, _) = self.keep(&content, &origin)?;
        Ok(row)
    }

    /// Replaces the content with plain text the user edited and recognises it again.
    /// Formatted versions of the old text are dropped, because they no longer match.
    ///
    /// The same text as before changes nothing, not even the formatting.
    pub fn set_text(&mut self, id: ClipId, text: &str) -> Result<ClipRow> {
        if self.text(id)? == text {
            return self.row(id);
        }
        let content = Content::text(Cow::Borrowed(text), vec![Payload::text(text)]);
        let placed = payloads::place(&self.blobs, &content.payloads)?;

        let transaction = self.conn.transaction()?;
        transaction
            .prepare_cached(
                "UPDATE clips SET hash = ?2, kind = ?3, size = ?4, chars = ?5, lines = ?6,
                     width = NULL, height = NULL, files = 0, language = ?7, rich = 0,
                     sensitive = ?8, preview = ?9, image_text = NULL
                 WHERE id = ?1",
            )?
            .execute(params![
                id.0,
                content.hash.as_bytes(),
                content.kind as u8,
                content.size() as i64,
                chars(text),
                lines(text),
                content.language,
                content.sensitive,
                preview::start(text),
            ])?;
        transaction.execute("DELETE FROM thumbnails WHERE clip = ?", [id.0])?;
        let unnamed = payloads::remove(&transaction, id.0)?;
        payloads::insert(&transaction, id.0, &placed)?;
        texts::update(&transaction, id.0, Some(content.findable()))?;
        transaction.commit()?;
        self.blobs.remove(&unnamed);
        self.row(id)
    }

    /// Remembers the text found inside an image, so search finds the image by it. An
    /// empty text marks the image as looked at.
    pub fn set_image_text(&mut self, id: ClipId, text: &str) -> Result<()> {
        let transaction = self.conn.transaction()?;
        let changed = transaction.execute(
            "UPDATE clips SET image_text = ?2, preview = ?3, chars = ?4, lines = ?5
             WHERE id = ?1 AND kind = ?6 AND deleted_at IS NULL",
            params![id.0, text, preview::start(text), chars(text), lines(text), Kind::Image as u8],
        )?;
        if changed == 0 {
            return Err(StoreError::Missing);
        }
        texts::update(&transaction, id.0, Some(text))?;
        transaction.commit()?;
        Ok(())
    }

    /// Adds a clip, or moves the one with the same content to the top. Also says whether
    /// it is a new one.
    fn keep(&mut self, content: &Content<'_>, origin: &Origin<'_>) -> Result<(ClipRow, bool)> {
        if let Some(id) = find_same(&self.conn, content)? {
            self.bump(id, content, origin)?;
            return Ok((self.row(id)?, false));
        }
        let id = self.add(content, origin)?;
        Ok((self.row(id)?, true))
    }

    pub(super) fn add(&mut self, content: &Content<'_>, origin: &Origin<'_>) -> Result<ClipId> {
        let placed = payloads::place(&self.blobs, &content.payloads)?;
        let thumbnail = match &content.picture {
            Some(picture) => picture.thumbnail()?,
            None => None,
        };

        let transaction = self.conn.transaction()?;
        clear_the_top(&transaction, origin.at)?;
        let id = insert(&transaction, content, origin, &Extras::default(), &placed, thumbnail.as_deref())?;
        transaction.commit()?;
        Ok(id)
    }

    /// Moves a known clip to the top. The app and the page of the newest copy replace the
    /// old ones, and its formats do unless they would lose something.
    fn bump(&mut self, id: ClipId, content: &Content<'_>, origin: &Origin<'_>) -> Result<()> {
        let replaced = if self.is_poorer(id, content) {
            None
        } else {
            Some(payloads::place(&self.blobs, &content.payloads)?)
        };

        let transaction = self.conn.transaction()?;
        move_up(&transaction, id, origin.at)?;
        if origin.app.is_some() || origin.url.is_some() {
            let app = origin.app.map(|app| apps::remember(&transaction, app)).transpose()?;
            transaction
                .prepare_cached("UPDATE clips SET app = ?2, source_url = ?3 WHERE id = ?1")?
                .execute((id.0, app, origin.url))?;
            texts::update(&transaction, id.0, None)?;
        }
        let unnamed = match replaced {
            Some(placed) => replace_payloads(&transaction, id, content, &placed)?,
            None => Vec::new(),
        };
        transaction.commit()?;
        self.blobs.remove(&unnamed);
        Ok(())
    }

    /// Whether the stored formats are better than the ones of `content`, or the same.
    /// Formatting counts first, then the number of formats. One that lost its file counts
    /// for nothing, so that copying it again brings it back.
    fn is_poorer(&self, id: ClipId, content: &Content<'_>) -> bool {
        let stored = self.payloads(id).unwrap_or_default();
        let is_same = stored.len() == content.payloads.len()
            && stored.iter().zip(&content.payloads).all(|(old, new)| {
                // The pixels are the same, however well another program packed them.
                let is_the_image = content.kind == Kind::Image && old.format == Format::Png;
                old.format == new.format && (is_the_image || old.data == new.data)
            });
        let was_rich = stored.iter().any(|payload| content::is_formatting(&payload.format));
        is_same || (content.is_rich(), content.payloads.len()) < (was_rich, stored.len())
    }
}

/// The newest clip with the same content.
pub(super) fn find_same(conn: &Connection, content: &Content<'_>) -> Result<Option<ClipId>> {
    Ok(find_all_same(conn, content)?.first().copied())
}

/// The clips with the same content, the newest first.
pub(super) fn find_all_same(conn: &Connection, content: &Content<'_>) -> Result<Vec<ClipId>> {
    let ids = conn
        .prepare_cached(
            "SELECT id FROM clips WHERE hash = ? AND deleted_at IS NULL ORDER BY used_at DESC, id DESC",
        )?
        .query_map([content.hash.as_bytes()], |row| row.get(0).map(ClipId))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ids)
}

/// Moves a known clip to the top and changes nothing else. It counts as copied here now, so
/// it stays when the import it came with is taken back.
pub(super) fn move_up(conn: &Connection, id: ClipId, at: Millis) -> Result<()> {
    clear_the_top(conn, at)?;
    conn.prepare_cached("UPDATE clips SET copied_at = ?2, used_at = ?2, import = NULL WHERE id = ?1")?
        .execute((id.0, at))?;
    Ok(())
}

/// Writes a new clip with everything that belongs to it.
pub(super) fn insert(
    conn: &Connection,
    content: &Content<'_>,
    origin: &Origin<'_>,
    extras: &Extras<'_>,
    placed: &[Placed<'_>],
    thumbnail: Option<&[u8]>,
) -> Result<ClipId> {
    let app = origin.app.map(|app| apps::remember(conn, app)).transpose()?;
    let id = insert_clip(conn, content, origin, extras, app)?;
    payloads::insert(conn, id, placed)?;
    if let Some(png) = thumbnail {
        conn.prepare_cached("INSERT INTO thumbnails (clip, png) VALUES (?, ?)")?.execute(params![id, png])?;
    }
    texts::add(conn, id, extras.image_text.unwrap_or(content.findable()))?;
    Ok(ClipId(id))
}

fn insert_clip(
    conn: &Connection,
    content: &Content<'_>,
    origin: &Origin<'_>,
    extras: &Extras<'_>,
    app: Option<i64>,
) -> Result<i64> {
    let (width, height) = content.picture.as_ref().map(|picture| (picture.width, picture.height)).unzip();
    let text = extras.image_text.unwrap_or(&content.text);
    conn.prepare_cached(
        "INSERT INTO clips (hash, kind, app, copied_at, used_at, size, chars, lines, width,
             height, files, language, rich, sensitive, preview, source_url, import, group_id,
             pinned, uses, title, note, image_text)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17,
             ?18, ?19, ?20, ?21, ?22, ?23)",
    )?
    .execute(params![
        content.hash.as_bytes(),
        content.kind as u8,
        app,
        origin.at,
        extras.used_at.unwrap_or(origin.at),
        content.size() as i64,
        chars(text),
        lines(text),
        width,
        height,
        content.files as i64,
        content.language,
        content.is_rich(),
        content.sensitive,
        preview::start(text),
        origin.url,
        extras.import,
        extras.group,
        extras.pinned,
        extras.uses,
        extras.title,
        extras.note,
        extras.image_text,
    ])?;
    Ok(conn.last_insert_rowid())
}

/// Returns the files that are not needed any more.
fn replace_payloads(
    conn: &Connection,
    id: ClipId,
    content: &Content<'_>,
    placed: &[Placed<'_>],
) -> Result<Vec<String>> {
    conn.prepare_cached("UPDATE clips SET size = ?2, rich = ?3 WHERE id = ?1")?.execute((
        id.0,
        content.size() as i64,
        content.is_rich(),
    ))?;
    let old = payloads::remove(conn, id.0)?;
    payloads::insert(conn, id.0, placed)?;
    // The new formats can include some of the old ones.
    payloads::unnamed(conn, old)
}

pub(super) fn chars(text: &str) -> u32 {
    u32::try_from(text.chars().count()).unwrap_or(u32::MAX)
}

pub(super) fn lines(text: &str) -> u32 {
    u32::try_from(text.lines().count()).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            SkipReason,
            blobs::MIN_SIZE,
            picture::tests::png,
            tests::{Folder, app, capture, check, copy, ingest, large, list, search, stored},
        },
        *,
    };
    use crate::{PREVIEW_CHARS, Query};

    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

    fn html(text: &str) -> Payload {
        Payload::new(Format::Html, format!("<b>{text}</b>").into_bytes())
    }

    fn image(width: u32, height: u32) -> Payload {
        Payload::new(Format::Png, png(width, height))
    }

    fn files(paths: &str) -> Payload {
        Payload::new(Format::Files, paths.as_bytes())
    }

    fn skipped(payloads: Vec<Payload>, settings: &Settings) -> Option<SkipReason> {
        let mut store = Store::in_memory().unwrap();
        match store.ingest(&capture(payloads, 1), settings).unwrap() {
            Ingested::Skipped(reason) => {
                assert_eq!(store.counts().unwrap().all, 0);
                Some(reason)
            }
            _ => None,
        }
    }

    #[test]
    fn a_text_is_stored_with_its_numbers() {
        let mut store = Store::in_memory().unwrap();
        let mut copied = Capture::text("\n\n  Çay ve\nsimit 🥯\n", 42);
        copied.source = Some(app("c:\\notes.exe", "Notes"));
        copied.source_url = Some("https://example.com/a".to_owned());

        let Ingested::Added(row) = ingest(&mut store, &copied) else { panic!() };
        assert_eq!((row.kind, &*row.preview), (Kind::Text, "  Çay ve\nsimit 🥯\n"));
        assert_eq!((row.copied_at, row.used_at, row.uses), (42, 42, 0));
        assert_eq!((row.chars, row.lines, row.size), (19, 4, 23));
        assert_eq!((row.image, row.files, row.group, row.title.clone()), (None, 0, None, None));
        assert!(!row.rich && !row.sensitive && !row.pinned && !row.has_note);
        assert_eq!(store.row(row.id).unwrap(), row);

        let detail = store.detail(row.id).unwrap();
        assert_eq!(&*detail.text, "\n\n  Çay ve\nsimit 🥯\n");
        assert_eq!(detail.formats, [(Format::Text, 23)]);
        assert_eq!(detail.source_url.as_deref(), Some("https://example.com/a"));
        assert_eq!(detail.row, row);
        let apps = store.apps().unwrap();
        assert_eq!((&*apps[0].name, apps[0].count, Some(apps[0].id)), ("Notes", 1, row.app));
        check(&store);
    }

    #[test]
    fn a_link_is_recognised() {
        let mut store = Store::in_memory().unwrap();
        let link = stored(&mut store, &Capture::text("https://example.com/a", 1));
        assert_eq!(link.kind, Kind::Link);
    }

    #[test]
    fn a_long_text_has_a_short_preview() {
        let mut store = Store::in_memory().unwrap();
        let row = stored(&mut store, &Capture::text(&"ş".repeat(3_000), 1));
        assert_eq!((row.chars, row.lines, row.size), (3_000, 1, 6_000));
        assert_eq!(&*row.preview, "ş".repeat(PREVIEW_CHARS));
    }

    #[test]
    fn the_same_text_moves_up_and_keeps_what_the_user_did() {
        let mut store = Store::in_memory().unwrap();
        let first = copy(&mut store, "same");
        copy(&mut store, "other");
        let group = store.add_group("Work", Default::default(), None).unwrap();
        store.set_group(&[first], Some(group)).unwrap();
        store.set_pinned(&[first], true).unwrap();
        store.set_title(first, "Name").unwrap();
        store.set_note(first, "Why").unwrap();

        let Ingested::Bumped(row) = ingest(&mut store, &Capture::text("same", 90)) else { panic!() };
        assert_eq!((row.id, row.copied_at, row.used_at, row.uses), (first, 90, 90, 0));
        assert_eq!((row.group, row.pinned, row.has_note), (Some(group), true, true));
        assert_eq!(row.title.as_deref(), Some("Name"));
        assert_eq!(list(&store, &Query::default())[0], first);
        assert_eq!(search(&store, "name why"), [first]);
        check(&store);
    }

    #[test]
    fn the_newest_copy_comes_first_after_the_clock_was_set_back() {
        let mut store = Store::in_memory().unwrap();
        let ahead =
            [("a", 500), ("b", 600)].map(|(text, at)| stored(&mut store, &Capture::text(text, at)).id);
        let new = stored(&mut store, &Capture::text("new", 50));
        assert_eq!((new.copied_at, new.used_at), (50, 50));
        assert_eq!(list(&store, &Query::default()), [new.id, ahead[1], ahead[0]]);

        let again = stored(&mut store, &Capture::text("a", 60));
        assert_eq!((again.id, again.copied_at, again.used_at), (ahead[0], 60, 60));
        assert_eq!(list(&store, &Query::default()), [ahead[0], new.id, ahead[1]]);
    }

    #[test]
    fn a_small_difference_makes_another_clip() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["same", "Same", "same ", "same\n"].map(|text| copy(&mut store, text));
        assert_eq!(store.counts().unwrap().all, 4);
        assert_ne!(clips[0], clips[1]);
    }

    #[test]
    fn the_newest_source_replaces_the_old_one() {
        let mut store = Store::in_memory().unwrap();
        let mut copied = Capture::text("same", 1);
        copied.source = Some(app("mail", "Mail"));
        copied.source_url = Some("https://example.com/a".to_owned());
        let id = stored(&mut store, &copied).id;

        copied.source = Some(app("chat", "Chat"));
        copied.source_url = None;
        stored(&mut store, &copied);
        assert_eq!(store.detail(id).unwrap().source_url, None);
        assert_eq!(search(&store, "chat"), [id]);
        assert_eq!(search(&store, "mail"), []);

        let row = stored(&mut store, &Capture::text("same", 2));
        assert!(row.app.is_some(), "an unknown source says nothing");
        check(&store);
    }

    #[test]
    fn formatting_is_kept_and_never_lost_to_a_plain_copy() {
        let mut store = Store::in_memory().unwrap();
        let plain = capture(vec![Payload::text("bold")], 1);
        let rich = capture(vec![html("bold"), Payload::text("bold")], 2);
        let row = stored(&mut store, &plain);
        assert!(!row.rich);

        let richer = stored(&mut store, &rich);
        assert_eq!((richer.id, richer.rich, richer.size), (row.id, true, 15));
        assert_eq!(store.payloads(row.id).unwrap(), rich.payloads);
        assert!(stored(&mut store, &plain).rich);
        assert_eq!(store.payloads(row.id).unwrap(), rich.payloads);

        for (tag, at) in [("i", 3), ("u", 4)] {
            let html = html(&format!("<{tag}>bold</{tag}>"));
            let newer = capture(vec![html, Payload::text("bold")], at);
            stored(&mut store, &newer);
            assert_eq!(store.payloads(row.id).unwrap(), newer.payloads);
        }
        check(&store);
    }

    #[test]
    fn text_wins_over_an_image_and_keeps_it() {
        let mut store = Store::in_memory().unwrap();
        let cells = capture(vec![html("1"), Payload::text("1\t2"), image(9, 9)], 1);
        let row = stored(&mut store, &cells);
        assert_eq!((row.kind, row.image, row.rich), (Kind::Text, None, true));
        assert_eq!(store.payloads(row.id).unwrap(), cells.payloads);
        assert_eq!(store.thumbnail(row.id).unwrap(), None);
    }

    #[test]
    fn an_image_wins_over_blank_text() {
        let mut store = Store::in_memory().unwrap();
        let copied = capture(vec![html("img"), Payload::text(" \n"), image(1300, 650)], 1);
        let row = stored(&mut store, &copied);
        assert_eq!((row.kind, row.image, row.rich), (Kind::Image, Some((1300, 650)), true));
        assert_eq!((row.chars, row.lines, &*row.preview), (0, 0, ""));
        assert_eq!(store.text(row.id).unwrap(), "");
        let formats: Vec<Format> =
            store.payloads(row.id).unwrap().into_iter().map(|payload| payload.format).collect();
        assert_eq!(formats, [Format::Html, Format::Png]);

        let thumbnail = store.thumbnail(row.id).unwrap().unwrap();
        let small = super::super::picture::Picture::open(&thumbnail).unwrap();
        assert_eq!((small.width, small.height), (640, 320));
        check(&store);
    }

    #[test]
    fn files_win_over_everything() {
        let mut store = Store::in_memory().unwrap();
        let paths = "C:\\Belgeler\\özet.pdf\nC:\\Belgeler\\a b.txt\n";
        let copied = capture(vec![image(2, 2), Payload::text("özet.pdf"), files(paths)], 1);
        let row = stored(&mut store, &copied);
        assert_eq!((row.kind, row.files, row.image), (Kind::Files, 2, None));
        let detail = store.detail(row.id).unwrap();
        assert_eq!(detail.files, ["C:\\Belgeler\\özet.pdf", "C:\\Belgeler\\a b.txt"]);
        assert_eq!(&*detail.text, paths);
        assert_eq!(search(&store, "ozet belgeler"), [row.id]);

        let again = stored(&mut store, &capture(vec![files(paths.trim())], 2));
        assert_eq!(again.id, row.id);
        let as_text = copy(&mut store, paths);
        assert_ne!(as_text, row.id);
    }

    #[test]
    fn a_secret_is_marked_but_readable() {
        let mut store = Store::in_memory().unwrap();
        let row = stored(&mut store, &Capture::text(TOKEN, 1));
        assert_eq!((row.sensitive, &*row.preview), (true, TOKEN));
        // Its letters do not find it, but what it is and what the user wrote about it do.
        assert_eq!(search(&store, "ghp_16c7"), []);
        assert_eq!(search(&store, "password"), [row.id]);
        let row = store.set_text(row.id, &TOKEN.replace("16c7", "71c6")).unwrap();
        assert_eq!((search(&store, "ghp"), search(&store, "key")), (vec![], vec![row.id]));
        let row = store.set_text(row.id, "nothing to hide").unwrap();
        assert_eq!((search(&store, "hide"), search(&store, "password")), (vec![row.id], vec![]));
    }

    #[test]
    fn what_the_user_does_not_want_is_skipped() {
        use SkipReason::*;
        let all = Settings::default();
        let text = || vec![Payload::text("text")];
        assert_eq!(skipped(vec![], &all), Some(Empty));
        assert_eq!(skipped(vec![Payload::text(" \n\t")], &all), Some(Empty));
        assert_eq!(skipped(vec![html("only html")], &all), Some(Empty));
        assert_eq!(skipped(vec![files("\n")], &all), Some(Empty));
        assert_eq!(skipped(vec![Payload::new(Format::Png, Vec::new())], &all), Some(Empty));
        assert_eq!(skipped(vec![Payload::new(Format::Other("x".into()), [1])], &all), Some(Empty));

        assert_eq!(skipped(text(), &Settings { text: false, ..all.clone() }), Some(TypeOff));
        let no_images = Settings { images: false, ..all.clone() };
        assert_eq!(skipped(vec![image(2, 2)], &no_images), Some(TypeOff));
        let no_files = Settings { files: false, ..all.clone() };
        assert_eq!(skipped(vec![files("/a"), Payload::text("a")], &no_files), Some(TypeOff));

        assert_eq!(skipped(text(), &Settings { max_text: 3, ..all.clone() }), Some(TooLarge));
        assert_eq!(skipped(text(), &Settings { max_text: 4, ..all.clone() }), None);
        assert_eq!(skipped(text(), &Settings { max_text: 0, ..all.clone() }), None);
        let small_images = Settings { max_image: 9, ..all.clone() };
        assert_eq!(skipped(vec![image(2, 2)], &small_images), Some(TooLarge));

        let no_secrets = Settings { skip_secrets: true, ..all.clone() };
        assert_eq!(skipped(vec![Payload::text(TOKEN)], &no_secrets), Some(Secret));
        assert_eq!(skipped(text(), &no_secrets), None);
    }

    #[test]
    fn unwanted_formats_are_left_out() {
        let mut store = Store::in_memory().unwrap();
        let settings = Settings { formatting: false, max_image: 9, files: false, ..Settings::default() };
        let extra = Payload::new(Format::Other("cells".into()), [1, 2]);
        let empty = Payload::new(Format::Other("empty".into()), []);
        let payloads =
            vec![html("a"), Payload::text("a"), Payload::text("b"), extra.clone(), empty, image(2, 2)];
        store.ingest(&capture(payloads, 1), &settings).unwrap();
        let clip = list(&store, &Query::default())[0];
        assert_eq!(store.payloads(clip).unwrap(), [Payload::text("a"), extra]);
        check(&store);
    }

    #[test]
    fn a_broken_image_is_an_error_and_leaves_nothing() {
        let mut store = Store::in_memory().unwrap();
        let broken = capture(vec![Payload::new(Format::Png, *b"\x89PNG broken")], 1);
        let result = store.ingest(&broken, &Settings::default());
        assert!(matches!(result, Err(StoreError::Image(_))));
        assert_eq!(store.counts().unwrap().all, 0);
    }

    #[test]
    fn a_text_of_four_megabytes_is_found_by_its_end() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let text = "0123456789abcde\n".repeat((4 << 20) / 16 - 1) + "at the very end";
        let row = stored(&mut store, &Capture::text(&text, 1));
        assert_eq!((row.size, row.lines), (text.len() as u64, 262_144));
        assert_eq!(store.text(row.id).unwrap(), text);

        let query = Query { text: "VERY END".to_owned(), ..Query::default() };
        let page = store.page(&query, 0, 9).unwrap();
        assert_eq!(&*page.rows[0].preview, "…at the very end");
        store.delete(&[row.id], 2).unwrap();
        store.purge_deleted(3).unwrap();
        assert!(folder.blobs().is_empty());
        check(&store);
    }

    #[test]
    fn large_content_gets_a_file_that_clips_share() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let long = large("shared");
        let plain = copy(&mut store, &long);
        let formatted = Payload::new(Format::Html, long.as_bytes());
        let other = stored(&mut store, &capture(vec![Payload::text("other"), formatted.clone()], 2)).id;
        assert_eq!(folder.blobs().len(), 1);
        assert_eq!(store.payloads(other).unwrap()[1], formatted);

        store.set_text(plain, "short").unwrap();
        assert_eq!(folder.blobs().len(), 1);
        store.set_text(other, "short too").unwrap();
        assert!(folder.blobs().is_empty());
        check(&store);
    }

    #[test]
    fn a_richer_copy_keeps_the_file_of_the_text() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let long = large("rich");
        let clip = copy(&mut store, &long);
        let rich = capture(vec![html(&long), Payload::text(&long)], 2);
        assert_eq!(stored(&mut store, &rich).id, clip);
        assert_eq!(folder.blobs().len(), 2);
        assert_eq!(store.payloads(clip).unwrap(), rich.payloads);

        let other_html = capture(vec![html("small"), Payload::text(&long)], 3);
        stored(&mut store, &other_html);
        assert_eq!(folder.blobs().len(), 1);
        assert_eq!(store.payloads(clip).unwrap(), other_html.payloads);
        check(&store);
    }

    #[test]
    fn a_format_without_its_file_does_not_take_the_others_with_it() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let html = Payload::new(Format::Html, vec![b'x'; MIN_SIZE]);
        let clip = stored(&mut store, &capture(vec![html, Payload::text("left")], 1)).id;
        let file = folder.blobs().into_iter().next().unwrap();
        std::fs::remove_file(folder.path().join("blobs").join(file)).unwrap();
        assert_eq!(store.payloads(clip).unwrap(), [Payload::text("left")]);

        let long = copy(&mut store, &large("lost"));
        let file = folder.blobs().into_iter().next().unwrap();
        std::fs::remove_file(folder.path().join("blobs").join(file)).unwrap();
        assert!(matches!(store.payloads(long), Err(StoreError::File(_))));
        assert_eq!(list(&store, &Query::default()), [long, clip]);

        assert_eq!(copy(&mut store, &large("lost")), long);
        assert_eq!(&*store.text(long).unwrap(), large("lost"));
    }

    #[test]
    fn a_copy_of_a_deleted_clip_is_a_new_clip() {
        let mut store = Store::in_memory().unwrap();
        let deleted = copy(&mut store, "again");
        store.delete(&[deleted], 5).unwrap();
        let row = stored(&mut store, &Capture::text("again", 6));
        assert_ne!(row.id, deleted);
        store.restore(&[deleted]).unwrap();
        assert_eq!(list(&store, &Query::default()), [row.id, deleted]);
        check(&store);
    }

    #[test]
    fn edited_text_is_recognised_again() {
        let mut store = Store::in_memory().unwrap();
        let id = stored(&mut store, &capture(vec![html("draft"), Payload::text("draft")], 1)).id;
        let newer = copy(&mut store, "newer");
        store.set_title(id, "Name").unwrap();

        let row = store.set_text(id, "draft").unwrap();
        assert!(row.rich, "nothing was changed");
        let row = store.set_text(id, "https://example.com/a").unwrap();
        assert_eq!((row.kind, row.rich, row.size, row.chars), (Kind::Link, false, 21, 21));
        assert_eq!(&*row.preview, "https://example.com/a");
        assert_eq!(store.payloads(id).unwrap(), [Payload::text("https://example.com/a")]);
        assert_eq!(list(&store, &Query::default()), [newer, id]);
        assert_eq!(search(&store, "draft"), []);
        assert_eq!(search(&store, "example name"), [id]);

        assert_eq!(copy(&mut store, "https://example.com/a"), id);
        assert_ne!(copy(&mut store, "draft"), id);
        check(&store);
    }

    #[test]
    fn an_edited_image_becomes_text() {
        let mut store = Store::in_memory().unwrap();
        let id = stored(&mut store, &capture(vec![image(40, 30)], 1)).id;
        let row = store.set_text(id, "a caption").unwrap();
        assert_eq!((row.kind, row.image, row.lines), (Kind::Text, None, 1));
        assert_eq!(store.thumbnail(id).unwrap(), None);
        assert_eq!(store.text(id).unwrap(), "a caption");
        check(&store);
    }

    #[test]
    fn clips_are_joined_in_the_given_order() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["one", "two", "three"].map(|text| copy(&mut store, text));
        let picture = stored(&mut store, &capture(vec![image(3, 3)], 9)).id;
        let row = store.merge(&[clips[2], picture, clips[0]], " + ", 50).unwrap();
        assert_eq!(store.text(row.id).unwrap(), "three + one");
        assert_eq!((row.used_at, row.size, row.app), (50, 11, None));
        assert_eq!(store.counts().unwrap().all, 5);

        assert_eq!(store.merge(&[clips[2], clips[0]], " + ", 60).unwrap().id, row.id);
        assert!(matches!(store.merge(&[], ", ", 70), Err(StoreError::Missing)));
        assert!(matches!(store.merge(&[picture], ", ", 70), Err(StoreError::Missing)));
        check(&store);
    }

    #[test]
    fn an_image_is_found_by_the_text_in_it() {
        let mut store = Store::in_memory().unwrap();
        let picture = capture(vec![image(20, 10)], 1);
        let id = stored(&mut store, &picture).id;
        store.set_image_text(id, "Fatura\nNo 118").unwrap();
        assert_eq!(search(&store, "fatura 118"), [id]);
        assert_eq!(store.text(id).unwrap(), "Fatura\nNo 118");
        let row = stored(&mut store, &picture);
        assert_eq!((row.chars, row.lines, &*row.preview), (13, 2, "Fatura\nNo 118"));

        store.set_image_text(id, "").unwrap();
        assert_eq!(search(&store, "fatura"), []);
        let text = copy(&mut store, "not an image");
        assert!(matches!(store.set_image_text(text, "x"), Err(StoreError::Missing)));
        check(&store);
    }
}
