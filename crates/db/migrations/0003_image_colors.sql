-- Dominant colour of the avatar and of a custom playlist cover, as `#RRGGBB`, saved at upload
-- like `tracks.cover_color`. Headers are tinted with it; NULL falls back to the default tint.
ALTER TABLE users ADD COLUMN avatar_color text;
ALTER TABLE playlists ADD COLUMN cover_color text;
