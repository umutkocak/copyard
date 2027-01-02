//! What the devices of one user tell each other about their clips.
//!
//! Nothing here goes over a network. This part notes what changed on this device, tells it in
//! [`Changes`], and takes in what another device told. The triggers in `schema/sync.sql` do the
//! noting, so every way to change a clip is covered.
//!
//! Every part of a clip has the time of its last change, and the later change wins. So all
//! devices end up with the same, in whatever order they hear of things and whoever told them.
//! A clip is known by the hash of its content: what was copied on two devices is one clip.
//!
//! Passwords, keys and lists of files are never told. What the limits of the history erase on
//! one device stays on the others, and what the user deletes goes everywhere.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::{
    Result, Store, StoreError, apps,
    content::{self, Reading},
    groups,
    ingest::{self, Extras, Origin},
    payloads, texts,
};
use crate::{
    Capture, ClipId, ClipRow, Format, GroupColor, GroupId, Kind, Millis, Payload, SourceApp,
    settings::{self, History},
};

/// A point in time that no other change of any device has: milliseconds, and below them the
/// tag of the device. 0 stands for what was never changed.
pub type Clock = i64;

const TAG_BITS: u32 = 16;

/// For what was there before the first change was noted. Loses against every real change.
const LONG_AGO: Millis = 1;

const DAY: Millis = 24 * 60 * 60 * 1000;

/// A deleted clip is remembered this long. A device that was away for longer may bring it back.
const MEMORY_OF_DELETED: Millis = 180 * DAY;

/// The state of a device: which changes it can tell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Head {
    /// The numbers of the changes belong to this. With another one they started over.
    pub history: String,
    /// The number of the last change.
    pub seq: i64,
}

/// A device of the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// The number this device gives it.
    pub id: i64,
    /// Its public key, which is the same everywhere.
    pub key: String,
    pub name: String,
    /// `windows`, `macos`, `linux` or `android`.
    pub system: String,
    pub clock: Clock,
    pub is_removed: bool,
    /// What is known here of its changes.
    pub heard: Head,
    pub seen_at: Option<Millis>,
    /// Where it was last reached, in the words of whoever connects to it.
    pub places: String,
}

/// What one device says about another one, or about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceChange {
    pub key: String,
    pub name: String,
    pub system: String,
    pub clock: Clock,
    #[serde(default)]
    pub removed: bool,
}

/// A part of what changed on a device, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Changes {
    #[serde(default)]
    pub groups: Vec<GroupChange>,
    #[serde(default)]
    pub clips: Vec<ClipChange>,
    /// Older changes follow when this is given: those with a smaller number.
    #[serde(default)]
    pub below: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupChange {
    pub uid: String,
    pub life: Clock,
    pub words: Clock,
    pub place: Clock,
    /// `None` when it was deleted.
    pub now: Option<GroupNow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupNow {
    pub name: String,
    pub color: u8,
    /// The `uid` of the group it is in.
    pub parent: Option<String>,
    pub position: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipChange {
    pub hash: Hash,
    pub life: Clock,
    pub pin: Clock,
    pub words: Clock,
    pub folder: Clock,
    /// `None` when it was deleted.
    pub now: Option<ClipNow>,
}

/// Everything about a clip but its content.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipNow {
    pub kind: u8,
    /// Bytes of all formats together.
    pub size: u64,
    pub copied_at: Millis,
    pub used_at: Millis,
    #[serde(default)]
    pub uses: u32,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub note: Option<String>,
    /// The `uid` of its group.
    #[serde(default)]
    pub group: Option<String>,
    /// Key and name.
    #[serde(default)]
    pub app: Option<(String, String)>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub image_text: Option<String>,
    /// The key of the device it was last copied on.
    #[serde(default)]
    pub device: Option<String>,
}

/// The hash of the content of a clip, written in hexadecimal digits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Hash(pub [u8; 32]);

impl From<Hash> for String {
    fn from(hash: Hash) -> String {
        blake3::Hash::from_bytes(hash.0).to_hex().to_string()
    }
}

impl TryFrom<String> for Hash {
    type Error = String;

    fn try_from(text: String) -> std::result::Result<Hash, String> {
        blake3::Hash::from_hex(&text).map(|hash| Hash(*hash.as_bytes())).map_err(|error| error.to_string())
    }
}

/// What became of the changes another device told.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Applied {
    /// Something the user can see is different now.
    pub changed: bool,
    /// Clips that are not here yet, the newest first. Their content has to be asked for.
    pub wanted: Vec<ClipChange>,
}

impl Applied {
    fn note(&mut self, changed: bool) {
        self.changed |= changed;
    }
}

const OFF: i64 = 0;
const NOTING: i64 = 1;
const APPLYING: i64 = 2;

impl Store {
    pub fn is_syncing(&self) -> Result<bool> {
        Ok(mode(&self.conn)? != OFF)
    }

