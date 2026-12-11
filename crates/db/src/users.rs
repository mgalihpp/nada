//! Own profile edits, taste onboarding, public profiles and user follows.

use api_types::*;
use nada_core::media::{cover_size_key, UrlSigner};
use nada_core::users::ProfileEdit;
use nada_core::AppResult;
use sqlx::PgPool;
use uuid::Uuid;

use crate::db_err;
use crate::rows::{TrackRow, UserRefRow, TRACK_LISTED, TRACK_SELECT, USER_REF_COLS};

const PROFILE_LIST_MAX: i64 = 50;
const FOLLOW_LIST_MAX: i64 = 200;
const TOP_MAX: i64 = 10;
const ONBOARDING_ARTISTS_MAX: i64 = 30;

// ---------------------------------------------------------------- own account

pub async fn username_taken_by_other(db: &PgPool, username: &str, me: UserId) -> AppResult<bool> {
    let (taken,): (bool,) = sqlx::query_as("SELECT EXISTS(SELECT 1 FROM users WHERE username = $1 AND id <> $2)")
        .bind(username)
        .bind(me.0)
        .fetch_one(db)
        .await
        .map_err(db_err)?;
    Ok(taken)
}

pub async fn update_profile(db: &PgPool, me: UserId, edit: &ProfileEdit) -> AppResult<()> {
    sqlx::query(
        "UPDATE users SET
            display_name = COALESCE($2, display_name),
            username = COALESCE($3, username),
            bio = CASE WHEN $4 THEN $5 ELSE bio END
         WHERE id = $1",
    )
    .bind(me.0)
    .bind(edit.display_name.as_deref())
    .bind(edit.username.as_deref())
    .bind(edit.bio.is_some())
    .bind(edit.bio.clone().flatten())
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Sets the avatar prefix and returns the previous one so its files can be removed.
pub async fn set_avatar(db: &PgPool, me: UserId, key: Option<&str>) -> AppResult<Option<String>> {
    let row: Option<(Option<String>,)> = sqlx::query_as(
        "UPDATE users u SET avatar_key = $2
         FROM (SELECT avatar_key FROM users WHERE id = $1 FOR UPDATE) old
         WHERE u.id = $1 RETURNING old.avatar_key",
    )
    .bind(me.0)
    .bind(key)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    Ok(row.and_then(|(k,)| k))
}

pub async fn set_onboarded(db: &PgPool, me: UserId) -> AppResult<()> {
    sqlx::query("UPDATE users SET onboarded = true WHERE id = $1").bind(me.0).execute(db).await.map_err(db_err)?;
    Ok(())
}

// ---------------------------------------------------------------- taste (M04)

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ArtistRow {
    pub id: Uuid,
    pub name: String,
    pub image_key: Option<String>,
    pub track_count: i64,
}

impl ArtistRow {
    pub fn to_summary(&self, signer: &dyn UrlSigner) -> ArtistSummary {
        ArtistSummary {
            id: ArtistId(self.id),
            name: self.name.clone(),
            image_url: signer.avatar(self.image_key.as_deref()),
            track_count: self.track_count,
        }
    }
}

const PUBLIC_TRACK: &str = "t.status = 'ready' AND t.visibility = 'public' AND NOT t.hidden";

/// Artists with the most public tracks, for the taste picker.
pub async fn onboarding_artists(db: &PgPool) -> AppResult<Vec<ArtistRow>> {
    sqlx::query_as::<_, ArtistRow>(crate::fragments(format!(
        "SELECT ar.id, ar.name, ar.image_key, count(t.id)::bigint AS track_count
         FROM artists ar JOIN tracks t ON t.artist_id = ar.id
         WHERE {PUBLIC_TRACK}
         GROUP BY ar.id
         ORDER BY track_count DESC, ar.name
         LIMIT $1"
    )))
    .bind(ONBOARDING_ARTISTS_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn count_artists(db: &PgPool, ids: &[ArtistId]) -> AppResult<i64> {
    let ids: Vec<Uuid> = ids.iter().map(|a| a.0).collect();
    let (n,): (i64,) = sqlx::query_as("SELECT count(*)::bigint FROM artists WHERE id = ANY($1)")
        .bind(ids)
        .fetch_one(db)
        .await
        .map_err(db_err)?;
    Ok(n)
}

/// Follows every existing artist in `ids` (keeps earlier follows) and marks onboarding done.
pub async fn set_taste(db: &PgPool, me: UserId, ids: &[ArtistId]) -> AppResult<()> {
    let ids: Vec<Uuid> = ids.iter().map(|a| a.0).collect();
    let mut tx = db.begin().await.map_err(db_err)?;
    sqlx::query(
        "INSERT INTO follows (user_id, artist_id) SELECT $1, id FROM artists WHERE id = ANY($2) ON CONFLICT DO NOTHING",
    )
    .bind(me.0)
    .bind(ids)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query("UPDATE users SET onboarded = true WHERE id = $1").bind(me.0).execute(&mut *tx).await.map_err(db_err)?;
    tx.commit().await.map_err(db_err)
}

// ---------------------------------------------------------------- user follows

pub async fn follow(db: &PgPool, me: UserId, target: UserId) -> AppResult<()> {
    sqlx::query("INSERT INTO user_follows (follower_id, followee_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(me.0)
        .bind(target.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn unfollow(db: &PgPool, me: UserId, target: UserId) -> AppResult<()> {
    sqlx::query("DELETE FROM user_follows WHERE follower_id = $1 AND followee_id = $2")
        .bind(me.0)
        .bind(target.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn is_following(db: &PgPool, me: UserId, target: UserId) -> AppResult<bool> {
    let (yes,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM user_follows WHERE follower_id = $1 AND followee_id = $2)")
            .bind(me.0)
            .bind(target.0)
            .fetch_one(db)
            .await
            .map_err(db_err)?;
    Ok(yes)
}

pub async fn followers(db: &PgPool, user: UserId) -> AppResult<Vec<UserRefRow>> {
    sqlx::query_as::<_, UserRefRow>(crate::fragments(format!(
        "SELECT {USER_REF_COLS} FROM user_follows f JOIN users u ON u.id = f.follower_id
         WHERE f.followee_id = $1 AND u.is_active ORDER BY f.followed_at DESC LIMIT $2"
    )))
    .bind(user.0)
    .bind(FOLLOW_LIST_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn following(db: &PgPool, user: UserId) -> AppResult<Vec<UserRefRow>> {
    sqlx::query_as::<_, UserRefRow>(crate::fragments(format!(
        "SELECT {USER_REF_COLS} FROM user_follows f JOIN users u ON u.id = f.followee_id
         WHERE f.follower_id = $1 AND u.is_active ORDER BY f.followed_at DESC LIMIT $2"
    )))
    .bind(user.0)
    .bind(FOLLOW_LIST_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

// ---------------------------------------------------------------- profile

#[derive(Debug, Clone, sqlx::FromRow)]
struct StatsRow {
    followers: i64,
    following: i64,
    public_playlists: i64,
    uploads: i64,
    minutes_listened_30d: i64,
    plays_30d: i64,
}

/// `$1` viewer, `$2` profile user. Plays are `start` events; minutes sum `complete` events,
/// using the track length when the client sent position 0.
pub async fn stats(db: &PgPool, viewer: UserId, user: UserId) -> AppResult<ProfileStats> {
    let row = sqlx::query_as::<_, StatsRow>(crate::fragments(format!(
        "SELECT
            (SELECT count(*) FROM user_follows f JOIN users u ON u.id = f.follower_id
              WHERE f.followee_id = $2 AND u.is_active)::bigint AS followers,
            ((SELECT count(*) FROM user_follows f JOIN users u ON u.id = f.followee_id
              WHERE f.follower_id = $2 AND u.is_active)
             + (SELECT count(*) FROM follows WHERE user_id = $2))::bigint AS following,
            (SELECT count(*) FROM playlists p
              WHERE p.owner_id = $2 AND (p.visibility = 'public' OR p.owner_id = $1))::bigint AS public_playlists,
            (SELECT count(*) FROM tracks t WHERE t.uploader_id = $2 AND {TRACK_LISTED})::bigint AS uploads,
            (SELECT COALESCE(sum(COALESCE(NULLIF(e.position_ms, 0), t.duration_ms)), 0) / 60000
              FROM play_events e JOIN tracks t ON t.id = e.track_id
              WHERE e.user_id = $2 AND e.event = 'complete' AND e.created_at > now() - interval '30 days')::bigint
              AS minutes_listened_30d,
            (SELECT count(*) FROM play_events e
              WHERE e.user_id = $2 AND e.event = 'start' AND e.created_at > now() - interval '30 days')::bigint
              AS plays_30d"
    )))
    .bind(viewer.0)
    .bind(user.0)
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    Ok(ProfileStats {
        followers: row.followers,
        following: row.following,
        public_playlists: row.public_playlists,
        uploads: row.uploads,
        minutes_listened_30d: row.minutes_listened_30d,
        plays_30d: row.plays_30d,
    })
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlaylistRow {
    pub id: Uuid,
    pub title: String,
    pub cover_key: Option<String>,
    pub visibility: String,
    pub track_count: i64,
    pub updated_at: time::OffsetDateTime,
    pub mosaic: Vec<String>,
    pub owner_id: Uuid,
    pub owner_username: String,
    pub owner_display_name: String,
    pub owner_avatar_key: Option<String>,
}

impl PlaylistRow {
    pub fn to_summary(&self, signer: &dyn UrlSigner) -> PlaylistSummary {
        PlaylistSummary {
            id: PlaylistId(self.id),
            title: self.title.clone(),
            owner: UserRef {
                id: UserId(self.owner_id),
                username: self.owner_username.clone(),
                display_name: self.owner_display_name.clone(),
                avatar_url: signer.avatar(self.owner_avatar_key.as_deref()),
            },
            cover: signer.cover(self.cover_key.as_deref(), None),
            mosaic: self.mosaic.iter().map(|k| signer.image_url(&cover_size_key(k, 300))).collect(),
            visibility: Visibility::parse(&self.visibility).unwrap_or_default(),
            track_count: self.track_count,
            updated_at: self.updated_at,
        }
    }
}

/// Public playlists of `user`, or all of them when the viewer is the owner.
pub async fn profile_playlists(db: &PgPool, viewer: UserId, user: UserId) -> AppResult<Vec<PlaylistRow>> {
    sqlx::query_as::<_, PlaylistRow>(crate::fragments(format!(
        "SELECT p.id, p.title, p.cover_key, p.visibility, p.updated_at,
                (SELECT count(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id)::bigint AS track_count,
                ARRAY(SELECT COALESCE(t.cover_key, al.cover_key)
                      FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                      LEFT JOIN albums al ON al.id = t.album_id
                      WHERE pt.playlist_id = p.id AND COALESCE(t.cover_key, al.cover_key) IS NOT NULL AND {TRACK_LISTED}
                      ORDER BY pt.position LIMIT 4) AS mosaic,
                u.id AS owner_id, u.username AS owner_username, u.display_name AS owner_display_name,
                u.avatar_key AS owner_avatar_key
         FROM playlists p JOIN users u ON u.id = p.owner_id
         WHERE p.owner_id = $2 AND (p.visibility = 'public' OR p.owner_id = $1)
         ORDER BY p.updated_at DESC LIMIT $3"
    )))
    .bind(viewer.0)
    .bind(user.0)
    .bind(PROFILE_LIST_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn profile_uploads(db: &PgPool, viewer: UserId, user: UserId) -> AppResult<Vec<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
        "{TRACK_SELECT} WHERE t.uploader_id = $2 AND {TRACK_LISTED} ORDER BY t.created_at DESC LIMIT $3"
    )))
    .bind(viewer.0)
    .bind(user.0)
    .bind(PROFILE_LIST_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// Most played artists of the last 30 days for `me`, over tracks still listed for them.
pub async fn top_artists(db: &PgPool, me: UserId) -> AppResult<Vec<ArtistRow>> {
    sqlx::query_as::<_, ArtistRow>(crate::fragments(format!(
        "SELECT ar.id, ar.name, ar.image_key,
                (SELECT count(*) FROM tracks pt WHERE pt.artist_id = ar.id AND pt.status = 'ready'
                   AND pt.visibility = 'public' AND NOT pt.hidden)::bigint AS track_count
         FROM play_events e JOIN tracks t ON t.id = e.track_id JOIN artists ar ON ar.id = t.artist_id
         WHERE e.user_id = $1 AND e.event = 'start' AND e.created_at > now() - interval '30 days' AND {TRACK_LISTED}
         GROUP BY ar.id
         ORDER BY count(*) DESC, ar.name
         LIMIT $2"
    )))
    .bind(me.0)
    .bind(TOP_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn top_tracks(db: &PgPool, me: UserId) -> AppResult<Vec<TrackRow>> {
    sqlx::query_as::<_, TrackRow>(crate::fragments(format!(
        "{TRACK_SELECT}
         JOIN (SELECT track_id, count(*) AS plays FROM play_events
               WHERE user_id = $1 AND event = 'start' AND created_at > now() - interval '30 days'
               GROUP BY track_id) p ON p.track_id = t.id
         WHERE {TRACK_LISTED}
         ORDER BY p.plays DESC, t.title
         LIMIT $2"
    )))
    .bind(me.0)
    .bind(TOP_MAX)
    .fetch_all(db)
    .await
    .map_err(db_err)
}
