//! Admin tools. Every handler starts with `require_admin`.

use api_types::*;
use axum::extract::{Path, State};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use nada_core::policy::require_admin;
use nada_core::{admin, AppError};
use nada_db::{admin as repo, auth as auth_repo};
use time::OffsetDateTime;

use crate::auth::{tokens, AuthUser};
use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/invites", post(create_invite).get(list_invites))
        .route("/admin/invites/{id}", delete(delete_invite))
        .route("/admin/tracks/{id}/hidden", patch(set_hidden))
        .route("/admin/users", get(list_users))
        .route("/admin/users/{id}/active", patch(set_active))
        .route("/admin/categories", post(create_category))
        .route("/admin/categories/{slug}", patch(update_category).delete(delete_category))
}

fn admin_only(user: &AuthUser) -> ApiResult<()> {
    Ok(require_admin(&user.actor())?)
}

async fn create_invite(State(state): State<AppState>, user: AuthUser, Json(req): Json<CreateInviteRequest>) -> ApiResult<Json<Invite>> {
    admin_only(&user)?;
    let days = admin::invite_days(req.days_valid)?;
    let code = tokens::invite_code();
    let expires = OffsetDateTime::now_utc() + time::Duration::days(i64::from(days));
    let row = auth_repo::insert_invite(&state.db, &tokens::sha256_hex(&code), Some(user.id), expires).await?;
    Ok(Json(Invite { id: InviteId(row.id), code: Some(code), created_at: row.created_at, expires_at: row.expires_at, used_by: None }))
}

async fn list_invites(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<Invite>>> {
    admin_only(&user)?;
    let rows = repo::list_invites(&state.db).await?;
    Ok(Json(rows.iter().map(|r| r.to_dto(state.urls())).collect()))
}

async fn delete_invite(State(state): State<AppState>, user: AuthUser, Path(id): Path<InviteId>) -> ApiResult<Json<Ok>> {
    admin_only(&user)?;
    if !repo::delete_invite(&state.db, id).await? {
        return Err(AppError::NotFound("Undangan").into());
    }
    Ok(Json(Ok::YES))
}

async fn set_hidden(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<TrackId>,
    Json(req): Json<HideTrackRequest>,
) -> ApiResult<Json<Ok>> {
    admin_only(&user)?;
    if !repo::set_track_hidden(&state.db, id, req.hidden).await? {
        return Err(AppError::NotFound("Lagu").into());
    }
    Ok(Json(Ok::YES))
}

async fn list_users(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<Vec<AdminUser>>> {
    admin_only(&user)?;
    let rows = repo::list_users(&state.db).await?;
    Ok(Json(rows.iter().map(|r| AdminUser { user: r.to_me(state.urls()), is_active: r.is_active }).collect()))
}

async fn set_active(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<UserId>,
    Json(req): Json<SetUserActiveRequest>,
) -> ApiResult<Json<Ok>> {
    admin_only(&user)?;
    admin::require_not_self(user.id, id)?;
    if !repo::set_active(&state.db, id, req.active).await? {
        return Err(AppError::NotFound("Pengguna").into());
    }
    if !req.active {
        // Reactivating later must not revive sessions issued before the ban.
        auth_repo::revoke_all_for_user(&state.db, id).await?;
    }
    Ok(Json(Ok::YES))
}

async fn create_category(State(state): State<AppState>, user: AuthUser, Json(req): Json<CategoryInput>) -> ApiResult<Json<Category>> {
    admin_only(&user)?;
    let input = admin::category_input(&req)?;
    if repo::slug_taken(&state.db, &input.slug, None).await? {
        return Err(AppError::field("slug", "Slug sudah dipakai").into());
    }
    Ok(Json(repo::insert_category(&state.db, &input).await?.to_dto(state.urls())))
}

async fn update_category(
    State(state): State<AppState>,
    user: AuthUser,
    Path(slug): Path<String>,
    Json(req): Json<CategoryInput>,
) -> ApiResult<Json<Category>> {
    admin_only(&user)?;
    let input = admin::category_input(&req)?;
    if repo::slug_taken(&state.db, &input.slug, Some(&slug)).await? {
        return Err(AppError::field("slug", "Slug sudah dipakai").into());
    }
    let row = repo::update_category(&state.db, &slug, &input).await?.ok_or(AppError::NotFound("Kategori"))?;
    Ok(Json(row.to_dto(state.urls())))
}

async fn delete_category(State(state): State<AppState>, user: AuthUser, Path(slug): Path<String>) -> ApiResult<Json<Ok>> {
    admin_only(&user)?;
    if !repo::delete_category(&state.db, &slug).await? {
        return Err(AppError::NotFound("Kategori").into());
    }
    Ok(Json(Ok::YES))
}
