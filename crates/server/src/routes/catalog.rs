//! Catalog pages built from uploads: albums, artists (and following them), categories.

use api_types::*;
use axum::extract::{Path, Query, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use nada_core::catalog::{category_kind, CategoryKind, VirtualCategory, MOST_PLAYED, NEW_UPLOADS};
use nada_core::{cursor, AppError};
use nada_db::catalog::{self as repo, ArtistDetailRow, Rank, TrackScope};
use nada_db::rows::summaries;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

const TOP_TRACKS: i64 = 10;
const ALBUMS_MAX: i64 = 50;
const MORE_BY_ARTIST: i64 = 10;
const CATEGORY_PLAYLISTS: i64 = 12;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/albums/{id}", get(album))
        .route("/artists/{id}", get(artist))
        .route("/artists/{id}/tracks", get(artist_tracks))
        .route("/me/follows/artists/{id}", put(follow).delete(unfollow))
        .route("/categories", get(categories))
        .route("/categories/{slug}/tracks", get(category_tracks))
}

async fn album(State(state): State<AppState>, user: AuthUser, Path(id): Path<AlbumId>) -> ApiResult<Json<Album>> {
    let db = &state.db;
    let urls = state.urls();
    let row = repo::album(db, user.id, id).await?.ok_or(AppError::NotFound("Album"))?;
    let tracks = summaries(&repo::album_tracks(db, user.id, id).await?, urls);
    let more = repo::artist_albums(db, user.id, ArtistId(row.artist_id), Some(id), MORE_BY_ARTIST).await?;
    Ok(Json(Album {
        album: row.to_summary(urls),
        duration_ms: u64::try_from(row.duration_ms).unwrap_or(0),
        saved: repo::album_saved(db, user.id, id).await?,
        tracks,
        more_by_artist: more.iter().map(|a| a.to_summary(urls)).collect(),
    }))
}

/// The artist if the caller can see at least one of its tracks.
async fn visible_artist(state: &AppState, user: &AuthUser, id: ArtistId) -> ApiResult<ArtistDetailRow> {
    Ok(repo::artist(&state.db, user.id, id).await?.ok_or(AppError::NotFound("Artis"))?)
}

async fn artist(State(state): State<AppState>, user: AuthUser, Path(id): Path<ArtistId>) -> ApiResult<Json<Artist>> {
    let row = visible_artist(&state, &user, id).await?;
    let db = &state.db;
    let urls = state.urls();
    let scope = TrackScope { artist: Some(id), category: None };
    let mut top = repo::ranked_tracks(db, user.id, scope, Rank::Popular, TOP_TRACKS, 0).await?;
    top.truncate(TOP_TRACKS as usize);
    let albums = repo::artist_albums(db, user.id, id, None, ALBUMS_MAX).await?;
    Ok(Json(Artist {
        id,
        name: row.name,
        bio: row.bio,
        image_url: urls.avatar(row.image_key.as_deref()),
        cover_color: row.cover_color,
        track_count: row.track_count,
        followers: row.followers,
        plays_7d: row.plays_7d,
        following: row.following,
        top_tracks: summaries(&top, urls),
        albums: albums.iter().map(|a| a.to_summary(urls)).collect(),
    }))
}

async fn ranked_page(
    state: &AppState,
    user: &AuthUser,
    scope: TrackScope<'_>,
    rank: Rank,
    q: &PageQuery,
) -> ApiResult<Page<TrackSummary>> {
    let limit = cursor::limit(q.limit);
    let offset = cursor::decode_offset(q.cursor.as_deref())?;
    let rows = repo::ranked_tracks(&state.db, user.id, scope, rank, limit, offset).await?;
    let (rows, next_cursor) = cursor::split_page(rows, limit, |_| cursor::encode_offset(offset + limit));
    Ok(Page { items: summaries(&rows, state.urls()), next_cursor })
}

async fn artist_tracks(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<ArtistId>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<Page<TrackSummary>>> {
    visible_artist(&state, &user, id).await?;
    let scope = TrackScope { artist: Some(id), category: None };
    Ok(Json(ranked_page(&state, &user, scope, Rank::Popular, &q).await?))
}

async fn follow(State(state): State<AppState>, user: AuthUser, Path(id): Path<ArtistId>) -> ApiResult<Json<Ok>> {
    visible_artist(&state, &user, id).await?;
    repo::follow_artist(&state.db, user.id, id).await?;
    Ok(Json(Ok::YES))
}

async fn unfollow(State(state): State<AppState>, user: AuthUser, Path(id): Path<ArtistId>) -> ApiResult<Json<Ok>> {
    repo::unfollow_artist(&state.db, user.id, id).await?;
    Ok(Json(Ok::YES))
}

/// Stored categories only; the computed tiles (`baru-diunggah`, `paling-diputar`) are not
/// listed, so category pickers never offer them.
async fn categories(State(state): State<AppState>, _user: AuthUser) -> ApiResult<Json<Vec<Category>>> {
    let rows = repo::categories(&state.db).await?;
    Ok(Json(rows.iter().map(|r| r.to_dto(state.urls())).collect()))
}

async fn virtual_category(state: &AppState, v: &VirtualCategory) -> ApiResult<Category> {
    Ok(Category {
        id: CategoryId(v.id),
        slug: v.slug.into(),
        name: v.name.into(),
        color: v.color.into(),
        image_url: None,
        is_mood: false,
        description: None,
        sort_order: 0,
        track_count: repo::public_track_count(&state.db).await?,
    })
}

async fn category_tracks(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> ApiResult<Json<CategoryPage>> {
    let (category, scope, rank, playlists) = match category_kind(slug.trim()) {
        CategoryKind::NewUploads => (virtual_category(&state, &NEW_UPLOADS).await?, TrackScope::default(), Rank::Newest, Vec::new()),
        CategoryKind::MostPlayed => (virtual_category(&state, &MOST_PLAYED).await?, TrackScope::default(), Rank::Popular, Vec::new()),
        CategoryKind::Stored(slug) => {
            let row = repo::category(&state.db, slug).await?.ok_or(AppError::NotFound("Kategori"))?;
            let playlists = nada_db::playlists::in_category(&state.db, &user.actor(), slug, CATEGORY_PLAYLISTS).await?;
            let scope = TrackScope { artist: None, category: Some(slug) };
            (row.to_dto(state.urls()), scope, Rank::Popular, playlists)
        }
    };
    let tracks = ranked_page(&state, &user, scope, rank, &q).await?;
    let category = Category { track_count: repo::listed_track_count(&state.db, user.id, scope.category).await?, ..category };
    Ok(Json(CategoryPage {
        category,
        tracks,
        playlists: playlists.iter().map(|p| p.to_summary(state.urls())).collect(),
    }))
}
