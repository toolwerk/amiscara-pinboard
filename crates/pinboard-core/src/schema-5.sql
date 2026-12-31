-- Accounts at Nextcloud and GitHub. The password is encrypted with the key
-- of this installation, which is not in the database.
CREATE TABLE connections (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  kind TEXT NOT NULL CHECK (kind IN ('nextcloud','github')),
  name TEXT NOT NULL,
  url TEXT NOT NULL,
  username TEXT NOT NULL,
  secret TEXT NOT NULL,
  targets TEXT NOT NULL DEFAULT '[]',
  state TEXT NOT NULL DEFAULT 'new' CHECK (state IN ('new','ok','error')),
  error TEXT,
  created_at TEXT NOT NULL,
  deleted_at TEXT
);
-- A note and its other half. local and remote: both sides as they were
-- after the last comparison; remote NULL: there is nothing over there yet.
CREATE TABLE links (
  id TEXT PRIMARY KEY,
  note_id INTEGER NOT NULL REFERENCES notes(id),
  kind TEXT NOT NULL CHECK (kind IN ('task','event','issue')),
  connection_id TEXT NOT NULL REFERENCES connections(id),
  target TEXT NOT NULL,
  remote_id TEXT,
  url TEXT,
  etag TEXT,
  local TEXT,
  remote TEXT,
  state TEXT NOT NULL DEFAULT 'new',
  error TEXT,
  created_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX links_note ON links(note_id);
CREATE INDEX links_remote ON links(connection_id, target, remote_id);
CREATE TABLE board_repos (
  board_id TEXT PRIMARY KEY REFERENCES boards(id),
  connection_id TEXT NOT NULL REFERENCES connections(id),
  repo TEXT NOT NULL,
  create_issues INTEGER NOT NULL DEFAULT 0,
  imported INTEGER NOT NULL DEFAULT 0,
  error TEXT,
  created_at TEXT NOT NULL
);
-- How far the changes of a repository have been read.
CREATE TABLE repo_cursors (
  connection_id TEXT NOT NULL,
  repo TEXT NOT NULL,
  since TEXT NOT NULL,
  PRIMARY KEY (connection_id, repo)
);
