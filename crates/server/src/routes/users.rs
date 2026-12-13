//! Public user profiles and user follows.

use api_types::*;
use axum::extract::{Path, State};
use axum::routing::{get, put};
use axum::{Json, Router};
use nada_core::{users, AppError};
use nada_db::rows::summaries;
use nada_db::{auth as auth_repo, users as repo};

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/users/{username}", get(profile))
        .route("/users/{username}/follow", put(follow).delete(unfollow))
        .route("/users/{username}/followers", get(followers))
        .route("/users/{username}/following", get(following))
}

async fn find(state: &AppState, username: &str) -> ApiResult<auth_repo::UserRow> {
    Ok(auth_repo::find_by_username(&state.db, username.trim()).await?.ok_or(AppError::NotFound("Pengguna"))?)
}

async fn profile(State(state): State<AppState>, viewer: AuthUser, Path(username): Path<String>) -> ApiResult<Json<UserProfile>> {
    let target = find(&state, &username).await?;
    let id = UserId(target.id);
    let is_me = id == viewer.id;
    let db = &state.db;
    let urls = state.urls();
    let following = !is_me && repo::is_following(db, viewer.id, id).await?;
    let stats = repo::stats(db, viewer.id, id).await?;
    let public_playlists = repo::profile_playlists(db, viewer.id, id).await?.iter().map(|p| p.to_summary(urls)).collect();
    let public_uploads = summaries(&repo::profile_uploads(db, viewer.id, id).await?, urls);
    let (top_artists, top_tracks) = if is_me {
        let artists = repo::top_artists(db, id).await?.iter().map(|a| a.to_summary(urls)).collect();
        (artists, summaries(&repo::top_tracks(db, id).await?, urls))
    } else {
        (Vec::new(), Vec::new())
    };
    Ok(Json(UserProfile {
        user: UserRef {
            id,
            username: target.username.clone(),
            display_name: target.display_name.clone(),
            avatar_url: urls.avatar(target.avatar_key.as_deref()),
        },
        avatar_color: target.avatar_key.as_ref().and(target.avatar_color.clone()),
        bio: target.bio.clone(),
        is_me,
        following,
        stats,
        public_playlists,
        public_uploads,
        top_artists,
        top_tracks,
    }))
}

async fn follow(State(state): State<AppState>, user: AuthUser, Path(username): Path<String>) -> ApiResult<Json<Ok>> {
    let target = find(&state, &username).await?;
    users::require_not_self(user.id, UserId(target.id))?;
    repo::follow(&state.db, user.id, UserId(target.id)).await?;
    Ok(Json(Ok::YES))
}

async fn unfollow(State(state): State<AppState>, user: AuthUser, Path(username): Path<String>) -> ApiResult<Json<Ok>> {
    let target = find(&state, &username).await?;
    users::require_not_self(user.id, UserId(target.id))?;
    repo::unfollow(&state.db, user.id, UserId(target.id)).await?;
    Ok(Json(Ok::YES))
}

async fn followers(State(state): State<AppState>, _user: AuthUser, Path(username): Path<String>) -> ApiResult<Json<Vec<UserRef>>> {
    let target = find(&state, &username).await?;
    let rows = repo::followers(&state.db, UserId(target.id)).await?;
    Ok(Json(rows.iter().map(|r| r.to_ref(state.urls())).collect()))
}

async fn following(State(state): State<AppState>, _user: AuthUser, Path(username): Path<String>) -> ApiResult<Json<Vec<UserRef>>> {
    let target = find(&state, &username).await?;
    let rows = repo::following(&state.db, UserId(target.id)).await?;
    Ok(Json(rows.iter().map(|r| r.to_ref(state.urls())).collect()))
}
