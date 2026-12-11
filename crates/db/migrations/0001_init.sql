CREATE EXTENSION IF NOT EXISTS citext;
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE EXTENSION IF NOT EXISTS unaccent;

-- unaccent() is STABLE; indexes and generated values need an IMMUTABLE wrapper.
CREATE OR REPLACE FUNCTION nada_unaccent(text) RETURNS text
    LANGUAGE sql IMMUTABLE PARALLEL SAFE STRICT
    AS $$ SELECT public.unaccent('public.unaccent'::regdictionary, $1) $$;

CREATE OR REPLACE FUNCTION nada_norm(text) RETURNS text
    LANGUAGE sql IMMUTABLE PARALLEL SAFE STRICT
    AS $$ SELECT lower(public.nada_unaccent($1)) $$;

CREATE OR REPLACE FUNCTION touch_updated_at() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    NEW.updated_at = now();
    RETURN NEW;
END $$;

CREATE TABLE users (
    id            uuid PRIMARY KEY,
    email         citext NOT NULL UNIQUE,
    username      text NOT NULL UNIQUE,
    display_name  text NOT NULL,
    password_hash text NOT NULL,
    role          text NOT NULL DEFAULT 'user' CHECK (role IN ('user', 'admin')),
    avatar_key    text,
    bio           text,
    onboarded     boolean NOT NULL DEFAULT false,
    is_active     boolean NOT NULL DEFAULT true,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX users_username_trgm ON users USING gin (public.nada_norm(username) gin_trgm_ops);
CREATE INDEX users_display_trgm ON users USING gin (public.nada_norm(display_name) gin_trgm_ops);

CREATE TABLE refresh_tokens (
    id          uuid PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash  text NOT NULL UNIQUE,
    family_id   uuid NOT NULL,
    expires_at  timestamptz NOT NULL,
    revoked_at  timestamptz,
    user_agent  text,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX refresh_tokens_family ON refresh_tokens (family_id);
CREATE INDEX refresh_tokens_user ON refresh_tokens (user_id);

CREATE TABLE password_resets (
    id          uuid PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash  text NOT NULL UNIQUE,
    expires_at  timestamptz NOT NULL,
    used_at     timestamptz,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE invites (
    id          uuid PRIMARY KEY,
    code_hash   text NOT NULL UNIQUE,
    created_by  uuid REFERENCES users(id) ON DELETE SET NULL,
    used_by     uuid REFERENCES users(id) ON DELETE SET NULL,
    used_at     timestamptz,
    expires_at  timestamptz NOT NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE categories (
    id          uuid PRIMARY KEY,
    slug        text NOT NULL UNIQUE,
    name        text NOT NULL,
    description text,
    color       text NOT NULL,
    image_key   text,
    is_mood     boolean NOT NULL DEFAULT false,
    sort_order  int NOT NULL DEFAULT 0,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE artists (
    id              uuid PRIMARY KEY,
    name            text NOT NULL,
    name_normalized text NOT NULL UNIQUE,
    slug            text NOT NULL,
    bio             text,
    image_key       text,
    cover_color     text,
    owner_user_id   uuid REFERENCES users(id) ON DELETE SET NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    updated_at      timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX artists_name_trgm ON artists USING gin (public.nada_norm(name) gin_trgm_ops);

CREATE TABLE albums (
    id               uuid PRIMARY KEY,
    title            text NOT NULL,
    title_normalized text NOT NULL,
    artist_id        uuid NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
    release_date     date,
    cover_key        text,
    cover_color      text,
    kind             text NOT NULL DEFAULT 'album' CHECK (kind IN ('album', 'single', 'ep')),
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    UNIQUE (artist_id, title_normalized)
);
CREATE INDEX albums_title_trgm ON albums USING gin (public.nada_norm(title) gin_trgm_ops);

CREATE TABLE tracks (
    id               uuid PRIMARY KEY,
    title            text NOT NULL,
    artist_id        uuid REFERENCES artists(id) ON DELETE SET NULL,
    album_id         uuid REFERENCES albums(id) ON DELETE SET NULL,
    uploader_id      uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    category_id      uuid REFERENCES categories(id) ON DELETE SET NULL,
    duration_ms      int NOT NULL DEFAULT 0,
    track_no         int,
    status           text NOT NULL DEFAULT 'uploading' CHECK (status IN ('uploading', 'processing', 'ready', 'failed')),
    visibility       text NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'unlisted', 'public')),
    rights_confirmed boolean NOT NULL DEFAULT false,
    hidden           boolean NOT NULL DEFAULT false,
    original_key     text,
    original_mime    text,
    size_bytes       bigint,
    audio_128_key    text,
    audio_256_key    text,
    cover_key        text,
    cover_color      text,
    waveform         jsonb,
    lyrics_lrc       text,
    play_count       bigint NOT NULL DEFAULT 0,
    search_vector    tsvector,
    fail_reason      text,
    -- Metadata the user typed before processing; the worker fills gaps from tags.
    pending_meta     jsonb,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX tracks_search ON tracks USING gin (search_vector);
CREATE INDEX tracks_title_trgm ON tracks USING gin (public.nada_norm(title) gin_trgm_ops);
CREATE INDEX tracks_public_recent ON tracks (visibility, status, created_at DESC);
CREATE INDEX tracks_uploader ON tracks (uploader_id, created_at DESC);
CREATE INDEX tracks_artist ON tracks (artist_id);
CREATE INDEX tracks_album ON tracks (album_id, track_no);
CREATE INDEX tracks_category ON tracks (category_id);

CREATE TABLE playlists (
    id          uuid PRIMARY KEY,
    owner_id    uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    title       text NOT NULL,
    description text,
    cover_key   text,
    visibility  text NOT NULL DEFAULT 'private' CHECK (visibility IN ('private', 'unlisted', 'public')),
    category_id uuid REFERENCES categories(id) ON DELETE SET NULL,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX playlists_owner ON playlists (owner_id, updated_at DESC);
CREATE INDEX playlists_title_trgm ON playlists USING gin (public.nada_norm(title) gin_trgm_ops);

CREATE TABLE playlist_tracks (
    playlist_id uuid NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
    track_id    uuid NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    position    numeric NOT NULL,
    added_by    uuid REFERENCES users(id) ON DELETE SET NULL,
    added_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (playlist_id, track_id)
);
CREATE INDEX playlist_tracks_order ON playlist_tracks (playlist_id, position);

CREATE TABLE liked_tracks (
    user_id  uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    track_id uuid NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    liked_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, track_id)
);
CREATE INDEX liked_tracks_recent ON liked_tracks (user_id, liked_at DESC);

CREATE TABLE saved_items (
    user_id   uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    item_type text NOT NULL CHECK (item_type IN ('album', 'playlist')),
    item_id   uuid NOT NULL,
    pinned    boolean NOT NULL DEFAULT false,
    saved_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, item_type, item_id)
);

CREATE TABLE follows (
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    artist_id   uuid NOT NULL REFERENCES artists(id) ON DELETE CASCADE,
    followed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, artist_id)
);

CREATE TABLE user_follows (
    follower_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    followee_id uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    followed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (follower_id, followee_id),
    CHECK (follower_id <> followee_id)
);

CREATE TABLE play_events (
    id          uuid PRIMARY KEY,
    user_id     uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    track_id    uuid NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    event       text NOT NULL CHECK (event IN ('start', 'skip', 'complete', 'error')),
    position_ms int NOT NULL DEFAULT 0,
    source      text NOT NULL DEFAULT 'other',
    created_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX play_events_user ON play_events (user_id, created_at DESC);
CREATE INDEX play_events_track ON play_events (track_id, created_at);

CREATE TABLE player_states (
    user_id     uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    queue       jsonb NOT NULL DEFAULT '[]',
    idx         int NOT NULL DEFAULT 0,
    position_ms int NOT NULL DEFAULT 0,
    shuffle     boolean NOT NULL DEFAULT false,
    repeat      text NOT NULL DEFAULT 'off',
    context     jsonb,
    device_id   text NOT NULL DEFAULT '',
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE recent_searches (
    id         uuid PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    query      text,
    item_type  text CHECK (item_type IN ('track', 'artist', 'album', 'playlist', 'user')),
    item_id    uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK ((query IS NOT NULL) <> (item_id IS NOT NULL))
);
CREATE INDEX recent_searches_user ON recent_searches (user_id, created_at DESC);

CREATE TABLE user_settings (
    user_id          uuid PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    theme            text NOT NULL DEFAULT 'dark',
    audio_quality    text NOT NULL DEFAULT 'normal',
    crossfade_sec    int NOT NULL DEFAULT 0 CHECK (crossfade_sec BETWEEN 0 AND 12),
    normalize_volume boolean NOT NULL DEFAULT true,
    autoplay_similar boolean NOT NULL DEFAULT true,
    text_size        text NOT NULL DEFAULT 'default',
    reduce_motion    boolean NOT NULL DEFAULT false,
    private_session  boolean NOT NULL DEFAULT false,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE upload_sessions (
    id             uuid PRIMARY KEY,
    user_id        uuid NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    track_id       uuid NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
    filename       text NOT NULL,
    size_bytes     bigint NOT NULL,
    mime           text NOT NULL,
    bytes_received bigint NOT NULL DEFAULT 0,
    completed_at   timestamptz,
    expires_at     timestamptz NOT NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX upload_sessions_user ON upload_sessions (user_id, created_at DESC);

CREATE TABLE jobs (
    id         uuid PRIMARY KEY,
    kind       text NOT NULL,
    payload    jsonb NOT NULL DEFAULT '{}',
    status     text NOT NULL DEFAULT 'queued' CHECK (status IN ('queued', 'running', 'done', 'failed')),
    attempts   int NOT NULL DEFAULT 0,
    run_after  timestamptz NOT NULL DEFAULT now(),
    locked_at  timestamptz,
    last_error text,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX jobs_pick ON jobs (status, run_after);

DO $$
DECLARE t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['users','refresh_tokens','password_resets','invites','categories','artists','albums',
                             'tracks','playlists','player_states','user_settings','upload_sessions','jobs']
    LOOP
        EXECUTE format('CREATE TRIGGER %I_touch BEFORE UPDATE ON %I FOR EACH ROW EXECUTE FUNCTION touch_updated_at()', t, t);
    END LOOP;
END $$;

-- Rebuilds one track's search vector: title (A), artist (B), album (C), lyrics (D).
CREATE OR REPLACE FUNCTION refresh_track_search(tid uuid) RETURNS void LANGUAGE sql AS $$
    UPDATE tracks t SET search_vector =
          setweight(to_tsvector('simple', nada_norm(coalesce(t.title, ''))), 'A')
       || setweight(to_tsvector('simple', nada_norm(coalesce(ar.name, ''))), 'B')
       || setweight(to_tsvector('simple', nada_norm(coalesce(al.title, ''))), 'C')
       || setweight(to_tsvector('simple', nada_norm(coalesce(regexp_replace(t.lyrics_lrc, '\[[^]]*\]', '', 'g'), ''))), 'D')
    FROM tracks t2
    LEFT JOIN artists ar ON ar.id = t2.artist_id
    LEFT JOIN albums al ON al.id = t2.album_id
    WHERE t.id = tid AND t2.id = tid;
$$;

-- Plays per track in the last 7 days. Refreshed hourly by the worker.
CREATE MATERIALIZED VIEW track_stats_7d AS
    SELECT track_id, count(*)::bigint AS plays_7d
    FROM play_events
    WHERE event = 'start' AND created_at > now() - interval '7 days'
    GROUP BY track_id;
CREATE UNIQUE INDEX track_stats_7d_pk ON track_stats_7d (track_id);

INSERT INTO categories (id, slug, name, description, color, is_mood, sort_order) VALUES
    ('01937000-0000-7000-8000-000000000001', 'galau',       'Galau',       'Buat yang lagi kangen, patah hati, atau cuma pengen hujan-hujanan.', '#5B3FD0', true, 1),
    ('01937000-0000-7000-8000-000000000002', 'senang',      'Senang',      'Lagu yang bikin senyum sendiri di jalan.', '#E0861A', true, 2),
    ('01937000-0000-7000-8000-000000000003', '70-an',       'Lagu 70-an',  'Piringan hitam rumah nenek.', '#B24A2E', false, 3),
    ('01937000-0000-7000-8000-000000000004', '80-an',       'Lagu 80-an',  'Kaset favorit Ayah.', '#C2367A', false, 4),
    ('01937000-0000-7000-8000-000000000005', 'santai',      'Santai',      'Teman sore yang pelan.', '#2E7D6B', true, 5),
    ('01937000-0000-7000-8000-000000000006', 'fokus',       'Fokus',       'Biar kerjaan beres tanpa distraksi.', '#2D5BA8', true, 6),
    ('01937000-0000-7000-8000-000000000007', 'olahraga',    'Olahraga',    'Tempo cepat buat lari dan angkat beban.', '#C0392B', true, 7),
    ('01937000-0000-7000-8000-000000000008', 'tidur',       'Tidur',       'Pelan-pelan menuju lelap.', '#3B3A6E', true, 8),
    ('01937000-0000-7000-8000-000000000009', 'akustik',     'Akustik',     'Gitar, suara, dan sedikit gema.', '#7A5C2E', false, 9),
    ('01937000-0000-7000-8000-00000000000a', 'indie-lokal', 'Indie lokal', 'Dari kamar ke panggung kecil.', '#1F7A8C', false, 10);
