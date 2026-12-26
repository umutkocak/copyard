-- Version 1. Released versions of this file never change; see schema.rs for the next step.

CREATE TABLE apps (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    key  TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    icon BLOB
) STRICT;

CREATE TABLE groups (
    id       INTEGER PRIMARY KEY AUTOINCREMENT,
    parent   INTEGER REFERENCES groups (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    name     TEXT NOT NULL,
    color    INTEGER NOT NULL,
    auto     INTEGER NOT NULL DEFAULT 0
) STRICT;

CREATE INDEX groups_by_parent ON groups (parent, position);

CREATE TABLE rules (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    group_id  INTEGER NOT NULL REFERENCES groups (id) ON DELETE CASCADE,
    condition TEXT NOT NULL -- JSON
) STRICT;

CREATE INDEX rules_by_group ON rules (group_id);

-- Ids are never used twice, because the interface caches pictures by them.
CREATE TABLE clips (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    hash       BLOB NOT NULL,
    kind       INTEGER NOT NULL,
    app        INTEGER REFERENCES apps (id),
    group_id   INTEGER REFERENCES groups (id) ON DELETE SET NULL,
    pinned     INTEGER NOT NULL DEFAULT 0,
    copied_at  INTEGER NOT NULL,
    used_at    INTEGER NOT NULL,
    uses       INTEGER NOT NULL DEFAULT 0,
    deleted_at INTEGER,
    size       INTEGER NOT NULL,
    chars      INTEGER NOT NULL,
    lines      INTEGER NOT NULL,
    width      INTEGER,
    height     INTEGER,
    files      INTEGER NOT NULL,
    language   TEXT,
    rich       INTEGER NOT NULL,
    sensitive  INTEGER NOT NULL,
    title      TEXT,
    preview    TEXT NOT NULL,
    source_url TEXT,
    note       TEXT,
    image_text TEXT -- NULL until someone looked for text in the image
) STRICT;

-- Lists walk one of these indexes. They hold every column a list filters by, so the walk
-- never has to read a clip that is not shown.
CREATE INDEX clips_by_time ON clips (used_at DESC, id DESC, kind, app, group_id, pinned)
    WHERE deleted_at IS NULL;
CREATE INDEX clips_by_group ON clips (group_id, used_at DESC, id DESC, kind, app, pinned, deleted_at)
    WHERE group_id IS NOT NULL;
CREATE INDEX clips_pinned ON clips (used_at DESC, id DESC, kind, app, pinned)
    WHERE pinned = 1 AND deleted_at IS NULL;
-- The clips the user wrote something on.
CREATE INDEX clips_named ON clips (used_at DESC, id DESC, kind, app, group_id, pinned)
    WHERE (title IS NOT NULL OR note IS NOT NULL) AND deleted_at IS NULL;

-- The passwords and keys that do not stay.
CREATE INDEX clips_secret ON clips (used_at, size)
    WHERE sensitive = 1 AND pinned = 0 AND group_id IS NULL AND deleted_at IS NULL;

CREATE INDEX clips_by_hash ON clips (hash);
CREATE INDEX clips_deleted ON clips (deleted_at) WHERE deleted_at IS NOT NULL;
CREATE INDEX clips_unread ON clips (used_at DESC, id DESC)
    WHERE kind = 6 AND image_text IS NULL AND deleted_at IS NULL;

-- Either `data` or `file` is set. `file` names a file in the blobs folder.
CREATE TABLE payloads (
    clip     INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    format   TEXT NOT NULL,
    size     INTEGER NOT NULL,
    data     BLOB,
    file     TEXT,
    PRIMARY KEY (clip, position)
) STRICT;

CREATE INDEX payloads_by_file ON payloads (file, size) WHERE file IS NOT NULL;

CREATE TABLE thumbnails (
    clip INTEGER PRIMARY KEY REFERENCES clips (id) ON DELETE CASCADE,
    png  BLOB NOT NULL
) STRICT;

-- What search looks at, folded: `body` is the text of the clip, `extra` its title, note,
-- app name and the site it is from.
CREATE TABLE texts (
    clip  INTEGER PRIMARY KEY REFERENCES clips (id) ON DELETE CASCADE,
    body  TEXT NOT NULL,
    extra TEXT NOT NULL
) STRICT;

-- The text is folded already, so the index only has to compare it as it is. Without
-- positions and sizes it needs about a fifth of the space.
CREATE VIRTUAL TABLE search USING fts5 (
    body,
    extra,
    content = 'texts',
    content_rowid = 'clip',
    tokenize = 'trigram case_sensitive 1',
    detail = none,
    columnsize = 0
);

-- One row, 1 from the moment a clip or a text was erased until its last traces are gone too.
CREATE TABLE upkeep (traces INTEGER NOT NULL) STRICT;
INSERT INTO upkeep VALUES (0);

-- How many clips there are and how large they are, without the deleted ones, so that no
-- list has to count rows. 0 stands for "no app" and "no group".
CREATE TABLE tallies (
    group_id INTEGER NOT NULL,
    kind     INTEGER NOT NULL,
    app      INTEGER NOT NULL,
    pinned   INTEGER NOT NULL,
    clips    INTEGER NOT NULL,
    bytes    INTEGER NOT NULL,
    PRIMARY KEY (group_id, kind, app, pinned)
) STRICT, WITHOUT ROWID;

CREATE TRIGGER clips_added AFTER INSERT ON clips WHEN new.deleted_at IS NULL
BEGIN
    INSERT INTO tallies (group_id, kind, app, pinned, clips, bytes)
    VALUES (ifnull(new.group_id, 0), new.kind, ifnull(new.app, 0), new.pinned, 1, new.size)
    ON CONFLICT DO UPDATE SET clips = clips + 1, bytes = bytes + new.size;
END;

CREATE TRIGGER clips_removed AFTER DELETE ON clips WHEN old.deleted_at IS NULL
BEGIN
    UPDATE tallies SET clips = clips - 1, bytes = bytes - old.size
    WHERE group_id = ifnull(old.group_id, 0) AND kind = old.kind
        AND app = ifnull(old.app, 0) AND pinned = old.pinned;
END;

CREATE TRIGGER clips_changed
AFTER UPDATE OF group_id, kind, app, pinned, deleted_at, size ON clips
BEGIN
    UPDATE tallies SET clips = clips - 1, bytes = bytes - old.size
    WHERE old.deleted_at IS NULL
        AND group_id = ifnull(old.group_id, 0) AND kind = old.kind
        AND app = ifnull(old.app, 0) AND pinned = old.pinned;
    INSERT INTO tallies (group_id, kind, app, pinned, clips, bytes)
    SELECT ifnull(new.group_id, 0), new.kind, ifnull(new.app, 0), new.pinned, 1, new.size
    WHERE new.deleted_at IS NULL
    ON CONFLICT DO UPDATE SET clips = clips + 1, bytes = bytes + new.size;
END;