    /// Begins to note what changes, and gets everything that is there ready to be told. `me` is
    /// this device. Does nothing if that was done before.
    pub fn start_sync(&mut self, key: &str, name: &str, system: &str, now: Millis) -> Result<()> {
        if self.is_syncing()? {
            return Ok(());
        }
        let groups = self.groups()?;
        let transaction = self.conn.transaction()?;
        forget_everything(&transaction)?;
        let tag = blake3::hash(key.as_bytes()).as_bytes()[0..2]
            .iter()
            .fold(0, |tag, byte| tag << 8 | i64::from(*byte));
        transaction.execute(
            "UPDATE sync_state SET mode = ?, seq = 0, time = ?, tag = ?, history = lower(hex(randomblob(8)))",
            (NOTING, now, tag),
        )?;
        let (clock, long_ago) = (now << TAG_BITS | tag, LONG_AGO << TAG_BITS | tag);
        transaction.execute(
            "INSERT INTO sync_devices (key, name, system, clock) VALUES (?, ?, ?, ?)",
            (key, name, system, clock),
        )?;
        for (place, group) in groups.iter().enumerate() {
            transaction.execute(
                "INSERT INTO sync_groups (uid, group_id, seq, life, words, place, is_deleted)
                 SELECT path || iif(EXISTS (SELECT 1 FROM sync_groups WHERE uid = path),
                         char(31) || hex(randomblob(8)), ''),
                     ?1, ?2, ?3, ?4, ?4, 0
                 FROM (
                     SELECT ifnull((SELECT uid FROM sync_groups WHERE group_id = ?5) || char(30), '')
                         || lower(?6) AS path
                 )",
                params![
                    group.id.0,
                    place as i64 + 1,
                    clock,
                    long_ago,
                    group.parent.map(|parent| parent.0),
                    &*group.name
                ],
            )?;
        }
        // The last one that was used gets the highest number, so it is told first. What is as
        // it always was has no time: a pin on one device must not lose against its absence on
        // the other.
        transaction.execute(
            "INSERT INTO sync_clips (hash, seq, life, pin, words, folder, is_deleted)
             SELECT hash, ?1 + row_number() OVER (ORDER BY max(used_at), id), ?2,
                 iif(pinned, used_at << ?3 | ?4, 0),
                 iif(title IS NULL AND note IS NULL, 0, used_at << ?3 | ?4),
                 iif(group_id IS NULL, 0, used_at << ?3 | ?4), 0
             FROM clips WHERE deleted_at IS NULL AND sensitive = 0 AND kind <> ?5 GROUP BY hash",
            params![groups.len() as i64, clock, TAG_BITS, tag, Kind::Files as u8],
        )?;
        transaction.execute(
            "UPDATE sync_state SET seq = ?1 + (SELECT count(*) FROM sync_clips)",
            [groups.len() as i64],
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Forgets the other devices and stops noting. The clips stay.
    pub fn stop_sync(&mut self) -> Result<()> {
        let transaction = self.conn.transaction()?;
        forget_everything(&transaction)?;
        transaction.commit()?;
        Ok(())
    }

    /// Starts over if this device had another key before, such as after its clips were copied to
    /// another computer without it. Nobody knows it by the new one, so what was noted for the
    /// others is of no use. The clips stay. Says whether that was so.
    pub fn forget_other_self(&mut self, key: &str) -> Result<bool> {
        let is_other = self.is_syncing()? && self.my_key()?.is_none_or(|before| before != key);
        if is_other {
            self.stop_sync()?;
        }
        Ok(is_other)
    }

    /// Like [`Store::clear_history`], but it only concerns this device, such as clearing the
    /// history on quitting. The others never hear of it.
    pub fn clear_quietly(&mut self, now: Millis) -> Result<()> {
        let transaction = self.conn.transaction()?;
        let before = mode(&transaction)?;
        if before == NOTING {
            set_mode(&transaction, APPLYING)?;
        }
        transaction.execute(
            "UPDATE clips SET deleted_at = ? WHERE deleted_at IS NULL AND pinned = 0 AND group_id IS NULL",
            [now],
        )?;
        set_mode(&transaction, before)?;
        transaction.commit()?;
        Ok(())
    }

    /// Which changes this device can tell.
    pub fn head(&self) -> Result<Head> {
        let mut statement = self.conn.prepare_cached("SELECT history, seq FROM sync_state")?;
        Ok(statement.query_row([], |row| Ok(Head { history: row.get(0)?, seq: row.get(1)? }))?)
    }

    /// The changes after number `since`, the last ones first and at most `limit` clips at once.
    /// Give [`Changes::below`] to get the next part. What `to` told itself is left out, unless
    /// it starts at the beginning.
    pub fn changes(&self, since: i64, below: Option<i64>, to: Option<i64>, limit: usize) -> Result<Changes> {
        let to = to.filter(|_| since > 0);
        let groups = if below.is_none() { self.group_changes(since, to)? } else { Vec::new() };
        let me = self.my_key()?;
        let mut statement = self.conn.prepare_cached(
            "SELECT s.hash, s.seq, s.life, s.pin, s.words, s.folder, s.is_deleted, c.id, c.kind, c.size,
                 c.copied_at, c.used_at, c.uses, c.pinned, c.title, c.note,
                 (SELECT uid FROM sync_groups WHERE group_id = c.group_id) AS folder_uid,
                 a.key, a.name, c.source_url, c.image_text,
                 (SELECT key FROM sync_devices WHERE id = s.device) AS device, c.sensitive
             FROM sync_clips AS s
             LEFT JOIN clips AS c ON s.is_deleted = 0 AND c.id = (
                 SELECT id FROM clips WHERE hash = s.hash AND deleted_at IS NULL
                 ORDER BY used_at DESC, id DESC LIMIT 1
             )
             LEFT JOIN apps AS a ON a.id = c.app
             WHERE s.seq > ?1 AND s.seq < ?2 AND (?3 IS NULL OR s.via IS NOT ?3)
             ORDER BY s.seq DESC LIMIT ?4",
        )?;
        let mut rows = statement.query(params![since, below.unwrap_or(i64::MAX), to, limit as i64])?;
        let (mut clips, mut read, mut last) = (Vec::new(), 0, None);
        while let Some(row) = rows.next()? {
            read += 1;
            last = Some(row.get(1)?);
            let is_deleted: bool = row.get(6)?;
            let is_here = row.get::<_, Option<i64>>(7)?.is_some() && !row.get::<_, bool>(22)?;
            // The limits of this device erased it, or it is a secret by now.
            if !is_deleted && !is_here {
                continue;
            }
            clips.push(ClipChange {
                hash: Hash(row.get(0)?),
                life: row.get(2)?,
                pin: row.get(3)?,
                words: row.get(4)?,
                folder: row.get(5)?,
                now: if is_deleted { None } else { Some(clip_now(row, &me)?) },
            });
        }
        Ok(Changes { groups, clips, below: last.filter(|_| read == limit) })
    }

    fn group_changes(&self, since: i64, to: Option<i64>) -> Result<Vec<GroupChange>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT s.uid, s.life, s.words, s.place, s.is_deleted, g.name, g.color,
                 (SELECT uid FROM sync_groups WHERE group_id = g.parent), g.position
             FROM sync_groups AS s LEFT JOIN groups AS g ON g.id = s.group_id AND s.is_deleted = 0
             WHERE s.seq > ?1 AND (?2 IS NULL OR s.via IS NOT ?2)",
        )?;
        let groups = statement.query_map((since, to), |row| {
            let name: Option<String> = row.get(5)?;
            let now = match name {
                Some(name) => {
                    Some(GroupNow { name, color: row.get(6)?, parent: row.get(7)?, position: row.get(8)? })
                }
                None => None,
            };
            Ok(GroupChange {
                uid: row.get(0)?,
                life: row.get(1)?,
                words: row.get(2)?,
                place: row.get(3)?,
                now,
            })
        })?;
        Ok(groups.collect::<rusqlite::Result<_>>()?)
    }

