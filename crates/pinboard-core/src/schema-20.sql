-- The language a person uses in the browser, for mails and for the names the
-- server makes up.
ALTER TABLE accounts ADD COLUMN lang TEXT NOT NULL DEFAULT 'de';
