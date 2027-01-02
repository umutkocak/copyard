-- Version 6: what other devices of the user have to hear about. All of it is empty until
-- someone connects a second device, and the triggers do nothing until then.

-- One row. `mode` is 0 when there is nothing to note, 1 when every change is noted, and 2
-- while changes from another device are written. `seq` numbers the changes of this device, and
-- `time` is the newest time in any change. `tag` keeps two devices apart that change something
-- in the same millisecond. `history` is a new one each time the numbers start over.
CREATE TABLE sync_state (
    mode    INTEGER NOT NULL,
    seq     INTEGER NOT NULL,
    time    INTEGER NOT NULL,
    tag     INTEGER NOT NULL,
    history TEXT NOT NULL
) STRICT;
INSERT INTO sync_state VALUES (0, 0, 0, 0, '');

-- The devices, this one as well. `heard` is the last change of theirs that is known here, and
-- `history` the one it belongs to. `places` is where a device was last reached.
CREATE TABLE sync_devices (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    key        TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    system     TEXT NOT NULL,
    clock      INTEGER NOT NULL,
    is_removed INTEGER NOT NULL DEFAULT 0,
    history    TEXT NOT NULL DEFAULT '',
    heard      INTEGER NOT NULL DEFAULT 0,
    seen_at    INTEGER,
    places     TEXT NOT NULL DEFAULT ''
) STRICT;

