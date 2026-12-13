//! Repository: playlists and their tracks.
//!
//! Convention: in queries built on [`playlist_select`] or [`TRACK_VIEWABLE`], `$1` is the
//! viewer's user id and `$2` whether the viewer is an admin.

use api_types::*;
use nada_core::media::{cover_size_key, UrlSigner};
use nada_core::policy::{Actor, Owned};
use nada_core::{normalize, playlists as rules, AppError, AppResult};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;
use crate::rows::UserRefRow;

/// Direct-access predicate for tracks inside a playlist, mirroring `policy::can_view`:
/// ready, and the viewer's own, or the viewer is admin, or public/unlisted and not hidden.
pub const TRACK_VIEWABLE: &str =
    "t.status = 'ready' AND (t.uploader_id = $1 OR $2 OR (t.visibility <> 'private' AND NOT t.hidden))";

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlaylistRow {
    pub id: Uuid,
    pub title: String,
    pub cover_key: Option<String>,
    pub visibility: String,
    pub track_count: i64,
    pub updated_at: OffsetDateTime,
    pub mosaic: Vec<String>,
    /// The custom cover's colour, or the first mosaic track's when there is no custom cover.
    pub cover_color: Option<String>,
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
            cover: signer.cover(self.cover_key.as_deref(), self.cover_color.as_deref()),
            mosaic: self.mosaic.iter().map(|k| signer.image_url(&cover_size_key(k, 300))).collect(),
            color: self.cover_color.clone(),
            visibility: Visibility::parse(&self.visibility).unwrap_or_default(),
            track_count: self.track_count,
            updated_at: self.updated_at,
        }
    }
}

/// `SELECT <PlaylistRow columns> FROM playlists p JOIN users u`. Counts and the mosaic only
/// cover tracks the viewer may see, so they do not reveal private tracks of others.
pub fn playlist_select() -> String {
    format!(
        "SELECT p.id, p.title, p.cover_key, p.visibility, p.updated_at,
                (SELECT count(*) FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                  WHERE pt.playlist_id = p.id AND {TRACK_VIEWABLE})::bigint AS track_count,
                CASE WHEN p.cover_key IS NULL THEN ARRAY(
                    SELECT m.k FROM (
                        SELECT COALESCE(t.cover_key, al.cover_key) AS k, min(pt.position) AS first
                        FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                        LEFT JOIN albums al ON al.id = t.album_id
                        WHERE pt.playlist_id = p.id AND COALESCE(t.cover_key, al.cover_key) IS NOT NULL
                          AND {TRACK_VIEWABLE}
                        GROUP BY 1) m
                    ORDER BY m.first LIMIT 4) ELSE '{{}}'::text[] END AS mosaic,
                CASE WHEN p.cover_key IS NULL THEN (
                    SELECT CASE WHEN t.cover_key IS NULL THEN al.cover_color ELSE t.cover_color END
                    FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                    LEFT JOIN albums al ON al.id = t.album_id
                    WHERE pt.playlist_id = p.id AND COALESCE(t.cover_key, al.cover_key) IS NOT NULL
                      AND {TRACK_VIEWABLE}
                    ORDER BY pt.position LIMIT 1) ELSE p.cover_color END AS cover_color,
                u.id AS owner_id, u.username AS owner_username, u.display_name AS owner_display_name,
                u.avatar_key AS owner_avatar_key"
    )
}

const PLAYLIST_FROM: &str = "FROM playlists p JOIN users u ON u.id = p.owner_id";

/// What a handler needs to decide access.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlaylistAccess {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub visibility: String,
    pub cover_key: Option<String>,
}

impl Owned for PlaylistAccess {
    fn owner_id(&self) -> UserId {
        UserId(self.owner_id)
    }
}

impl PlaylistAccess {
    pub fn can_view(&self, actor: &Actor) -> bool {
        nada_core::policy::can_view(self.owner_id(), Visibility::parse(&self.visibility).unwrap_or_default(), false, actor)
    }
}

