-- The same note on several boards: each place is a row of its own, and
-- `twin` is the id of the first one. What belongs to the content is kept
-- equal (see ops/twins.rs); comments, files and pictures hang on the first.
ALTER TABLE notes ADD COLUMN twin INTEGER REFERENCES notes(id);
CREATE INDEX notes_twin ON notes(twin) WHERE twin IS NOT NULL;

-- Fields a board has made up, and what its notes say there, by the id of
-- the field.
CREATE TABLE fields (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id),
  name TEXT NOT NULL,
  kind TEXT NOT NULL,
  unit TEXT NOT NULL DEFAULT '',
  options TEXT NOT NULL DEFAULT '[]',
  pos REAL NOT NULL,
  created_at TEXT NOT NULL,
  deleted_at TEXT
) STRICT;
CREATE INDEX fields_board ON fields(board_id);
ALTER TABLE notes ADD COLUMN fields TEXT NOT NULL DEFAULT '{}';

-- A clock for everybody on the board, and whether notes are written face
-- down meanwhile.
CREATE TABLE workshops (
  board_id TEXT PRIMARY KEY REFERENCES boards(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  title TEXT NOT NULL,
  ends_at INTEGER,
  covert INTEGER NOT NULL DEFAULT 0,
  reveal INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
) STRICT;

-- What stands on a note that lies face down. The row in `notes` holds only
-- a stand-in, so nothing that reads notes can give it away.
CREATE TABLE veiled (
  note_id INTEGER PRIMARY KEY REFERENCES notes(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  title TEXT NOT NULL,
  body TEXT NOT NULL
) STRICT;
