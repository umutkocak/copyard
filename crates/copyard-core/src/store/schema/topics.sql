-- Version 5: groups that make themselves.

-- NULL until the clip was looked at, 0 when it fits no topic.
ALTER TABLE clips ADD COLUMN topic INTEGER;

CREATE INDEX clips_by_topic ON clips (topic, used_at DESC, id DESC) WHERE deleted_at IS NULL AND topic > 0;
CREATE INDEX clips_without_topic ON clips (id) WHERE deleted_at IS NULL AND topic IS NULL;