pub async fn access(db: &PgPool, id: PlaylistId) -> AppResult<Option<PlaylistAccess>> {
    sqlx::query_as::<_, PlaylistAccess>("SELECT id, owner_id, visibility, cover_key FROM playlists WHERE id = $1")
        .bind(id.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PlaylistDetailRow {
    #[sqlx(flatten)]
    pub summary: PlaylistRow,
    pub description: Option<String>,
    pub category_slug: Option<String>,
    pub category_name: Option<String>,
    pub saved: bool,
}

/// One playlist as the viewer sees it. Access must already be checked.
pub async fn detail(db: &PgPool, viewer: &Actor, id: PlaylistId) -> AppResult<Option<PlaylistDetailRow>> {
    sqlx::query_as::<_, PlaylistDetailRow>(crate::fragments(format!(
        "{}, p.description, c.slug AS category_slug, c.name AS category_name,
                EXISTS (SELECT 1 FROM saved_items s WHERE s.user_id = $1 AND s.item_type = 'playlist'
                        AND s.item_id = p.id) AS saved
         {PLAYLIST_FROM} LEFT JOIN categories c ON c.id = p.category_id
         WHERE p.id = $3",
        playlist_select()
    )))
    .bind(viewer.id.0)
    .bind(viewer.is_admin())
    .bind(id.0)
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

/// A playlist row's place and provenance; the track itself is loaded with `TRACK_SELECT`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct EntryRow {
    pub track_id: Uuid,
    pub position: f64,
    pub added_at: OffsetDateTime,
    pub added_by_id: Option<Uuid>,
    pub added_by_username: Option<String>,
    pub added_by_display_name: Option<String>,
    pub added_by_avatar_key: Option<String>,
}

impl EntryRow {
    pub fn added_by(&self) -> Option<UserRefRow> {
        Some(UserRefRow {
            id: self.added_by_id?,
            username: self.added_by_username.clone()?,
            display_name: self.added_by_display_name.clone()?,
            avatar_key: self.added_by_avatar_key.clone(),
        })
    }
}

/// The viewer-visible tracks of a playlist in order.
pub async fn entries(db: &PgPool, viewer: &Actor, id: PlaylistId) -> AppResult<Vec<EntryRow>> {
    sqlx::query_as::<_, EntryRow>(crate::fragments(format!(
        "SELECT pt.track_id, pt.position::float8 AS position, pt.added_at,
                u.id AS added_by_id, u.username AS added_by_username, u.display_name AS added_by_display_name,
                u.avatar_key AS added_by_avatar_key
         FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
         LEFT JOIN users u ON u.id = pt.added_by
         WHERE pt.playlist_id = $3 AND {TRACK_VIEWABLE}
         ORDER BY pt.position, pt.added_at, pt.track_id"
    )))
    .bind(viewer.id.0)
    .bind(viewer.is_admin())
    .bind(id.0)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

/// Of `ids`, the ready tracks `owner` may view, so nobody can put someone else's private
/// track into a playlist.
pub async fn viewable_tracks(db: &PgPool, owner: &Actor, ids: &[Uuid]) -> AppResult<Vec<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(crate::fragments(format!(
        "SELECT t.id FROM tracks t WHERE t.id = ANY($3) AND {TRACK_VIEWABLE}"
    )))
    .bind(owner.id.0)
    .bind(owner.is_admin())
    .bind(ids)
    .fetch_all(db)
    .await
    .map_err(db_err)
}

async fn category(conn: &mut PgConnection, slug: Option<&str>) -> AppResult<Option<Uuid>> {
    match slug.map(str::trim).filter(|s| !s.is_empty()) {
        Some(slug) => Ok(Some(crate::tracks::category_id(conn, slug).await?)),
        None => Ok(None),
    }
}

pub struct NewPlaylist<'a> {
    pub owner: UserId,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub visibility: Visibility,
    pub category: Option<&'a str>,
    pub tracks: &'a [Uuid],
}

pub async fn create(db: &PgPool, p: &NewPlaylist<'_>) -> AppResult<PlaylistId> {
    let id = Uuid::now_v7();
    let mut tx = db.begin().await.map_err(db_err)?;
    let category = category(&mut tx, p.category).await?;
    sqlx::query(
        "INSERT INTO playlists (id, owner_id, title, description, visibility, category_id) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(p.owner.0)
    .bind(normalize::clean(p.title))
    .bind(normalize::non_empty(p.description))
    .bind(p.visibility.as_str())
    .bind(category)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    insert_tracks(&mut tx, id, p.owner, p.tracks, &rules::append_positions(None, p.tracks.len())).await?;
    tx.commit().await.map_err(db_err)?;
    Ok(PlaylistId(id))
}

pub async fn update(db: &PgPool, id: PlaylistId, req: &UpdatePlaylistRequest) -> AppResult<()> {
    let mut tx = db.begin().await.map_err(db_err)?;
    let category = match req.category.as_deref() {
        Some(slug) => Some(category(&mut tx, Some(slug)).await?),
        None => None,
    };
    sqlx::query(
        "UPDATE playlists SET
            title = COALESCE($2, title),
            description = CASE WHEN $3 THEN $4 ELSE description END,
            visibility = COALESCE($5, visibility),
            category_id = CASE WHEN $6 THEN $7 ELSE category_id END,
            updated_at = now()
         WHERE id = $1",
    )
    .bind(id.0)
    .bind(req.title.as_deref().map(normalize::clean))
    .bind(req.description.is_some())
    .bind(normalize::non_empty(req.description.as_deref()))
    .bind(req.visibility.map(|v| v.as_str()))
    .bind(category.is_some())
    .bind(category.flatten())
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)
}

/// Deletes the playlist and every library entry pointing at it; returns the cover prefix.
pub async fn delete(db: &PgPool, id: PlaylistId) -> AppResult<Option<String>> {
    let mut tx = db.begin().await.map_err(db_err)?;
    sqlx::query("DELETE FROM saved_items WHERE item_type = 'playlist' AND item_id = $1")
        .bind(id.0)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    let cover = sqlx::query_scalar::<_, Option<String>>("DELETE FROM playlists WHERE id = $1 RETURNING cover_key")
        .bind(id.0)
        .fetch_optional(&mut *tx)
        .await
        .map_err(db_err)?
        .flatten();
    tx.commit().await.map_err(db_err)?;
    Ok(cover)
}

/// Points the playlist at a new cover and returns the previous prefix for cleanup.
pub async fn set_cover(db: &PgPool, id: PlaylistId, prefix: &str, color: &str) -> AppResult<Option<String>> {
    sqlx::query_scalar::<_, Option<String>>(
        "UPDATE playlists p SET cover_key = $2, cover_color = $3, updated_at = now()
         FROM (SELECT cover_key FROM playlists WHERE id = $1 FOR UPDATE) old
         WHERE p.id = $1 RETURNING old.cover_key",
    )
    .bind(id.0)
    .bind(prefix)
    .bind(color)
    .fetch_optional(db)
    .await
    .map_err(db_err)
    .map(Option::flatten)
}

/// Bumps `updated_at` and takes the row lock, so concurrent edits of one playlist's
/// positions run one after another.
async fn lock(conn: &mut PgConnection, id: PlaylistId) -> AppResult<()> {
    let res = sqlx::query("UPDATE playlists SET updated_at = now() WHERE id = $1")
        .bind(id.0)
        .execute(conn)
        .await
        .map_err(db_err)?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Playlist"));
    }
    Ok(())
}

