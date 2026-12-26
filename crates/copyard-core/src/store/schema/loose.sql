-- Version 4: clips that lose the protection of their pin or their folder.

-- When that happened, or 0. The limits of the history count from then on. Otherwise a clip
-- that was not used for a long time would be erased as soon as it is unpinned.
ALTER TABLE clips ADD COLUMN loose_since INTEGER NOT NULL DEFAULT 0;

-- The clips of a folder that is deleted come here too.
CREATE TRIGGER clips_loosened AFTER UPDATE OF pinned, group_id ON clips
WHEN new.pinned = 0 AND new.group_id IS NULL AND (old.pinned = 1 OR old.group_id IS NOT NULL)
BEGIN
    UPDATE clips SET loose_since = CAST(round(unixepoch('subsec') * 1000) AS INTEGER) WHERE id = new.id;
END;

-- The clips the limits of the history can take away, in the order they go.
DROP INDEX clips_loose;
CREATE INDEX clips_loose ON clips (max(used_at, loose_since), id)
    WHERE import IS NULL AND deleted_at IS NULL AND pinned = 0 AND group_id IS NULL;
