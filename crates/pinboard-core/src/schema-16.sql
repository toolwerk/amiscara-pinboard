-- A time for the day a note is due, in the time zone of the server, and a
-- reminder so many minutes before it. remind_by: who wanted it, and hears it
-- while nobody looks after the note.
ALTER TABLE notes ADD COLUMN due_time TEXT;
ALTER TABLE notes ADD COLUMN remind INTEGER;
ALTER TABLE notes ADD COLUMN remind_by TEXT;

-- Notes on which nothing has happened for so many days fade. 0: never.
ALTER TABLE boards ADD COLUMN fade_after INTEGER NOT NULL DEFAULT 0;

-- Addresses for calendars. Each shows what its account may see.
CREATE TABLE feeds (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  scope TEXT NOT NULL CHECK (scope IN ('mine','all','board')),
  board_id TEXT REFERENCES boards(id),
  name TEXT NOT NULL,
  token_hash TEXT NOT NULL UNIQUE,
  sealed TEXT NOT NULL,
  created_at TEXT NOT NULL,
  last_used_at TEXT
) STRICT;
CREATE INDEX feeds_account ON feeds(account_id);

-- Reminders, and contributions that wait for somebody. Those belong to a
-- board and not to a note.
DROP VIEW inbox;
CREATE TABLE notifications_new (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  kind TEXT NOT NULL CHECK (kind IN ('assigned','helper','mention','comment','due','remind','entry')),
  note_id INTEGER REFERENCES notes(id),
  board_id TEXT REFERENCES boards(id),
  comment_id INTEGER REFERENCES comments(id),
  actor TEXT NOT NULL,
  occasion TEXT UNIQUE,
  created_at TEXT NOT NULL,
  read_at TEXT,
  mailed INTEGER NOT NULL DEFAULT 0,
  pushed INTEGER NOT NULL DEFAULT 0,
  CHECK (note_id IS NOT NULL OR board_id IS NOT NULL)
);
INSERT INTO notifications_new (id, account_id, kind, note_id, comment_id, actor, occasion, created_at, read_at, mailed, pushed)
  SELECT id, account_id, kind, note_id, comment_id, actor, occasion, created_at, read_at, mailed, pushed FROM notifications;
DROP TABLE notifications;
ALTER TABLE notifications_new RENAME TO notifications;
CREATE INDEX notifications_account ON notifications(account_id, read_at);
CREATE VIEW inbox AS
SELECT x.id, x.account_id, x.kind, COALESCE(x.note_id, 0) AS note_id, x.actor, x.created_at, x.read_at, x.mailed, x.pushed,
  COALESCE(n.title, '') AS title, CASE WHEN n.due_time IS NULL THEN n.due ELSE n.due || 'T' || n.due_time END AS due,
  b.id AS board_id, b.title AS board, c.body AS text
FROM notifications x
LEFT JOIN notes n ON n.id = x.note_id AND n.deleted_at IS NULL
JOIN boards b ON b.id = COALESCE(n.board_id, x.board_id) AND b.deleted_at IS NULL
JOIN access m ON m.board_id = b.id AND m.account_id = x.account_id
LEFT JOIN comments c ON c.id = x.comment_id
WHERE (x.comment_id IS NULL OR c.deleted_at IS NULL)
  AND (x.kind = 'entry' OR n.id IS NOT NULL)
  AND (x.kind <> 'assigned' OR n.assignee_id = x.account_id)
  AND (x.kind <> 'helper' OR EXISTS (SELECT 1 FROM json_each(n.helpers) WHERE value = x.account_id))
  AND (x.kind <> 'due' OR (NOT n.done AND x.occasion = 'due ' || n.id || ' ' || n.due || ' ' || x.account_id))
  AND (x.kind <> 'remind' OR (NOT n.done AND x.occasion = 'remind ' || n.id || ' ' || n.due || ' ' || n.due_time || ' ' || n.remind || ' ' || x.account_id));
UPDATE notify_settings SET kinds = kinds || ' remind' WHERE ' ' || kinds || ' ' LIKE '% due %';
UPDATE notify_settings SET kinds = kinds || ' entry' WHERE ' ' || kinds || ' ' LIKE '% comment %';
