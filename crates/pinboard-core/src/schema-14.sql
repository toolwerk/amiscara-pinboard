-- A column may say how many notes it should hold.
ALTER TABLE columns ADD COLUMN max_notes INTEGER;

-- Who helps with a note, besides the one who looks after it: ids as JSON.
ALTER TABLE notes ADD COLUMN helpers TEXT NOT NULL DEFAULT '[]';

-- Since when a note lies in its column, for rules that wait. Written by the
-- triggers, whoever moves it.
ALTER TABLE notes ADD COLUMN column_since TEXT;
UPDATE notes SET column_since = updated_at WHERE column_id IS NOT NULL;
CREATE TRIGGER notes_column AFTER UPDATE OF column_id ON notes WHEN NEW.column_id IS NOT OLD.column_id
BEGIN
  UPDATE notes SET column_since = CASE WHEN NEW.column_id IS NOT NULL THEN strftime('%Y-%m-%dT%H:%M:%SZ', 'now') END WHERE id = NEW.id;
END;

-- Rules that look at the time, and for what they have already run.
ALTER TABLE rules ADD COLUMN days INTEGER;
CREATE TABLE rule_runs (
  rule_id TEXT NOT NULL REFERENCES rules(id) ON DELETE CASCADE,
  note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  occasion TEXT NOT NULL,
  PRIMARY KEY (rule_id, note_id, occasion)
) STRICT, WITHOUT ROWID;

-- Another kind of notification, and a right between reading and editing.
-- The checks stand in the tables, so
-- these are written anew, and with them the views that read them.
DROP VIEW inbox;
DROP VIEW access;
CREATE TABLE members_new (
  board_id TEXT NOT NULL REFERENCES boards(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  role TEXT NOT NULL CHECK (role IN ('read','comment','edit','manage')),
  PRIMARY KEY (board_id, account_id)
);
INSERT INTO members_new SELECT board_id, account_id, role FROM members;
DROP TABLE members;
ALTER TABLE members_new RENAME TO members;
CREATE TABLE board_groups_new (
  board_id TEXT NOT NULL REFERENCES boards(id),
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('read','comment','edit','manage')),
  PRIMARY KEY (board_id, group_id)
);
INSERT INTO board_groups_new SELECT board_id, group_id, role FROM board_groups;
DROP TABLE board_groups;
ALTER TABLE board_groups_new RENAME TO board_groups;
CREATE TABLE notifications_new (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  kind TEXT NOT NULL CHECK (kind IN ('assigned','helper','mention','comment','due')),
  note_id INTEGER NOT NULL REFERENCES notes(id),
  comment_id INTEGER REFERENCES comments(id),
  actor TEXT NOT NULL,
  occasion TEXT UNIQUE,
  created_at TEXT NOT NULL,
  read_at TEXT,
  mailed INTEGER NOT NULL DEFAULT 0,
  pushed INTEGER NOT NULL DEFAULT 0
);
INSERT INTO notifications_new SELECT id, account_id, kind, note_id, comment_id, actor, occasion, created_at, read_at, mailed, pushed FROM notifications;
DROP TABLE notifications;
ALTER TABLE notifications_new RENAME TO notifications;
CREATE INDEX notifications_account ON notifications(account_id, read_at);
CREATE VIEW access AS
SELECT board_id, account_id, CASE MAX(rank) WHEN 4 THEN 'manage' WHEN 3 THEN 'edit' WHEN 2 THEN 'comment' ELSE 'read' END AS role
FROM (
  SELECT board_id, account_id, CASE role WHEN 'manage' THEN 4 WHEN 'edit' THEN 3 WHEN 'comment' THEN 2 ELSE 1 END AS rank FROM members
  UNION ALL
  SELECT b.board_id, m.account_id, CASE b.role WHEN 'manage' THEN 4 WHEN 'edit' THEN 3 WHEN 'comment' THEN 2 ELSE 1 END
  FROM board_groups b JOIN group_members m ON m.group_id = b.group_id
)
GROUP BY board_id, account_id;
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
  AND (x.kind <> 'helper' OR EXISTS (SELECT 1 FROM json_each(n.helpers) WHERE value = x.account_id))
  AND (x.kind <> 'due' OR (NOT n.done AND x.occasion = 'due ' || n.id || ' ' || n.due || ' ' || x.account_id));
-- Helping is new, and everybody who hears of „assigned“ hears of it too.
UPDATE notify_settings SET kinds = kinds || ' helper' WHERE ' ' || kinds || ' ' LIKE '% assigned %';
