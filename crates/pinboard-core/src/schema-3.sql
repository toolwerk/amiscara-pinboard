-- Accounts at an outside sign-in service (OpenID Connect, such as Keycloak).
CREATE TABLE identities (
  issuer TEXT NOT NULL,
  subject TEXT NOT NULL,
  account_id TEXT NOT NULL REFERENCES accounts(id),
  created_at TEXT NOT NULL,
  PRIMARY KEY (issuer, subject)
);
