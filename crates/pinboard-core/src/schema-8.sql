-- tags: names as JSON. repeat: "2 week", with the day of the month behind
-- it for months and years, so that the 31st does not drift to the 28th.
-- done_at is written by the triggers below, whoever finishes a note.
ALTER TABLE notes ADD COLUMN tags TEXT NOT NULL DEFAULT '[]';
ALTER TABLE notes ADD COLUMN repeat TEXT;
ALTER TABLE notes ADD COLUMN done_at TEXT;
ALTER TABLE notes ADD COLUMN archived_at TEXT;
UPDATE notes SET done_at = updated_at WHERE done;

CREATE TRIGGER notes_done AFTER UPDATE OF done ON notes WHEN NEW.done <> OLD.done
BEGIN
  UPDATE notes SET done_at = CASE WHEN NEW.done THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END WHERE id = NEW.id;
END;
-- Only finished notes lie in the archive.
CREATE TRIGGER notes_reopened AFTER UPDATE OF done ON notes WHEN NOT NEW.done AND NEW.archived_at IS NOT NULL
BEGIN
  UPDATE notes SET archived_at = NULL WHERE id = NEW.id;
END;

-- archive_after: days until finished notes go to the archive, 0 never.
ALTER TABLE boards ADD COLUMN template INTEGER NOT NULL DEFAULT 0;
ALTER TABLE boards ADD COLUMN archive_after INTEGER NOT NULL DEFAULT 0;
