-- "Pilihan artis": the album an artist page shows first. NULL means the newest release.
ALTER TABLE artists ADD COLUMN featured_album_id uuid REFERENCES albums(id) ON DELETE SET NULL;
