-- The dominant colour is now the most vivid hue at a fixed luminance instead of a darkened
-- average. Clearing the stored colours lets the startup backfill recompute every one of them.
UPDATE tracks SET cover_color = NULL WHERE cover_key IS NOT NULL;
UPDATE albums SET cover_color = NULL WHERE cover_key IS NOT NULL;
UPDATE artists SET cover_color = NULL WHERE image_key IS NOT NULL;
UPDATE users SET avatar_color = NULL WHERE avatar_key IS NOT NULL;
UPDATE playlists SET cover_color = NULL WHERE cover_key IS NOT NULL;