-- When each part of a clip last changed. The later change wins, whatever device made it. What
-- a clip is now stands in `clips`. `via` is the device that told of the last change, and
-- `device` the one it was last copied on, NULL for this one.
CREATE TABLE sync_clips (
    hash       BLOB PRIMARY KEY,
    seq        INTEGER NOT NULL,
    via        INTEGER,
    device     INTEGER,
    life       INTEGER NOT NULL,
    pin        INTEGER NOT NULL,
    words      INTEGER NOT NULL,
    folder     INTEGER NOT NULL,
    is_deleted INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX sync_clips_by_seq ON sync_clips (seq);
CREATE INDEX sync_clips_deleted ON sync_clips (life) WHERE is_deleted = 1;

-- The same for groups. `uid` is the same on every device. It comes from the names of the
-- folders around it, so that “Work” on one device and “Work” on another are one folder. Without a
-- `group_id` it was deleted before this device ever had it.
CREATE TABLE sync_groups (
    uid        TEXT PRIMARY KEY,
    group_id   INTEGER UNIQUE,
    seq        INTEGER NOT NULL,
    via        INTEGER,
    life       INTEGER NOT NULL,
    words      INTEGER NOT NULL,
    place      INTEGER NOT NULL,
    is_deleted INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- The next change, and when it happened. Later than every other one, even if the clock of a
-- device is wrong.
CREATE VIEW sync_now AS SELECT mode, seq, time * 65536 + tag AS clock FROM sync_state;
CREATE TRIGGER sync_tick INSTEAD OF UPDATE OF seq ON sync_now
BEGIN
    UPDATE sync_state
    SET seq = seq + 1, time = max(time + 1, CAST(round(unixepoch('subsec') * 1000) AS INTEGER));
END;

-- Passwords and files stay where they are, so nothing is noted of them: 7 is a list of files.
CREATE TRIGGER sync_clip_added AFTER INSERT ON clips
WHEN (SELECT mode FROM sync_state) = 1
    AND new.deleted_at IS NULL AND new.sensitive = 0 AND new.kind <> 7
BEGIN
    UPDATE sync_now SET seq = 0;
    INSERT INTO sync_clips (hash, seq, life, pin, words, folder, is_deleted)
    SELECT new.hash, seq, clock, iif(new.pinned, clock, 0),
        iif(new.title IS NULL AND new.note IS NULL, 0, clock), iif(new.group_id IS NULL, 0, clock), 0
    FROM sync_now WHERE true
    ON CONFLICT DO UPDATE SET seq = excluded.seq, via = NULL, device = NULL, life = excluded.life,
        pin = iif(is_deleted, excluded.life, max(pin, excluded.pin)),
        words = iif(is_deleted, excluded.life, max(words, excluded.words)),
        folder = iif(is_deleted, excluded.life, max(folder, excluded.folder)),
        is_deleted = 0;
END;

CREATE TRIGGER sync_clip_used AFTER UPDATE OF copied_at, used_at ON clips
WHEN (SELECT mode FROM sync_state) = 1
    AND (new.copied_at > old.copied_at OR new.used_at > old.used_at)
    AND new.deleted_at IS NULL AND new.sensitive = 0 AND new.kind <> 7
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_clips SET (seq, via, life, device) = (
        SELECT now.seq, NULL, iif(new.copied_at > old.copied_at, clock, life),
            iif(new.copied_at > old.copied_at, NULL, device)
        FROM sync_now AS now
    ) WHERE hash = new.hash;
END;

CREATE TRIGGER sync_clip_pinned AFTER UPDATE OF pinned ON clips
WHEN (SELECT mode FROM sync_state) = 1 AND new.pinned <> old.pinned
    AND new.deleted_at IS NULL AND new.sensitive = 0 AND new.kind <> 7
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_clips SET (seq, via, pin) = (SELECT seq, NULL, clock FROM sync_now) WHERE hash = new.hash;
END;

CREATE TRIGGER sync_clip_named AFTER UPDATE OF title, note ON clips
WHEN (SELECT mode FROM sync_state) = 1 AND (new.title IS NOT old.title OR new.note IS NOT old.note)
    AND new.deleted_at IS NULL AND new.sensitive = 0 AND new.kind <> 7
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_clips SET (seq, via, words) = (SELECT seq, NULL, clock FROM sync_now) WHERE hash = new.hash;
END;

CREATE TRIGGER sync_clip_filed AFTER UPDATE OF group_id ON clips
WHEN (SELECT mode FROM sync_state) = 1 AND new.group_id IS NOT old.group_id
    AND new.deleted_at IS NULL AND new.sensitive = 0 AND new.kind <> 7
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_clips SET (seq, via, folder) = (SELECT seq, NULL, clock FROM sync_now) WHERE hash = new.hash;
END;

CREATE TRIGGER sync_clip_read AFTER UPDATE OF image_text ON clips
WHEN (SELECT mode FROM sync_state) = 1 AND new.image_text <> '' AND new.image_text IS NOT old.image_text
    AND new.deleted_at IS NULL
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_clips SET (seq, via) = (SELECT seq, NULL FROM sync_now) WHERE hash = new.hash;
END;

-- The user deleted a clip or brought it back. What the limits of the history take away is
-- erased without this, so it stays on the other devices.
CREATE TRIGGER sync_clip_deleted AFTER UPDATE OF deleted_at ON clips
WHEN (SELECT mode FROM sync_state) = 1 AND (new.deleted_at IS NULL) <> (old.deleted_at IS NULL)
    AND new.sensitive = 0 AND new.kind <> 7
BEGIN
    UPDATE sync_now SET seq = 0;
    INSERT INTO sync_clips (hash, seq, life, pin, words, folder, is_deleted)
    SELECT new.hash, seq, clock, iif(new.pinned, clock, 0),
        iif(new.title IS NULL AND new.note IS NULL, 0, clock), iif(new.group_id IS NULL, 0, clock),
        NOT EXISTS (SELECT 1 FROM clips WHERE hash = new.hash AND deleted_at IS NULL)
    FROM sync_now WHERE true
    ON CONFLICT DO UPDATE SET seq = excluded.seq, via = NULL, life = excluded.life,
        is_deleted = excluded.is_deleted;
END;

-- Another text is another clip for the other devices: the old one goes, a new one comes.
CREATE TRIGGER sync_clip_edited AFTER UPDATE OF hash ON clips
WHEN (SELECT mode FROM sync_state) = 1 AND new.hash <> old.hash AND new.deleted_at IS NULL
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_clips SET (seq, via, life, is_deleted) = (SELECT seq, NULL, clock, 1 FROM sync_now)
    WHERE hash = old.hash
        AND NOT EXISTS (SELECT 1 FROM clips WHERE hash = old.hash AND deleted_at IS NULL);
    UPDATE sync_now SET seq = 0;
    INSERT INTO sync_clips (hash, seq, life, pin, words, folder, is_deleted)
    SELECT new.hash, seq, clock, clock, clock, clock, 0
    FROM sync_now WHERE new.sensitive = 0 AND new.kind <> 7
    ON CONFLICT DO UPDATE SET seq = excluded.seq, via = NULL, device = NULL, life = excluded.life,
        pin = excluded.pin, words = excluded.words, folder = excluded.folder, is_deleted = 0;
END;

-- Erased by the limits of this device. If another one still has the clip and tells of it again,
-- what it knows counts.
CREATE TRIGGER sync_clip_erased AFTER DELETE ON clips
WHEN (SELECT mode FROM sync_state) <> 0
BEGIN
    UPDATE sync_clips SET pin = 0, words = 0, folder = 0
    WHERE hash = old.hash AND is_deleted = 0
        AND NOT EXISTS (SELECT 1 FROM clips WHERE hash = old.hash AND deleted_at IS NULL);
END;

CREATE TRIGGER sync_group_added AFTER INSERT ON groups
WHEN (SELECT mode FROM sync_state) = 1
BEGIN
    UPDATE sync_now SET seq = 0;
    -- An undo brings a group back under its old number.
    UPDATE sync_groups
    SET (seq, via, life, words, place, is_deleted) = (SELECT seq, NULL, clock, clock, clock, 0 FROM sync_now)
    WHERE group_id = new.id;
    INSERT INTO sync_groups (uid, group_id, seq, life, words, place, is_deleted)
    SELECT path || iif(EXISTS (SELECT 1 FROM sync_groups WHERE uid = path AND is_deleted = 0),
            char(31) || hex(randomblob(8)), ''),
        new.id, seq, clock, clock, clock, 0
    FROM sync_now, (
        SELECT ifnull((SELECT uid FROM sync_groups WHERE group_id = new.parent) || char(30), '')
            || lower(new.name) AS path
    )
    WHERE NOT EXISTS (SELECT 1 FROM sync_groups WHERE group_id = new.id)
    ON CONFLICT (uid) DO UPDATE SET group_id = excluded.group_id, seq = excluded.seq, via = NULL,
        life = excluded.life, words = excluded.words, place = excluded.place, is_deleted = 0;
END;

CREATE TRIGGER sync_group_named AFTER UPDATE OF name, color ON groups
WHEN (SELECT mode FROM sync_state) = 1 AND (new.name <> old.name OR new.color <> old.color)
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_groups SET (seq, via, words) = (SELECT seq, NULL, clock FROM sync_now)
    WHERE group_id = new.id;
END;

CREATE TRIGGER sync_group_moved AFTER UPDATE OF parent, position ON groups
WHEN (SELECT mode FROM sync_state) = 1
    AND (new.parent IS NOT old.parent OR new.position <> old.position)
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_groups SET (seq, via, place) = (SELECT seq, NULL, clock FROM sync_now)
    WHERE group_id = new.id;
END;

CREATE TRIGGER sync_group_deleted AFTER DELETE ON groups
WHEN (SELECT mode FROM sync_state) = 1
BEGIN
    UPDATE sync_now SET seq = 0;
    UPDATE sync_groups SET (seq, via, life, is_deleted) = (SELECT seq, NULL, clock, 1 FROM sync_now)
    WHERE group_id = old.id;
END;