async fn insert_tracks(conn: &mut PgConnection, id: Uuid, by: UserId, ids: &[Uuid], positions: &[f64]) -> AppResult<Vec<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO playlist_tracks (playlist_id, track_id, position, added_by)
         SELECT $1, n.id, n.p, $4 FROM UNNEST($2::uuid[], $3::float8[]) AS n(id, p)
         ON CONFLICT DO NOTHING
         RETURNING track_id",
    )
    .bind(id)
    .bind(ids)
    .bind(positions)
    .bind(by.0)
    .fetch_all(conn)
    .await
    .map_err(db_err)
}

/// Adds tracks not yet in the playlist and returns those added. Without `positions` they go
/// to the end in request order; with them (Undo of a removal) each goes back to its old spot.
pub async fn add_tracks(db: &PgPool, id: PlaylistId, by: UserId, ids: &[Uuid], positions: &[f64]) -> AppResult<Vec<Uuid>> {
    let mut tx = db.begin().await.map_err(db_err)?;
    lock(&mut tx, id).await?;
    let present: Vec<Uuid> =
        sqlx::query_scalar("SELECT track_id FROM playlist_tracks WHERE playlist_id = $1 AND track_id = ANY($2)")
            .bind(id.0)
            .bind(ids)
            .fetch_all(&mut *tx)
            .await
            .map_err(db_err)?;
    let fresh: Vec<(Uuid, Option<f64>)> = ids
        .iter()
        .enumerate()
        .filter(|(_, t)| !present.contains(t))
        .map(|(i, t)| (*t, positions.get(i).copied()))
        .collect();
    let new_ids: Vec<Uuid> = fresh.iter().map(|(t, _)| *t).collect();
    let new_positions: Vec<f64> = if positions.is_empty() {
        let last: Option<f64> =
            sqlx::query_scalar("SELECT max(position)::float8 FROM playlist_tracks WHERE playlist_id = $1")
                .bind(id.0)
                .fetch_one(&mut *tx)
                .await
                .map_err(db_err)?;
        rules::append_positions(last, new_ids.len())
    } else {
        fresh.iter().map(|(_, p)| p.unwrap_or_default()).collect()
    };
    let added = insert_tracks(&mut tx, id.0, by, &new_ids, &new_positions).await?;
    tx.commit().await.map_err(db_err)?;
    Ok(added)
}

