-- Who looks after a note.
ALTER TABLE notes ADD COLUMN assignee_id TEXT REFERENCES accounts(id);
CREATE INDEX notes_assignee ON notes(assignee_id);

-- remote_author: written over there, by somebody without an account here.
-- sent: the text as the other service has it; state 'sending' while the
-- answer is still open.
CREATE TABLE comments (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  note_id INTEGER NOT NULL REFERENCES notes(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  body TEXT NOT NULL,
  created_at TEXT NOT NULL,
  edited_at TEXT,
  deleted_at TEXT,
  remote_id TEXT,
  remote_author TEXT,
  sent TEXT,
  state TEXT NOT NULL DEFAULT ''
);
CREATE INDEX comments_note ON comments(note_id);
CREATE INDEX comments_remote ON comments(remote_id);

-- Whether comments go along with an issue, since when, and whether those
-- that were there before have been read.
ALTER TABLE links ADD COLUMN comments INTEGER NOT NULL DEFAULT 0;
ALTER TABLE links ADD COLUMN comments_since TEXT NOT NULL DEFAULT '';
ALTER TABLE links ADD COLUMN comments_seen INTEGER NOT NULL DEFAULT 0;
ALTER TABLE board_repos ADD COLUMN comments INTEGER NOT NULL DEFAULT 0;
ALTER TABLE repo_cursors ADD COLUMN comments_since TEXT;

-- occasion: makes sure that the same thing is told only once.
CREATE TABLE notifications (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  kind TEXT NOT NULL CHECK (kind IN ('assigned','mention','comment','due')),
  note_id INTEGER NOT NULL REFERENCES notes(id),
  comment_id INTEGER REFERENCES comments(id),
  actor TEXT NOT NULL,
  occasion TEXT UNIQUE,
  created_at TEXT NOT NULL,
  read_at TEXT,
  mailed INTEGER NOT NULL DEFAULT 0,
  pushed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX notifications_account ON notifications(account_id, read_at);

-- Only what still holds: access, the note, the comment and the reason.
CREATE VIEW inbox AS
SELECT x.id, x.account_id, x.kind, x.note_id, x.actor, x.created_at, x.read_at, x.mailed, x.pushed,
  n.title, n.due, b.id AS board_id, b.title AS board, c.body AS text
FROM notifications x
JOIN notes n ON n.id = x.note_id AND n.deleted_at IS NULL
JOIN boards b ON b.id = n.board_id AND b.deleted_at IS NULL
JOIN access m ON m.board_id = b.id AND m.account_id = x.account_id
LEFT JOIN comments c ON c.id = x.comment_id
WHERE (x.comment_id IS NULL OR c.deleted_at IS NULL)
  AND (x.kind <> 'assigned' OR n.assignee_id = x.account_id)
  AND (x.kind <> 'due' OR (NOT n.done AND x.occasion = 'due ' || n.id || ' ' || n.due || ' ' || x.account_id));

-- mail: wanted; since: nothing older is sent when somebody switches it on.
CREATE TABLE notify_settings (
  account_id TEXT PRIMARY KEY REFERENCES accounts(id),
  mail INTEGER NOT NULL DEFAULT 0,
  ntfy_url TEXT NOT NULL DEFAULT '',
  ntfy_token TEXT NOT NULL DEFAULT '',
  kinds TEXT NOT NULL DEFAULT 'assigned mention comment due',
  since TEXT NOT NULL DEFAULT '',
  test INTEGER NOT NULL DEFAULT 0,
  result TEXT
);

-- What the server knows about itself, such as the last backup.
CREATE TABLE house (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