    /// Takes in what the device `from` told. Clips whose content is missing here are handed
    /// back, unless the limits of this device would erase them at once.
    pub fn apply(&mut self, from: i64, changes: &Changes, limits: &History, now: Millis) -> Result<Applied> {
        let transaction = self.conn.transaction()?;
        if mode(&transaction)? != NOTING {
            return Ok(Applied::default());
        }
        set_mode(&transaction, APPLYING)?;
        see_clocks(&transaction, changes)?;
        let mut applied = Applied::default();
        apply_groups(&transaction, from, &changes.groups, &mut applied)?;
        let oldest = oldest_wanted(&transaction, limits, now)?;
        for clip in &changes.clips {
            apply_clip(&transaction, from, clip, oldest, now, &mut applied)?;
        }
        set_mode(&transaction, NOTING)?;
        transaction.commit()?;
        Ok(applied)
    }

    /// Stores a clip that [`Store::apply`] wanted. `None` if the content is not what was
    /// promised, or if the clip is here by now.
    pub fn receive(
        &mut self,
        from: i64,
        clip: &ClipChange,
        payloads: Vec<Payload>,
    ) -> Result<Option<ClipRow>> {
        let Some(now) = &clip.now else { return Ok(None) };
        let capture = Capture { payloads, source: None, source_url: None, at: now.copied_at };
        let everything = settings::Capture { max_text: 0, max_image: 0, ..settings::Capture::default() };
        let content = match content::read(&capture, &everything)? {
            Reading::Content(content) if *content.hash.as_bytes() == clip.hash.0 => content,
            _ => {
                log::warn!("a clip from another device is not what was promised");
                return Ok(None);
            }
        };
        if content.kind == Kind::Files || content.sensitive {
            return Ok(None);
        }
        let thumbnail = match &content.picture {
            Some(picture) => picture.thumbnail()?,
            None => None,
        };
        let placed = payloads::place(&self.blobs, &content.payloads)?;

        let transaction = self.conn.transaction()?;
        let known = Known::read(&transaction, &clip.hash)?;
        let is_outdated = known.as_ref().is_some_and(|known| known.is_deleted && known.life >= clip.life);
        if mode(&transaction)? != NOTING || is_outdated || live(&transaction, &clip.hash)?.is_some() {
            drop(transaction);
            let files = placed.iter().filter_map(|placed| placed.file().map(str::to_owned)).collect();
            let unused = payloads::unnamed(&self.conn, files)?;
            self.blobs.remove(&unused);
            return Ok(None);
        }
        set_mode(&transaction, APPLYING)?;
        let app = now.app.as_ref().map(|(key, name)| SourceApp { key: key.clone(), name: name.clone() });
        let origin = Origin { app: app.as_ref(), url: now.url.as_deref(), at: now.copied_at };
        let extras = Extras {
            import: None,
            group: group_by_uid(&transaction, now.group.as_deref())?,
            pinned: now.pinned,
            used_at: Some(now.used_at.max(now.copied_at)),
            uses: now.uses,
            title: now.title.as_deref(),
            note: now.note.as_deref(),
            image_text: now.image_text.as_deref().filter(|_| content.picture.is_some()),
        };
        let id = ingest::insert(&transaction, &content, &origin, &extras, &placed, thumbnail.as_deref())?;
        let known = known.unwrap_or_default();
        let clocks = Known {
            life: clip.life.max(known.life),
            pin: clip.pin.max(known.pin),
            words: clip.words.max(known.words),
            folder: clip.folder.max(known.folder),
            is_deleted: false,
        };
        let device = device_by_key(&transaction, now.device.as_deref())?;
        clocks.write(&transaction, &clip.hash, Some(from), Some(device))?;
        set_mode(&transaction, NOTING)?;
        transaction.commit()?;
        Ok(Some(self.row(id)?))
    }

