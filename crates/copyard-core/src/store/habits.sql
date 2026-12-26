-- Version 2. What is usually pasted into which app.

-- One row for all pastes of a clip into an app, not one for each, so nobody can read here
-- what was pasted when. `worth` is the time at which a single paste would count as much as
-- all of them together. It only changes with the next paste, so the index has the order
-- of a list at any time.
CREATE TABLE habits (
    target INTEGER NOT NULL REFERENCES apps (id) ON DELETE CASCADE,
    clip   INTEGER NOT NULL REFERENCES clips (id) ON DELETE CASCADE,
    worth  INTEGER NOT NULL,
    PRIMARY KEY (target, clip)
) STRICT, WITHOUT ROWID;

CREATE INDEX habits_by_worth ON habits (target, worth DESC, clip DESC);
CREATE INDEX habits_by_clip ON habits (clip);

-- A clip that becomes a password when it is edited loses its habits.
CREATE TRIGGER habits_of_secrets AFTER UPDATE OF sensitive ON clips WHEN new.sensitive = 1
BEGIN
    DELETE FROM habits WHERE clip = new.id;
END;
