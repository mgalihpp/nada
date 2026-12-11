//! Lagu disukai and Koleksi: likes, the library view, and saving albums and playlists.

use std::collections::HashMap;

use api_types::*;
use axum::extract::{Path, Query, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use nada_core::library::{self as rules, Entry};
use nada_core::{cursor, AppError};
use nada_db::{catalog as catalog_repo, library as repo, playlists as playlist_repo, tracks as track_repo};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me/likes", get(likes))
        .route("/me/likes/{track_id}", put(like).delete(unlike))
        .route("/me/library", get(library))
        .route("/me/library/{kind}/{id}", put(save).delete(unsave))
}

async fn likes(State(state): State<AppState>, user: AuthUser, Query(q): Query<PageQuery>) -> ApiResult<Json<Page<TrackSummary>>> {
    let limit = cursor::limit(q.limit);
    let after = q.cursor.as_deref().map(cursor::decode_time).transpose()?;
    let rows = repo::liked_page(&state.db, &user.actor(), after, limit).await?;
    let (rows, next_cursor) = cursor::split_page(rows, limit, |(id, at)| cursor::encode_time(*at, *id));
    let ids: Vec<Uuid> = rows.iter().map(|(id, _)| *id).collect();
    let mut tracks: HashMap<Uuid, TrackSummary> = track_repo::rows_by_ids(&state.db, user.id, &ids)
        .await?
        .iter()
        .map(|r| (r.id, r.to_summary(state.urls())))
        .collect();
    let items = ids.iter().filter_map(|id| tracks.remove(id)).collect();
    Ok(Json(Page { items, next_cursor }))
}

async fn like(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<Ok>> {
    match track_repo::access(&state.db, id).await? {
        Some(t) if t.can_view(&user.actor()) => {}
        _ => return Err(AppError::NotFound("Lagu").into()),
    }
    repo::like(&state.db, user.id, id).await?;
    Ok(Json(Ok::YES))
}

/// No visibility check: a track that went private must still be removable from the list.
async fn unlike(State(state): State<AppState>, user: AuthUser, Path(id): Path<TrackId>) -> ApiResult<Json<Ok>> {
    repo::unlike(&state.db, user.id, id).await?;
    Ok(Json(Ok::YES))
}

fn pinned(item: LibraryItem, name: &str) -> Entry {
    Entry {
        item,
        name: name.into(),
        creator: String::new(),
        added_at: OffsetDateTime::UNIX_EPOCH,
        last_activity: OffsetDateTime::UNIX_EPOCH,
    }
}

async fn library(State(state): State<AppState>, user: AuthUser, Query(q): Query<LibraryQuery>) -> ApiResult<Json<Library>> {
    let actor = user.actor();
    let urls = state.urls();
    let counts = repo::counts(&state.db, &actor).await?;
    let mut entries = vec![
        pinned(LibraryItem::LikedSongs { count: counts.liked }, rules::LIKED_SONGS_LABEL),
        pinned(LibraryItem::Uploads { count: counts.uploads }, rules::UPLOADS_LABEL),
    ];
    entries.extend(repo::playlists(&state.db, &actor).await?.into_iter().map(|r| Entry {
        name: r.playlist.title.clone(),
        creator: r.playlist.owner_display_name.clone(),
        added_at: r.added_at,
        last_activity: r.playlist.updated_at.max(r.added_at),
        item: LibraryItem::Playlist { playlist: r.playlist.to_summary(urls), pinned: r.pinned },
    }));
    entries.extend(catalog_repo::saved_albums(&state.db, user.id).await?.into_iter().map(|r| Entry {
        name: r.album.title.clone(),
        creator: r.album.artist_name.clone(),
        added_at: r.saved_at,
        last_activity: r.saved_at,
        item: LibraryItem::Album { album: r.album.to_summary(urls) },
    }));
    entries.extend(catalog_repo::followed_artists(&state.db, user.id).await?.into_iter().map(|r| Entry {
        name: r.artist.name.clone(),
        creator: r.artist.name.clone(),
        added_at: r.followed_at,
        last_activity: r.followed_at,
        item: LibraryItem::Artist { artist: r.artist.to_summary(urls) },
    }));
    Ok(Json(Library { items: rules::arrange(entries, q.filter, q.sort, q.q.as_deref()) }))
}

fn kind(raw: &str) -> ApiResult<LibraryKind> {
    Ok(LibraryKind::parse(raw).ok_or(AppError::NotFound("Jenis koleksi"))?)
}

async fn save(State(state): State<AppState>, user: AuthUser, Path((raw, id)): Path<(String, Uuid)>) -> ApiResult<Json<Ok>> {
    let kind = kind(&raw)?;
    match kind {
        LibraryKind::Playlist => {
            let playlist = match playlist_repo::access(&state.db, PlaylistId(id)).await? {
                Some(p) if p.can_view(&user.actor()) => p,
                _ => return Err(AppError::NotFound("Playlist").into()),
            };
            // Own playlists are always in the library already.
            if playlist.owner_id == user.id.0 {
                return Ok(Json(Ok::YES));
            }
        }
        LibraryKind::Album => {
            catalog_repo::album(&state.db, user.id, AlbumId(id)).await?.ok_or(AppError::NotFound("Album"))?;
        }
    }
    repo::save(&state.db, user.id, kind, id).await?;
    Ok(Json(Ok::YES))
}

async fn unsave(State(state): State<AppState>, user: AuthUser, Path((raw, id)): Path<(String, Uuid)>) -> ApiResult<Json<Ok>> {
    repo::unsave(&state.db, user.id, kind(&raw)?, id).await?;
    Ok(Json(Ok::YES))
}