    /// Every stored format of the clip with this content, for a device that wants it. Nothing
    /// for a password.
    pub fn content_of(&self, hash: &Hash) -> Result<Option<Vec<Payload>>> {
        let Some(id) = live(&self.conn, hash)? else { return Ok(None) };
        let row = self.row(id)?;
        if row.sensitive || row.kind == Kind::Files {
            return Ok(None);
        }
        let mut payloads = self.payloads(id)?;
        // Paths of this computer mean nothing on another one.
        payloads.retain(|payload| payload.format != Format::Files);
        Ok(Some(payloads))
    }

    /// Which of these apps have no icon here.
    pub fn without_icon(&self, keys: &[String]) -> Result<Vec<String>> {
        let mut missing = Vec::new();
        for key in keys {
            if !self.has_app_icon(key)? {
                missing.push(key.clone());
            }
        }
        Ok(missing)
    }

    /// The icon of an app, by its key.
    pub fn icon_of(&self, key: &str) -> Result<Option<Vec<u8>>> {
        let icon = self
            .conn
            .prepare_cached("SELECT icon FROM apps WHERE key = ?")?
            .query_row([key], |row| row.get(0))
            .optional()?;
        Ok(icon.flatten())
    }

    /// The devices in the order they came, with this one and the removed ones.
    pub fn devices(&self) -> Result<Vec<Device>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, key, name, system, clock, is_removed, history, heard, seen_at, places
             FROM sync_devices ORDER BY id",
        )?;
        let devices = statement.query_map([], |row| {
            Ok(Device {
                id: row.get(0)?,
                key: row.get(1)?,
                name: row.get(2)?,
                system: row.get(3)?,
                clock: row.get(4)?,
                is_removed: row.get(5)?,
                heard: Head { history: row.get(6)?, seq: row.get(7)? },
                seen_at: row.get(8)?,
                places: row.get(9)?,
            })
        })?;
        Ok(devices.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds a device the user connected, also one that was removed before.
    pub fn add_device(&mut self, key: &str, name: &str, system: &str) -> Result<()> {
        let transaction = self.conn.transaction()?;
        let clock = tick(&transaction)?;
        transaction.execute(
            "INSERT INTO sync_devices (key, name, system, clock) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT DO UPDATE SET name = ?2, system = ?3, clock = ?4, is_removed = 0,
                 history = '', heard = 0",
            (key, name, system, clock),
        )?;
        transaction.commit()?;
        Ok(())
    }

    pub fn rename_device(&mut self, key: &str, name: &str) -> Result<()> {
        self.change_device(key, "UPDATE sync_devices SET name = ?3, clock = ?2 WHERE key = ?1", name.trim())
    }

    /// The other devices no longer talk to a removed one. It keeps the clips it has.
    pub fn remove_device(&mut self, key: &str) -> Result<()> {
        let sql = "UPDATE sync_devices SET is_removed = 1, clock = ?2, places = ?3 WHERE key = ?1";
        self.change_device(key, sql, "")
    }

    fn change_device(&mut self, key: &str, sql: &str, value: &str) -> Result<()> {
        let transaction = self.conn.transaction()?;
        let clock = tick(&transaction)?;
        if transaction.execute(sql, (key, clock, value))? == 0 {
            return Err(StoreError::Missing);
        }
        transaction.commit()?;
        Ok(())
    }

    /// The devices as they are told to the others.
    pub fn device_changes(&self) -> Result<Vec<DeviceChange>> {
        let devices = self.devices()?.into_iter().map(|device| DeviceChange {
            key: device.key,
            name: device.name,
            system: device.system,
            clock: device.clock,
            removed: device.is_removed,
        });
        Ok(devices.collect())
    }

    /// This device is here to stay, whatever the others heard of it before.
    pub fn keep_device(&mut self, key: &str) -> Result<()> {
        let sql = "UPDATE sync_devices SET is_removed = 0, clock = ?2, places = ?3 WHERE key = ?1";
        self.change_device(key, sql, "")
    }

    /// Takes in what another device knows about the devices. Says whether anything was new.
    pub fn apply_devices(&mut self, changes: &[DeviceChange]) -> Result<bool> {
        let transaction = self.conn.transaction()?;
        let mut is_new = false;
        for change in changes {
            let changed = transaction.execute(
                "INSERT INTO sync_devices (key, name, system, clock, is_removed) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT DO UPDATE SET name = ?2, system = ?3, clock = ?4, is_removed = ?5,
                     history = iif(is_removed AND NOT ?5, '', history),
                     heard = iif(is_removed AND NOT ?5, 0, heard)
                 WHERE ?4 > clock",
                (&change.key, &change.name, &change.system, change.clock, change.removed),
            )?;
            is_new |= changed > 0;
        }
        let newest = changes.iter().map(|change| change.clock).max().unwrap_or(0);
        see_clock(&transaction, newest)?;
        transaction.commit()?;
        Ok(is_new)
    }

    /// Everything up to `head` is known from a device now.
    pub fn set_heard(&mut self, device: i64, head: &Head) -> Result<()> {
        self.conn
            .prepare_cached("UPDATE sync_devices SET history = ?2, heard = ?3 WHERE id = ?1")?
            .execute((device, &head.history, head.seq))?;
        Ok(())
    }

    /// A device was there just now, in these places.
    pub fn set_seen(&mut self, device: i64, now: Millis, places: &str) -> Result<()> {
        self.conn
            .prepare_cached("UPDATE sync_devices SET seen_at = ?2, places = ?3 WHERE id = ?1")?
            .execute((device, now, places))?;
        Ok(())
    }

    /// Another device told where this one can be reached.
    pub fn set_places(&mut self, device: i64, places: &str) -> Result<()> {
        self.conn
            .prepare_cached("UPDATE sync_devices SET places = ?2 WHERE id = ?1")?
            .execute((device, places))?;
        Ok(())
    }

    /// Forgets clips that were deleted long ago.
    pub fn forget_deleted(&mut self, now: Millis) -> Result<()> {
        self.conn
            .prepare_cached("DELETE FROM sync_clips WHERE is_deleted = 1 AND life < ?")?
            .execute([(now - MEMORY_OF_DELETED) << TAG_BITS])?;
        Ok(())
    }

    fn my_key(&self) -> Result<Option<String>> {
        // This device is the first one that is written down.
        let sql = "SELECT key FROM sync_devices ORDER BY id LIMIT 1";
        Ok(self.conn.prepare_cached(sql)?.query_row([], |row| row.get(0)).optional()?)
    }
}

