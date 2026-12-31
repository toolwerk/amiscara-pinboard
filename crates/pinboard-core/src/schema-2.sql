-- Icon and picture on the front of a note.
ALTER TABLE notes ADD COLUMN icon TEXT;
ALTER TABLE notes ADD COLUMN cover_image_id TEXT REFERENCES images(id);
