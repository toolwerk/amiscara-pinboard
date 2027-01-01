-- Addresses under which people without an account leave something for a
-- board. It waits until somebody with an account takes it.
CREATE TABLE entry_links (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  title TEXT NOT NULL,
  intro TEXT NOT NULL DEFAULT '',
  token_hash TEXT NOT NULL UNIQUE,
  sealed TEXT NOT NULL,
  ask_name INTEGER NOT NULL DEFAULT 1,
  show_board INTEGER NOT NULL DEFAULT 0,
  column_id TEXT REFERENCES columns(id),
  area_id TEXT REFERENCES areas(id),
  color TEXT NOT NULL DEFAULT 'yellow',
  created_at TEXT NOT NULL,
  expires_at INTEGER,
  last_entry_at TEXT
) STRICT;
CREATE INDEX entry_links_board ON entry_links(board_id);

-- status: new, taken or refused. The place is written down here, so that a
-- contribution outlives its link.
CREATE TABLE entries (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  board_id TEXT NOT NULL REFERENCES boards(id),
  link_id TEXT NOT NULL,
  link TEXT NOT NULL,
  text TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  column_id TEXT REFERENCES columns(id),
  area_id TEXT REFERENCES areas(id),
  color TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'new',
  note_id INTEGER REFERENCES notes(id),
  created_at TEXT NOT NULL,
  decided_at TEXT,
  deleted_at TEXT
) STRICT;
CREATE INDEX entries_waiting ON entries(board_id, status);

-- Drawn by hand. The points count from the upper left corner (x, y) of the
-- stroke, so that moving it changes one place only.
CREATE TABLE strokes (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id),
  color TEXT NOT NULL,
  width REAL NOT NULL,
  marker INTEGER NOT NULL DEFAULT 0,
  x REAL NOT NULL,
  y REAL NOT NULL,
  w REAL NOT NULL,
  h REAL NOT NULL,
  points TEXT NOT NULL,
  created_at TEXT NOT NULL,
  deleted_at TEXT
) STRICT;
CREATE INDEX strokes_board ON strokes(board_id);
