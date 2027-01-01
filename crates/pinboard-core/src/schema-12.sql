-- Voting with dots. A board has at most one poll that is shown.
CREATE TABLE polls (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  dots INTEGER NOT NULL,
  hidden INTEGER NOT NULL DEFAULT 0,
  created_by TEXT NOT NULL REFERENCES accounts(id),
  created_at TEXT NOT NULL,
  ended_at TEXT,
  deleted_at TEXT
) STRICT;
CREATE INDEX polls_board ON polls(board_id) WHERE deleted_at IS NULL;
CREATE TABLE poll_votes (
  poll_id TEXT NOT NULL REFERENCES polls(id) ON DELETE CASCADE,
  note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
  count INTEGER NOT NULL CHECK (count > 0),
  PRIMARY KEY (poll_id, note_id, account_id)
) STRICT, WITHOUT ROWID;
