-- Version 3: clips that came from another program, from files or from an export.

CREATE TABLE imports (
    id     INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL, -- the name people know, such as "Ditto"
    at     INTEGER NOT NULL
) STRICT;

-- NULL for what Copyard recorded itself. A clip loses the mark when the same content is
-- copied again, because from then on it is a copy like every other.
ALTER TABLE clips ADD COLUMN import INTEGER REFERENCES imports (id);
-- Folders that were made for an import.
ALTER TABLE groups ADD COLUMN import INTEGER REFERENCES imports (id);

-- The clips the limits of the history can take away, the oldest first, and everything they
-- ask about imported ones.
CREATE INDEX clips_loose ON clips (used_at, id)
    WHERE import IS NULL AND deleted_at IS NULL AND pinned = 0 AND group_id IS NULL;
CREATE INDEX clips_imported ON clips (import, deleted_at, pinned, group_id, used_at, size)
    WHERE import IS NOT NULL;

-- What an import wrote on clips that were there before, so that it can be taken back.
CREATE TABLE import_additions (
    clip     INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
    import   INTEGER NOT NULL REFERENCES imports (id) ON DELETE CASCADE,
    group_id INTEGER,
    pinned   INTEGER NOT NULL,
    title    TEXT,
    note     TEXT,
    PRIMARY KEY (clip, import)
) STRICT, WITHOUT ROWID;
