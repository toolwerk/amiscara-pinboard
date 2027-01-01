-- Webhooks: what happens on a board is told to another service. url and
-- secret are sealed with the key file, the address is often a key itself.
-- events: names apart by a space, empty for all. result: NULL if all is well.
CREATE TABLE hooks (
  id TEXT PRIMARY KEY,
  board_id TEXT NOT NULL REFERENCES boards(id) ON DELETE CASCADE,
  name TEXT NOT NULL,
  url TEXT NOT NULL,
  secret TEXT NOT NULL,
  events TEXT NOT NULL DEFAULT '',
  enabled INTEGER NOT NULL DEFAULT 1,
  failures INTEGER NOT NULL DEFAULT 0,
  created_by TEXT NOT NULL REFERENCES accounts(id),
  created_at TEXT NOT NULL
) STRICT;
CREATE INDEX hooks_board ON hooks(board_id);
-- next_at: seconds, NULL when it is over. status: what the other side said.
CREATE TABLE hook_jobs (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  message TEXT NOT NULL,
  hook_id TEXT NOT NULL REFERENCES hooks(id) ON DELETE CASCADE,
  event TEXT NOT NULL,
  payload TEXT NOT NULL,
  created_at TEXT NOT NULL,
  tries INTEGER NOT NULL DEFAULT 0,
  next_at INTEGER,
  done_at TEXT,
  error TEXT
) STRICT;
CREATE INDEX hook_jobs_next ON hook_jobs(next_at) WHERE next_at IS NOT NULL;
CREATE INDEX hook_jobs_hook ON hook_jobs(hook_id);

-- Second factor for the sign-in with a password. second_new waits until the
-- first code has worked. second_step: the last one used, so that a code
-- works only once.
ALTER TABLE accounts ADD COLUMN second TEXT;
ALTER TABLE accounts ADD COLUMN second_new TEXT;
ALTER TABLE accounts ADD COLUMN second_step INTEGER NOT NULL DEFAULT 0;
CREATE TABLE second_codes (
  account_id TEXT NOT NULL REFERENCES accounts(id),
  code_hash TEXT NOT NULL,
  PRIMARY KEY (account_id, code_hash)
) STRICT, WITHOUT ROWID;
