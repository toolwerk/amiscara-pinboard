-- Rules of a board: when something happens to a note, something follows.
-- event: created, column, done or tag. actions: JSON, see ops/rules.rs.
CREATE TABLE rules (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
  event TEXT NOT NULL,
  column_id TEXT,
  tag TEXT,
  actions TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  created_by TEXT NOT NULL REFERENCES accounts(id),
  created_at TEXT NOT NULL,
  deleted_at TEXT
) STRICT;
CREATE INDEX rules_board ON rules(board_id) WHERE deleted_at IS NULL;