pub async fn remove_tracks(db: &PgPool, id: PlaylistId, ids: &[Uuid]) -> AppResult<()> {
    let mut tx = db.begin().await.map_err(db_err)?;
    lock(&mut tx, id).await?;
    sqlx::query("DELETE FROM playlist_tracks WHERE playlist_id = $1 AND track_id = ANY($2)")
        .bind(id.0)
        .bind(ids)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    tx.commit().await.map_err(db_err)
}

/// Moves `track` right after `after` (first when `None`), renumbering when the gap ran out.
pub async fn reorder(db: &PgPool, id: PlaylistId, track: TrackId, after: Option<TrackId>) -> AppResult<()> {
    let mut tx = db.begin().await.map_err(db_err)?;
    lock(&mut tx, id).await?;
    let order: Vec<(TrackId, f64)> = sqlx::query_as::<_, (Uuid, f64)>(
        "SELECT track_id, position::float8 FROM playlist_tracks WHERE playlist_id = $1
         ORDER BY position, added_at, track_id",
    )
    .bind(id.0)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?
    .into_iter()
    .map(|(t, p)| (TrackId(t), p))
    .collect();
    let writes: Vec<(TrackId, f64)> = match rules::reorder(&order, track, after)? {
        rules::Reorder::Unchanged => Vec::new(),
        rules::Reorder::Move(p) => vec![(track, p)],
        rules::Reorder::Renumber(all) => all,
    };
    let ids: Vec<Uuid> = writes.iter().map(|(t, _)| t.0).collect();
    let positions: Vec<f64> = writes.iter().map(|(_, p)| *p).collect();
    sqlx::query(
        "UPDATE playlist_tracks pt SET position = n.p
         FROM UNNEST($2::uuid[], $3::float8[]) AS n(id, p)
         WHERE pt.playlist_id = $1 AND pt.track_id = n.id",
    )
    .bind(id.0)
    .bind(&ids)
    .bind(&positions)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)
}

/// Public playlists tagged with a category, for its page.
pub async fn in_category(db: &PgPool, viewer: &Actor, slug: &str, limit: i64) -> AppResult<Vec<PlaylistRow>> {
    sqlx::query_as::<_, PlaylistRow>(crate::fragments(format!(
        "{} {PLAYLIST_FROM} JOIN categories c ON c.id = p.category_id
         WHERE c.slug = $3 AND p.visibility = 'public'
         ORDER BY p.updated_at DESC LIMIT $4",
        playlist_select()
    )))
    .bind(viewer.id.0)
    .bind(viewer.is_admin())
    .bind(slug)
    .bind(limit)
    .fetch_all(db)
    .await
    .map_err(db_err)
}