fn clip_now(row: &Row<'_>, me: &Option<String>) -> rusqlite::Result<ClipNow> {
    let app: Option<String> = row.get(17)?;
    let device: Option<String> = row.get(21)?;
    Ok(ClipNow {
        kind: row.get(8)?,
        size: row.get::<_, i64>(9)? as u64,
        copied_at: row.get(10)?,
        used_at: row.get(11)?,
        uses: row.get(12)?,
        pinned: row.get(13)?,
        title: row.get(14)?,
        note: row.get(15)?,
        group: row.get(16)?,
        app: app.map(|key| Ok::<_, rusqlite::Error>((key, row.get(18)?))).transpose()?,
        url: row.get(19)?,
        image_text: row.get::<_, Option<String>>(20)?.filter(|text| !text.is_empty()),
        device: device.or_else(|| me.clone()),
    })
}

fn mode(conn: &Connection) -> Result<i64> {
    Ok(conn.prepare_cached("SELECT mode FROM sync_state")?.query_row([], |row| row.get(0))?)
}

fn set_mode(conn: &Connection, mode: i64) -> Result<()> {
    conn.prepare_cached("UPDATE sync_state SET mode = ?")?.execute([mode])?;
    Ok(())
}

fn forget_everything(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "UPDATE sync_state SET mode = 0, seq = 0, history = '';
         DELETE FROM sync_clips; DELETE FROM sync_groups; DELETE FROM sync_devices;",
    )?;
    Ok(())
}

/// The time of a change that happens now.
fn tick(conn: &Connection) -> Result<Clock> {
    conn.prepare_cached("UPDATE sync_now SET seq = 0")?.execute([])?;
    Ok(conn.prepare_cached("SELECT clock FROM sync_now")?.query_row([], |row| row.get(0))?)
}

/// Numbers a change that another device made, so that a third one hears of it from here.
fn next_seq(conn: &Connection) -> Result<i64> {
    let mut statement = conn.prepare_cached("UPDATE sync_state SET seq = seq + 1 RETURNING seq")?;
    Ok(statement.query_row([], |row| row.get(0))?)
}

/// Changes of this device are later than everything it has heard of.
fn see_clock(conn: &Connection, newest: Clock) -> Result<()> {
    conn.prepare_cached("UPDATE sync_state SET time = max(time, ?)")?.execute([newest >> TAG_BITS])?;
    Ok(())
}

