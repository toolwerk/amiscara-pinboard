-- When the calendars or repositories of a connection were last read, and
-- whether somebody waits for a fresh list.
ALTER TABLE connections ADD COLUMN seen_at TEXT NOT NULL DEFAULT '';
ALTER TABLE connections ADD COLUMN stale INTEGER NOT NULL DEFAULT 0;
