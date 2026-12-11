//! Beranda, the 7-day chart, and recommendations ("Untuk kamu", autoplay after the queue).

use api_types::*;
use axum::extract::{Query, State};
use axum::routing::get;
use axum::{Json, Router};
use nada_core::home::{quick_picks, ShelfKind, QUICK_PICKS, SHELF_SIZE};
use nada_core::{cursor, recommend, AppError, AppResult};
use nada_db::home as repo;
use nada_db::rows::summaries;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/home", get(home))
        .route("/charts/top", get(charts))
        .route("/me/recommendations", get(recommendations))
}

async fn recommended(state: &AppState, me: UserId, seed: Option<TrackId>, limit: usize) -> AppResult<Vec<TrackSummary>> {
    let candidates = repo::candidates(&state.db, me, seed).await?;
    let ids = recommend::rank(candidates, limit);
    let rows = repo::tracks_in_order(&state.db, me, &ids).await?;
    Ok(summaries(&rows, state.urls()))
}

async fn home(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Home>> {
    let (db, me, urls) = (&state.db, user.id, state.urls());
    let picks = QUICK_PICKS as i64;
    let (greeting_name, categories, is_empty, recent, favourites, newest, top_week, for_you, playlists) = tokio::try_join!(
        repo::display_name(db, me),
        repo::categories(db),
        repo::nothing_listed(db, me),
        repo::recently_played(db, me, SHELF_SIZE),
        repo::most_played(db, me, picks),
        repo::newest(db, me, SHELF_SIZE),
        repo::top_week(db, me, SHELF_SIZE),
        recommended(&state, me, None, SHELF_SIZE as usize),
        repo::recent_playlists(db, me, SHELF_SIZE),
    )?;

    let newest_ids: Vec<_> = newest.iter().map(|r| r.id).collect();
    let pick_ids = quick_picks(&recent[..recent.len().min(QUICK_PICKS)], &favourites, &newest_ids);
    let quick = repo::tracks_in_order(db, me, &pick_ids).await?;
    let continue_rows = repo::tracks_in_order(db, me, &recent).await?;

    let shelves = ShelfKind::ALL
        .into_iter()
        .filter_map(|kind| {
            let items = match kind {
                ShelfKind::Continue => ShelfItems::Tracks(summaries(&continue_rows, urls)),
                ShelfKind::TopWeek => ShelfItems::Tracks(top_week.iter().map(|r| r.track.to_summary(urls)).collect()),
                ShelfKind::NewUploads => ShelfItems::Tracks(summaries(&newest, urls)),
                ShelfKind::ForYou => ShelfItems::Tracks(for_you.clone()),
                ShelfKind::RecentPlaylists => ShelfItems::Playlists(playlists.iter().map(|p| p.to_summary(urls)).collect()),
            };
            let empty = match &items {
                ShelfItems::Tracks(v) => v.is_empty(),
                ShelfItems::Playlists(v) => v.is_empty(),
                ShelfItems::Albums(v) => v.is_empty(),
                ShelfItems::Artists(v) => v.is_empty(),
            };
            (!empty).then(|| Shelf {
                id: kind.id().into(),
                title: kind.title().into(),
                subtitle: kind.subtitle().map(Into::into),
                items,
            })
        })
        .collect();

    let categories: Vec<Category> = categories.iter().map(|c| c.to_dto(urls)).collect();
    Ok(Json(Home {
        greeting_name,
        moods: categories.iter().filter(|c| c.is_mood).cloned().collect(),
        quick_picks: summaries(&quick, urls),
        shelves,
        categories,
        is_empty,
    }))
}

async fn charts(State(state): State<AppState>, user: AuthUser, Query(q): Query<ChartQuery>) -> ApiResult<Json<Vec<ChartEntry>>> {
    let rows = repo::top_week(&state.db, user.id, cursor::limit(q.limit)).await?;
    Ok(Json(
        rows.iter()
            .zip(1u32..)
            .map(|(r, rank)| ChartEntry { rank, plays_7d: r.plays_7d, track: r.track.to_summary(state.urls()) })
            .collect(),
    ))
}

/// A `seed` the caller cannot open is 404, like opening that track directly.
async fn recommendations(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<RecommendationQuery>,
) -> ApiResult<Json<Vec<TrackSummary>>> {
    if let Some(seed) = q.seed {
        let viewable = nada_db::tracks::access(&state.db, seed).await?.is_some_and(|t| t.can_view(&user.actor()));
        if !viewable {
            return Err(AppError::NotFound("Lagu").into());
        }
    }
    let limit = cursor::limit(q.limit) as usize;
    Ok(Json(recommended(&state, user.id, q.seed, limit).await?))
}
