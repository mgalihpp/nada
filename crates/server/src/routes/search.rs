//! Search (PostgreSQL full text + trigram) and recent searches.

use std::collections::HashMap;
use std::sync::Arc;

use api_types::*;
use axum::extract::{Path, Query, State};
use axum::routing::{delete, get};
use axum::{Json, Router};
use nada_core::search::{self as rules, RecentKey, RecentKind, SearchText, SECTION_PAGE, SECTION_PREVIEW};
use nada_core::{cursor, normalize, AppError};
use nada_db::search::{self as repo, RecentRow, Section};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/search", get(search))
        .route("/me/recent-searches", get(list_recent).post(add_recent).delete(clear_recent))
        .route("/me/recent-searches/{id}", delete(delete_recent))
}

async fn search(State(state): State<AppState>, user: AuthUser, Query(q): Query<SearchQuery>) -> ApiResult<Json<SearchResults>> {
    let Some(text) = rules::parse_query(&q.q) else {
        return Ok(Json(SearchResults { query: normalize::clean(&q.q), ..Default::default() }));
    };
    let offset = match q.kind {
        SearchType::All => 0,
        _ => cursor::decode_offset(q.cursor.as_deref())?,
    };
    let key = rules::cache_key(user.id.0, q.kind, &text.norm, offset);
    if let Some(hit) = state.search_cache.get(&key).await {
        return Ok(Json((*hit).clone()));
    }
    let results = run(&state, user.id, &text, q.kind, offset).await?;
    state.search_cache.insert(key, Arc::new(results.clone())).await;
    Ok(Json(results))
}

fn skipped<T>() -> nada_core::AppResult<Section<T>> {
    Ok(Section { rows: Vec::new(), more: false })
}

fn page<R, T>(section: Section<R>, offset: i64, limit: i64, map: impl Fn(&R) -> T) -> Page<T> {
    Page {
        items: section.rows.iter().map(map).collect(),
        next_cursor: section.more.then(|| cursor::encode_offset(offset + limit)),
    }
}

/// `all` fills every section with a short preview plus the top hit; a single type pages
/// through that section only.
async fn run(state: &AppState, me: UserId, text: &SearchText, kind: SearchType, offset: i64) -> ApiResult<SearchResults> {
    let db = &state.db;
    let urls = state.urls();
    let limit = if kind == SearchType::All { SECTION_PREVIEW } else { SECTION_PAGE };
    let wants = |k: SearchType| kind == SearchType::All || kind == k;

    let (tracks, uploads, artists, albums, playlists, users) = tokio::try_join!(
        async { if wants(SearchType::Tracks) { repo::tracks(db, me, text, false, limit, offset).await } else { skipped() } },
        async { if wants(SearchType::Uploads) { repo::tracks(db, me, text, true, limit, offset).await } else { skipped() } },
        async { if wants(SearchType::Artists) { repo::artists(db, me, text, limit, offset).await } else { skipped() } },
        async { if wants(SearchType::Albums) { repo::albums(db, me, text, limit, offset).await } else { skipped() } },
        async { if wants(SearchType::Playlists) { repo::playlists(db, me, text, limit, offset).await } else { skipped() } },
        async { if wants(SearchType::Users) { repo::users(db, me, text, limit, offset).await } else { skipped() } },
    )?;

    let mut results = SearchResults {
        query: text.text.clone(),
        top: None,
        tracks: page(tracks, offset, limit, |r| r.to_summary(urls)),
        uploads: page(uploads, offset, limit, |r| r.to_summary(urls)),
        artists: page(artists, offset, limit, |r| r.to_summary(urls)),
        albums: page(albums, offset, limit, |r| r.to_summary(urls)),
        playlists: page(playlists, offset, limit, |r| r.to_summary(urls)),
        users: page(users, offset, limit, |r| r.to_ref(urls)),
    };
    if kind == SearchType::All {
        results.top = top_hit(&results, &text.norm);
    }
    Ok(results)
}

