-- Groups, made here or taken over from the sign-in service at every sign-in.
CREATE TABLE groups (
  id TEXT PRIMARY KEY,
  source TEXT NOT NULL CHECK (source IN ('local','oidc')),
  name TEXT NOT NULL COLLATE NOCASE,
  created_at TEXT NOT NULL,
  UNIQUE (source, name)
);
-- The source says who may end the membership: somebody here or the service.
CREATE TABLE group_members (
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  source TEXT NOT NULL CHECK (source IN ('local','oidc')),
  PRIMARY KEY (group_id, account_id, source)
);
CREATE INDEX group_members_account ON group_members(account_id);
CREATE TABLE board_groups (
  board_id TEXT NOT NULL REFERENCES boards(id),
  group_id TEXT NOT NULL REFERENCES groups(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('read','edit','manage')),
  PRIMARY KEY (board_id, group_id)
);
-- What counts for an account: the highest right, own or by a group.
CREATE VIEW access AS
SELECT board_id, account_id, CASE MAX(rank) WHEN 3 THEN 'manage' WHEN 2 THEN 'edit' ELSE 'read' END AS role
FROM (
  SELECT board_id, account_id, CASE role WHEN 'manage' THEN 3 WHEN 'edit' THEN 2 ELSE 1 END AS rank FROM members
  UNION ALL
  SELECT b.board_id, m.account_id, CASE b.role WHEN 'manage' THEN 3 WHEN 'edit' THEN 2 ELSE 1 END
  FROM board_groups b JOIN group_members m ON m.group_id = b.group_id
)
GROUP BY board_id, account_id;