fn see_clocks(conn: &Connection, changes: &Changes) -> Result<()> {
    let clips = changes.clips.iter().flat_map(|clip| [clip.life, clip.pin, clip.words, clip.folder]);
    let groups = changes.groups.iter().flat_map(|group| [group.life, group.words, group.place]);
    see_clock(conn, clips.chain(groups).max().unwrap_or(0))
}

fn device_by_key(conn: &Connection, key: Option<&str>) -> Result<Option<i64>> {
    let mut statement = conn.prepare_cached(
        "SELECT id FROM sync_devices WHERE key = ? AND id > (SELECT min(id) FROM sync_devices)",
    )?;
    Ok(statement.query_row([key], |row| row.get(0)).optional()?)
}

fn group_by_uid(conn: &Connection, uid: Option<&str>) -> Result<Option<i64>> {
    let sql = "SELECT group_id FROM sync_groups WHERE uid = ? AND is_deleted = 0";
    Ok(conn.prepare_cached(sql)?.query_row([uid], |row| row.get(0)).optional()?.flatten())
}

/// The clip with this content, if it is here and not deleted.
fn live(conn: &Connection, hash: &Hash) -> Result<Option<ClipId>> {
    let sql =
        "SELECT id FROM clips WHERE hash = ? AND deleted_at IS NULL ORDER BY used_at DESC, id DESC LIMIT 1";
    Ok(conn.prepare_cached(sql)?.query_row([hash.0], |row| row.get(0).map(ClipId)).optional()?)
}

/// Clips that were not used since then would be erased here as soon as they came.
fn oldest_wanted(conn: &Connection, limits: &History, now: Millis) -> Result<Millis> {
    let by_age = if limits.max_days > 0 { now - DAY * Millis::from(limits.max_days) } else { Millis::MIN };
    if limits.max_clips == 0 {
        return Ok(by_age);
    }
    let by_number: Option<Millis> = conn
        .prepare_cached(
            "SELECT used_at FROM clips
             WHERE import IS NULL AND deleted_at IS NULL AND pinned = 0 AND group_id IS NULL
             ORDER BY max(used_at, loose_since) DESC LIMIT 1 OFFSET ?",
        )?
        .query_row([i64::from(limits.max_clips) - 1], |row| row.get(0))
        .optional()?;
    Ok(by_age.max(by_number.unwrap_or(Millis::MIN)))
}

/// The times of the last changes of a clip, as they are known here.
#[derive(Clone, Debug, Default, PartialEq)]
struct Known {
    life: Clock,
    pin: Clock,
    words: Clock,
    folder: Clock,
    is_deleted: bool,
}

impl Known {
    fn read(conn: &Connection, hash: &Hash) -> Result<Option<Known>> {
        let mut statement = conn
            .prepare_cached("SELECT life, pin, words, folder, is_deleted FROM sync_clips WHERE hash = ?")?;
        let known = statement.query_row([hash.0], |row| {
            Ok(Known {
                life: row.get(0)?,
                pin: row.get(1)?,
                words: row.get(2)?,
                folder: row.get(3)?,
                is_deleted: row.get(4)?,
            })
        });
        Ok(known.optional()?)
    }

