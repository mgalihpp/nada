//! Own account: profile, avatar, settings, taste onboarding (M04).

use api_types::validate as v;
use api_types::*;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use nada_core::media::{cover_prefix, cover_size_key};
use nada_core::{users, AppError};
use nada_db::{auth as auth_repo, settings as settings_repo, users as repo};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/me", get(get_me).patch(update_me))
        .route(
            "/me/avatar",
            put(put_avatar).delete(delete_avatar).layer(DefaultBodyLimit::max(v::IMAGE_MAX_BYTES as usize)),
        )
        .route("/me/settings", get(get_settings).patch(update_settings))
        .route("/onboarding/artists", get(onboarding_artists))
        .route("/me/taste", put(set_taste))
        .route("/me/onboarded", post(skip_onboarding))
}

async fn load_me(state: &AppState, user: &AuthUser) -> ApiResult<Json<Me>> {
    let row = auth_repo::active_user(&state.db, user.id).await?.ok_or(AppError::Unauthorized)?;
    Ok(Json(row.to_me(state.urls())))
}

async fn get_me(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Me>> {
    load_me(&state, &user).await
}

async fn update_me(State(state): State<AppState>, user: AuthUser, Json(req): Json<UpdateMeRequest>) -> ApiResult<Json<Me>> {
    let edit = users::profile_edit(&req)?;
    if let Some(username) = &edit.username
        && repo::username_taken_by_other(&state.db, username, user.id).await?
    {
        return Err(AppError::field("username", "Username sudah dipakai").into());
    }
    repo::update_profile(&state.db, user.id, &edit).await?;
    load_me(&state, &user).await
}

async fn put_avatar(State(state): State<AppState>, user: AuthUser, body: Bytes) -> ApiResult<Json<Me>> {
    if body.is_empty() {
        return Err(AppError::field("avatar", "Pilih gambar dulu").into());
    }
    let processed = tokio::task::spawn_blocking(move || nada_media::cover::process(&body))
        .await
        .map_err(AppError::internal)?
        .map_err(|e| AppError::field("avatar", e.to_string()))?;
    let prefix = cover_prefix("avatars", user.id.0, Uuid::now_v7());
    for (size, bytes) in &processed.sizes {
        state.store().save(&cover_size_key(&prefix, *size), bytes).await.map_err(AppError::internal)?;
    }
    let old = repo::set_avatar(&state.db, user.id, Some(&prefix), Some(&processed.color)).await?;
    remove_prefix(&state, old).await;
    load_me(&state, &user).await
}

async fn delete_avatar(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Me>> {
    let old = repo::set_avatar(&state.db, user.id, None, None).await?;
    remove_prefix(&state, old).await;
    load_me(&state, &user).await
}

/// The database already points elsewhere, so a failed delete only leaves orphan files.
async fn remove_prefix(state: &AppState, prefix: Option<String>) {
    if let Some(prefix) = prefix
        && let Err(err) = state.store().delete_prefix(&prefix).await
    {
        tracing::warn!(%prefix, %err, "old avatar not removed");
    }
}

async fn get_settings(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Settings>> {
    Ok(Json(settings_repo::get(&state.db, user.id).await?))
}

async fn update_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<UpdateSettingsRequest>,
) -> ApiResult<Json<Settings>> {
    users::settings_edit(&req)?;
    Ok(Json(settings_repo::update(&state.db, user.id, &req).await?))
}

async fn onboarding_artists(State(state): State<AppState>, _user: AuthUser) -> ApiResult<Json<Vec<ArtistSummary>>> {
    let rows = repo::onboarding_artists(&state.db).await?;
    Ok(Json(rows.iter().map(|r| r.to_summary(state.urls())).collect()))
}

async fn set_taste(State(state): State<AppState>, user: AuthUser, Json(req): Json<TasteRequest>) -> ApiResult<Json<Me>> {
    let ids = users::taste_ids(&req.artist_ids)?;
    let existing = repo::count_artists(&state.db, &ids).await?;
    users::require_taste_count(usize::try_from(existing).unwrap_or(0))?;
    repo::set_taste(&state.db, user.id, &ids).await?;
    load_me(&state, &user).await
}

async fn skip_onboarding(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Me>> {
    repo::set_onboarded(&state.db, user.id).await?;
    load_me(&state, &user).await
}
