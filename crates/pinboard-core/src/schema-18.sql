-- Whether an AI may see this board at all. Off until somebody says so.
ALTER TABLE boards ADD COLUMN ai INTEGER NOT NULL DEFAULT 0;

-- What was asked of an AI. The answer is only a proposal and goes after a
-- day; nothing of it hangs on a board before somebody has said so.
CREATE TABLE ai_jobs (
  id TEXT PRIMARY KEY,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  board_id TEXT REFERENCES boards(id),
  note_id INTEGER REFERENCES notes(id),
  kind TEXT NOT NULL,
  input TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'new',
  result TEXT,
  created_at TEXT NOT NULL
) STRICT;
CREATE INDEX ai_jobs_status ON ai_jobs(status, created_at);

-- The secret part of the mail address of a board. account_id stands behind
-- it for senders without an account.
CREATE TABLE mail_addresses (
  board_id TEXT PRIMARY KEY REFERENCES boards(id),
  account_id TEXT NOT NULL REFERENCES accounts(id),
  token_hash TEXT NOT NULL UNIQUE,
  sealed TEXT NOT NULL,
  open INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  last_mail_at TEXT
) STRICT;

-- Which mail has become which note: each only once, and an answer finds it.
CREATE TABLE mails (
  board_id TEXT NOT NULL REFERENCES boards(id),
  message_hash TEXT NOT NULL,
  note_id INTEGER NOT NULL REFERENCES notes(id),
  created_at TEXT NOT NULL,
  PRIMARY KEY (board_id, message_hash)
) STRICT;

CREATE TABLE mail_refused (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  sender TEXT NOT NULL,
  subject TEXT NOT NULL,
  reason TEXT NOT NULL,
  created_at TEXT NOT NULL
) STRICT;