fn top_hit(r: &SearchResults, norm: &str) -> Option<SearchHit> {
    let names = [
        r.tracks.items.first().map(|t| t.title.as_str()),
        r.artists.items.first().map(|a| a.name.as_str()),
        r.albums.items.first().map(|a| a.title.as_str()),
        r.playlists.items.first().map(|p| p.title.as_str()),
        r.users.items.first().map(|u| u.display_name.as_str()),
    ];
    Some(match rules::pick_top(norm, &names)? {
        0 => SearchHit::Track(r.tracks.items[0].clone()),
        1 => SearchHit::Artist(r.artists.items[0].clone()),
        2 => SearchHit::Album(r.albums.items[0].clone()),
        3 => SearchHit::Playlist(r.playlists.items[0].clone()),
        _ => SearchHit::User(r.users.items[0].clone()),
    })
}

// ---------------------------------------------------------------- recent searches

/// Resolves items the viewer may still open; anything deleted or made private is absent.
async fn resolve(state: &AppState, me: UserId, items: &[(RecentKind, Uuid)]) -> ApiResult<HashMap<(RecentKind, Uuid), SearchHit>> {
    let ids = |kind: RecentKind| -> Vec<Uuid> { items.iter().filter(|(k, _)| *k == kind).map(|(_, id)| *id).collect() };
    let (db, urls) = (&state.db, state.urls());
    let mut out = HashMap::new();
    for row in repo::tracks_by_ids(db, me, &ids(RecentKind::Track)).await? {
        out.insert((RecentKind::Track, row.id), SearchHit::Track(row.to_summary(urls)));
    }
    for row in repo::artists_by_ids(db, me, &ids(RecentKind::Artist)).await? {
        out.insert((RecentKind::Artist, row.id), SearchHit::Artist(row.to_summary(urls)));
    }
    for row in repo::albums_by_ids(db, me, &ids(RecentKind::Album)).await? {
        out.insert((RecentKind::Album, row.id), SearchHit::Album(row.to_summary(urls)));
    }
    for row in repo::playlists_by_ids(db, me, &ids(RecentKind::Playlist)).await? {
        out.insert((RecentKind::Playlist, row.id), SearchHit::Playlist(row.to_summary(urls)));
    }
    for row in repo::users_by_ids(db, me, &ids(RecentKind::User)).await? {
        out.insert((RecentKind::User, row.id), SearchHit::User(row.to_ref(urls)));
    }
    Ok(out)
}

/// `None` for an item entry whose item is gone.
fn to_recent(row: &RecentRow, hits: &HashMap<(RecentKind, Uuid), SearchHit>) -> Option<RecentSearch> {
    let item = match row.item() {
        Some(key) => Some(hits.get(&key)?.clone()),
        None => None,
    };
    Some(RecentSearch { id: RecentSearchId(row.id), query: row.query.clone(), item, created_at: row.created_at })
}

async fn list_recent(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<RecentSearch>>> {
    let rows = repo::recent(&state.db, user.id).await?;
    let items: Vec<(RecentKind, Uuid)> = rows.iter().filter_map(RecentRow::item).collect();
    let hits = resolve(&state, user.id, &items).await?;
    Ok(Json(rows.iter().filter_map(|r| to_recent(r, &hits)).collect()))
}

async fn add_recent(State(state): State<AppState>, user: AuthUser, Json(input): Json<RecentSearchInput>) -> ApiResult<Json<RecentSearch>> {
    let key = rules::recent_key(input)?;
    let hits = match key {
        RecentKey::Item(kind, id) => {
            let hits = resolve(&state, user.id, &[(kind, id)]).await?;
            if hits.is_empty() {
                return Err(AppError::NotFound(kind.label()).into());
            }
            hits
        }
        RecentKey::Query(_) => HashMap::new(),
    };
    let row = repo::add_recent(&state.db, user.id, &key).await?;
    let recent = to_recent(&row, &hits).ok_or_else(|| AppError::internal("recent item vanished"))?;
    Ok(Json(recent))
}

async fn clear_recent(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<api_types::Ok>> {
    repo::clear_recent(&state.db, user.id).await?;
    Ok(Json(api_types::Ok::YES))
}

async fn delete_recent(State(state): State<AppState>, user: AuthUser, Path(id): Path<RecentSearchId>) -> ApiResult<Json<api_types::Ok>> {
    if !repo::delete_recent(&state.db, user.id, id).await? {
        return Err(AppError::NotFound("Riwayat cari").into());
    }
    Ok(Json(api_types::Ok::YES))
}
