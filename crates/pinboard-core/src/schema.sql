CREATE TABLE accounts (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('person','service')),
  name TEXT NOT NULL,
  email TEXT UNIQUE COLLATE NOCASE,
  password_hash TEXT,
  is_admin INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  disabled_at TEXT
);
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  created_at TEXT NOT NULL,
  expires_at INTEGER NOT NULL
);
CREATE TABLE tokens (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  name TEXT NOT NULL,
  prefix TEXT NOT NULL,
  token_hash TEXT NOT NULL UNIQUE,
  created_at TEXT NOT NULL,
  last_used_at TEXT,
  revoked_at TEXT
);
CREATE TABLE boards (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  arrangement TEXT NOT NULL CHECK (arrangement IN ('mixed','columns','free')),
  created_by TEXT NOT NULL REFERENCES accounts(id),
  created_at TEXT NOT NULL,
  deleted_at TEXT,
  version INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE members (
  board_id TEXT NOT NULL REFERENCES boards(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  role TEXT NOT NULL CHECK (role IN ('read','edit','manage')),
  PRIMARY KEY (board_id, account_id)
);
CREATE TABLE columns (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id),
  title TEXT NOT NULL,
  x REAL NOT NULL,
  y REAL NOT NULL,
  marks_done INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX columns_board ON columns(board_id);
-- prev_column: where a done note goes back to. NULL unknown, '' free surface.
CREATE TABLE notes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  board_id TEXT NOT NULL REFERENCES boards(id),
  title TEXT NOT NULL,
  body TEXT NOT NULL DEFAULT '',
  color TEXT NOT NULL DEFAULT 'yellow',
  x REAL NOT NULL DEFAULT 24,
  y REAL NOT NULL DEFAULT 24,
  column_id TEXT REFERENCES columns(id),
  prev_column TEXT,
  pos REAL NOT NULL DEFAULT 0,
  done INTEGER NOT NULL DEFAULT 0,
  due TEXT,
  child_board_id TEXT REFERENCES boards(id),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX notes_board ON notes(board_id);
CREATE INDEX notes_child ON notes(child_board_id);
CREATE TABLE images (
  id TEXT PRIMARY KEY,
  note_id INTEGER NOT NULL REFERENCES notes(id),
  name TEXT NOT NULL,
  mime TEXT NOT NULL,
  bytes BLOB NOT NULL,
  created_at TEXT NOT NULL
);
-- Every change with the rows before and after: history and undo.
CREATE TABLE changes (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  board_id TEXT NOT NULL REFERENCES boards(id),
  note_id INTEGER,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  channel TEXT NOT NULL,
  op TEXT NOT NULL,
  summary TEXT NOT NULL,
  rows TEXT NOT NULL,
  undoable INTEGER NOT NULL,
  undone_at TEXT,
  created_at TEXT NOT NULL
);
CREATE INDEX changes_board ON changes(board_id, id);
