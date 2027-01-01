-- Arrows belong to their notes: they show where both lie on one board.
CREATE TABLE arrows (
  id TEXT PRIMARY KEY,
  from_note INTEGER NOT NULL REFERENCES notes(id),
  to_note INTEGER NOT NULL REFERENCES notes(id),
  label TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX arrows_from ON arrows(from_note);
CREATE INDEX arrows_to ON arrows(to_note);

-- Named parts of the surface. What lies inside follows from the places.
CREATE TABLE areas (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id),
  title TEXT NOT NULL,
  color TEXT NOT NULL DEFAULT 'white',
  x REAL NOT NULL,
  y REAL NOT NULL,
  w REAL NOT NULL,
  h REAL NOT NULL,
  created_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX areas_board ON areas(board_id);

-- The content lies apart under its checksum: copies of a note share it.
CREATE TABLE files (
  id TEXT PRIMARY KEY,
  note_id INTEGER NOT NULL REFERENCES notes(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  name TEXT NOT NULL,
  size INTEGER NOT NULL,
  sha256 TEXT NOT NULL,
  created_at TEXT NOT NULL,
  deleted_at TEXT
);
CREATE INDEX files_note ON files(note_id);
CREATE TABLE file_data (
  sha256 TEXT PRIMARY KEY,
  bytes BLOB NOT NULL
);
