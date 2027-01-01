-- A look back at the week by mail: '' never, 'mine' or 'all'. weekly_sent:
-- the Monday it last went out for.
ALTER TABLE notify_settings ADD COLUMN weekly TEXT NOT NULL DEFAULT '';
ALTER TABLE notify_settings ADD COLUMN weekly_sent TEXT NOT NULL DEFAULT '';
CREATE INDEX notes_due ON notes(due) WHERE due IS NOT NULL;