    /// `from` is the device that knows all of this already. `device` is where the clip was last
    /// copied, or `None` to leave that as it is.
    fn write(
        &self,
        conn: &Connection,
        hash: &Hash,
        from: Option<i64>,
        device: Option<Option<i64>>,
    ) -> Result<()> {
        let seq = next_seq(conn)?;
        conn.prepare_cached(
            "INSERT INTO sync_clips (hash, seq, via, device, life, pin, words, folder, is_deleted)
             VALUES (?1, ?2, ?3, ?4, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT DO UPDATE SET seq = ?2, via = ?3, device = iif(?5, ?4, device),
                 life = ?6, pin = ?7, words = ?8, folder = ?9, is_deleted = ?10",
        )?
        .execute(params![
            hash.0,
            seq,
            from,
            device.flatten(),
            device.is_some(),
            self.life,
            self.pin,
            self.words,
            self.folder,
            self.is_deleted
        ])?;
        Ok(())
    }
}

fn apply_clip(
    conn: &Connection,
    from: i64,
    clip: &ClipChange,
    oldest: Millis,
    now: Millis,
    applied: &mut Applied,
) -> Result<()> {
    let known = Known::read(conn, &clip.hash)?;
    let mine = known.clone().unwrap_or_default();
    let Some(theirs) = &clip.now else {
        if clip.life > mine.life {
            let deleted = conn
                .prepare_cached("UPDATE clips SET deleted_at = ?2 WHERE hash = ?1 AND deleted_at IS NULL")?
                .execute((clip.hash.0, now))?;
            applied.note(deleted > 0);
            Known { life: clip.life, is_deleted: true, ..mine }.write(conn, &clip.hash, Some(from), None)?;
        }
        return Ok(());
    };
    if mine.is_deleted && mine.life >= clip.life {
        return Ok(());
    }
    let (id, was_away) = match live(conn, &clip.hash)? {
        Some(id) => (id, false),
        None => match bring_back(conn, &clip.hash)? {
            Some(id) => (id, true),
            None => {
                if theirs.pinned || theirs.group.is_some() || theirs.used_at > oldest {
                    applied.wanted.push(clip.clone());
                }
                return Ok(());
            }
        },
    };
    // A clip that is a secret here is none of the business of the others.
    if known.is_none() && !was_away {
        return Ok(());
    }

    // What a clip said that was deleted here does not count any more.
    let is_newer = |theirs: Clock, mine: Clock| theirs > mine || (was_away && theirs == mine);
    let mut changed = was_away;
    if is_newer(clip.pin, mine.pin) {
        let sql = "UPDATE clips SET pinned = ?2 WHERE id = ?1";
        changed |= conn.prepare_cached(sql)?.execute((id.0, theirs.pinned))? > 0;
    }
    if is_newer(clip.words, mine.words) {
        let sql = "UPDATE clips SET title = ?2, note = ?3 WHERE id = ?1";
        changed |= conn.prepare_cached(sql)?.execute((id.0, &theirs.title, &theirs.note))? > 0;
        texts::update(conn, id.0, None)?;
    }
    if is_newer(clip.folder, mine.folder) {
        let group = group_by_uid(conn, theirs.group.as_deref())?;
        let sql = "UPDATE clips SET group_id = ?2 WHERE id = ?1";
        changed |= conn.prepare_cached(sql)?.execute((id.0, group))? > 0;
    }
    if let Some(text) = &theirs.image_text {
        changed |= take_image_text(conn, id, text)?;
    }
    let copied_later = copy_later(conn, id, theirs)?;
    changed |= copied_later;
    let sql = "UPDATE clips SET used_at = max(used_at, ?2), uses = max(uses, ?3)
               WHERE id = ?1 AND (used_at < ?2 OR uses < ?3)";
    changed |= conn.prepare_cached(sql)?.execute((id.0, theirs.used_at, theirs.uses))? > 0;

    let clocks = Known {
        life: mine.life.max(clip.life),
        pin: mine.pin.max(clip.pin),
        words: mine.words.max(clip.words),
        folder: mine.folder.max(clip.folder),
        is_deleted: false,
    };
    if changed || Some(&clocks) != known.as_ref() {
        let device = if copied_later { Some(device_by_key(conn, theirs.device.as_deref())?) } else { None };
        // It has to hear what this device knew better.
        let knows_all = clocks.life == clip.life
            && (clocks.pin, clocks.words, clocks.folder) == (clip.pin, clip.words, clip.folder)
            && used_at(conn, id)? == theirs.used_at;
        clocks.write(conn, &clip.hash, knows_all.then_some(from), device)?;
    }
    applied.note(changed);
    Ok(())
}

fn used_at(conn: &Connection, id: ClipId) -> Result<Millis> {
    let mut statement = conn.prepare_cached("SELECT used_at FROM clips WHERE id = ?")?;
    Ok(statement.query_row([id.0], |row| row.get(0))?)
}

/// Takes a clip out of the deleted ones, if it is still among them.
fn bring_back(conn: &Connection, hash: &Hash) -> Result<Option<ClipId>> {
    let sql = "UPDATE clips SET deleted_at = NULL
               WHERE id = (SELECT max(id) FROM clips WHERE hash = ? AND deleted_at IS NOT NULL) RETURNING id";
    Ok(conn.prepare_cached(sql)?.query_row([hash.0], |row| row.get(0).map(ClipId)).optional()?)
}

/// The app and the page of the newest copy count, like for copies on this device.
fn copy_later(conn: &Connection, id: ClipId, theirs: &ClipNow) -> Result<bool> {
    let changed = conn
        .prepare_cached("UPDATE clips SET copied_at = ?2 WHERE id = ?1 AND copied_at < ?2")?
        .execute((id.0, theirs.copied_at))?;
    if changed == 0 {
        return Ok(false);
    }
    if theirs.app.is_some() || theirs.url.is_some() {
        let app = theirs.app.as_ref().map(|(key, name)| SourceApp { key: key.clone(), name: name.clone() });
        let app = app.map(|app| apps::remember(conn, &app)).transpose()?;
        conn.prepare_cached("UPDATE clips SET app = ?2, source_url = ?3 WHERE id = ?1")?.execute((
            id.0,
            app,
            &theirs.url,
        ))?;
        texts::update(conn, id.0, None)?;
    }
    Ok(true)
}

/// Another device may be able to read text in images, and this one not.
fn take_image_text(conn: &Connection, id: ClipId, text: &str) -> Result<bool> {
    let changed = conn
        .prepare_cached(
            "UPDATE clips SET image_text = ?2, preview = ?3, chars = ?4, lines = ?5
             WHERE id = ?1 AND kind = ?6 AND ifnull(image_text, '') = ''",
        )?
        .execute(params![
            id.0,
            text,
            super::preview::start(text),
            ingest::chars(text),
            ingest::lines(text),
            Kind::Image as u8
        ])?;
    if changed > 0 {
        texts::update(conn, id.0, Some(text))?;
    }
    Ok(changed > 0)
}

/// What is known here of a group.
struct KnownGroup {
    id: Option<i64>,
    life: Clock,
    words: Clock,
    place: Clock,
    is_deleted: bool,
}

fn known_group(conn: &Connection, uid: &str) -> Result<Option<KnownGroup>> {
    let sql = "SELECT group_id, life, words, place, is_deleted FROM sync_groups WHERE uid = ?";
    let known = conn.prepare_cached(sql)?.query_row([uid], |row| {
        Ok(KnownGroup {
            id: row.get(0)?,
            life: row.get(1)?,
            words: row.get(2)?,
            place: row.get(3)?,
            is_deleted: row.get(4)?,
        })
    });
    Ok(known.optional()?)
}

/// The groups come in any order, so one waits until the group it is in is there.
fn apply_groups(conn: &Connection, from: i64, changes: &[GroupChange], applied: &mut Applied) -> Result<()> {
    let coming: HashSet<&str> =
        changes.iter().filter(|group| group.now.is_some()).map(|group| group.uid.as_str()).collect();
    let mut waiting: Vec<&GroupChange> = changes.iter().collect();
    // A group that goes lets the ones inside it go first.
    waiting.sort_by_key(|group| (group.now.is_none(), std::cmp::Reverse(group.uid.len())));
    let mut done: HashSet<&str> = HashSet::new();
    while !waiting.is_empty() {
        let (ready, later): (Vec<_>, Vec<_>) = waiting.iter().copied().partition(|group| {
            let parent = group.now.as_ref().and_then(|now| now.parent.as_deref());
            parent.is_none_or(|parent| !coming.contains(parent) || done.contains(parent))
        });
        // Two groups inside each other. That cannot be, so neither waits any longer.
        let (ready, later) = if ready.is_empty() { (later, Vec::new()) } else { (ready, later) };
        for group in ready {
            apply_group(conn, from, group, applied)?;
            done.insert(&group.uid);
        }
        waiting = later;
    }
    let parents: Vec<Option<i64>> = conn
        .prepare_cached("SELECT DISTINCT parent FROM groups")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if applied.changed {
        for parent in parents {
            groups::close_gaps(conn, parent)?;
        }
    }
    Ok(())
}

fn apply_group(conn: &Connection, from: i64, group: &GroupChange, applied: &mut Applied) -> Result<()> {
    let known = known_group(conn, &group.uid)?;
    let (life, words, place) =
        known.as_ref().map_or((0, 0, 0), |known| (known.life, known.words, known.place));
    let id = known.as_ref().filter(|known| !known.is_deleted).and_then(|known| known.id);
    let mut is_deleted = known.as_ref().is_some_and(|known| known.is_deleted);
    let mut old_id = known.as_ref().and_then(|known| known.id);

    match &group.now {
        None if group.life > life => {
            if let Some(id) = id {
                // A group inside it that the other device does not know stays.
                conn.execute(
                    "UPDATE groups SET parent = NULL
                     WHERE parent = ?1 AND id IN (SELECT group_id FROM sync_groups WHERE is_deleted = 0)",
                    [id],
                )?;
                conn.execute("DELETE FROM groups WHERE id = ?", [id])?;
                applied.note(true);
            }
            is_deleted = true;
        }
        Some(now) if id.is_none() && group.life > life => {
            let parent = group_by_uid(conn, now.parent.as_deref())?;
            let color = GroupColor::from_u8(now.color);
            let new = groups::add(conn, &now.name, color, parent.map(GroupId), None)?.0;
            conn.execute("UPDATE groups SET position = ? WHERE id = ?", (now.position, new))?;
            (old_id, is_deleted) = (Some(new), false);
            applied.note(true);
        }
        Some(now) => {
            if let Some(id) = id {
                if group.words > words {
                    let color = GroupColor::from_u8(now.color) as u8;
                    conn.execute(
                        "UPDATE groups SET name = ?, color = ? WHERE id = ?",
                        (&now.name, color, id),
                    )?;
                    applied.note(true);
                }
                if group.place > place {
                    let parent = group_by_uid(conn, now.parent.as_deref())?;
                    let parent = parent.filter(|parent| !is_inside(conn, *parent, id).unwrap_or(true));
                    conn.execute(
                        "UPDATE groups SET parent = ?, position = ? WHERE id = ?",
                        (parent, now.position, id),
                    )?;
                    applied.note(true);
                }
            }
        }
        None => {}
    }

    let newer = (life.max(group.life), words.max(group.words), place.max(group.place));
    let from = (newer == (group.life, group.words, group.place)).then_some(from);
    if known.is_none() || newer != (life, words, place) {
        conn.prepare_cached(
            "INSERT INTO sync_groups (uid, group_id, seq, via, life, words, place, is_deleted)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (uid) DO UPDATE SET group_id = ?2, seq = ?3, via = ?4, life = ?5, words = ?6,
                 place = ?7, is_deleted = ?8",
        )?
        .execute(params![
            group.uid,
            old_id,
            next_seq(conn)?,
            from,
            newer.0,
            newer.1,
            newer.2,
            is_deleted
        ])?;
    }
    Ok(())
}

/// Whether `group` is `outer` or somewhere inside it.
fn is_inside(conn: &Connection, group: i64, outer: i64) -> Result<bool> {
    let sql = format!("{} SELECT 1 FROM inside WHERE id = ?", super::filter::INSIDE);
    Ok(conn.prepare_cached(&sql)?.exists((outer, group))?)
}

#[cfg(test)]
mod tests;
