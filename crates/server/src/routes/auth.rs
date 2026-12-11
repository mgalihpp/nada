//! Register, login, refresh rotation, logout, invites, password reset and change.

use std::sync::Arc;
use std::time::Duration;

use api_types::validate as v;
use api_types::*;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use nada_core::{normalize, AppError};
use nada_db::auth as repo;
use time::OffsetDateTime;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::PeerIpKeyExtractor;
use tower_governor::GovernorLayer;
use uuid::Uuid;

use crate::auth::{password, tokens, AuthUser};
use crate::error::ApiResult;
use crate::state::AppState;

pub const REFRESH_COOKIE: &str = "nada_refresh";
const COOKIE_PATH: &str = "/api/v1/auth";

/// One token replenished every `period`, bursting to `burst`, keyed by peer IP.
macro_rules! limit {
    ($period:expr, $burst:expr) => {{
        let config = GovernorConfigBuilder::default()
            .key_extractor(PeerIpKeyExtractor)
            .period($period)
            .burst_size($burst)
            .finish()
            .expect("valid governor config");
        GovernorLayer::new(Arc::new(config))
    }};
}

pub fn router(state: &AppState) -> Router<AppState> {
    let mut login = Router::new().route("/auth/login", post(login));
    let mut register = Router::new().route("/auth/register", post(register));
    let mut forgot = Router::new().route("/auth/forgot-password", post(forgot_password));
    if state.config.rate_limit {
        login = login.layer(limit!(Duration::from_secs(12), 5));
        register = register.layer(limit!(Duration::from_secs(1200), 3));
        forgot = forgot.layer(limit!(Duration::from_secs(600), 3));
    }
    Router::new()
        .merge(login)
        .merge(register)
        .merge(forgot)
        .route("/auth/config", get(config))
        .route("/auth/refresh", post(refresh))
        .route("/auth/logout", post(logout))
        .route("/auth/reset-password", post(reset_password))
        .route("/auth/password", post(change_password))
        .route("/auth/invites/check", post(check_invite))
}


async fn config(State(state): State<AppState>) -> Json<AuthConfig> {
    Json(AuthConfig { invite_only: state.config.invite_only })
}

#[derive(serde::Deserialize)]
struct InviteCheck {
    code: String,
}

async fn check_invite(State(state): State<AppState>, Json(body): Json<InviteCheck>) -> ApiResult<Json<Ok>> {
    let ok = repo::invite_is_valid(&state.db, &tokens::sha256_hex(&body.code)).await?;
    Ok(Json(Ok { ok }))
}

async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<RegisterRequest>,
) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    let username = req.username.trim().to_lowercase();
    let display_name = normalize::non_empty(req.display_name.as_deref()).unwrap_or_else(|| username.clone());
    let mut errors = v::collect([
        v::email(req.email.trim()),
        v::username(&username),
        v::password(&req.password),
        v::optional_text("display_name", &display_name, v::DISPLAY_NAME_MAX),
    ]);
    let invite_hash = req.invite_code.as_deref().map(str::trim).filter(|c| !c.is_empty()).map(tokens::sha256_hex);
    if state.config.invite_only && invite_hash.is_none() {
        errors.push(FieldError::new("invite_code", "Kode undangan wajib diisi"));
    }
    AppError::check(errors)?;

    let (email_taken, username_taken) = repo::email_or_username_taken(&state.db, &req.email, &username).await?;
    AppError::check(v::collect([
        email_taken.then(|| FieldError::new("email", "Email ini sudah terdaftar")),
        username_taken.then(|| FieldError::new("username", "Username sudah dipakai")),
    ]))?;

    let hash = password::hash(req.password.clone()).await?;
    let mut tx = state.db.begin().await?;
    let user = repo::create_user(
        &mut tx,
        repo::NewUser { email: &req.email, username: &username, display_name: &display_name, password_hash: &hash, role: Role::User },
    )
    .await?;
    if state.config.invite_only {
        let claimed = repo::claim_invite(&mut tx, invite_hash.as_deref().unwrap_or_default(), UserId(user.id)).await?;
        if !claimed {
            return Err(AppError::field("invite_code", "Kode undangan tidak berlaku atau sudah dipakai").into());
        }
    }
    tx.commit().await?;
    tracing::info!(user = %user.id, "user registered");
    issue_session(&state, &headers, jar, &user, Uuid::now_v7()).await
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(req): Json<LoginRequest>,
) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    let user = repo::find_by_login(&state.db, &req.login).await?;
    let ok = password::verify(req.password, user.as_ref().map(|u| u.password_hash.clone())).await;
    let user = user.filter(|_| ok).ok_or(AppError::InvalidCredentials)?;
    issue_session(&state, &headers, jar, &user, Uuid::now_v7()).await
}

async fn issue_session(
    state: &AppState,
    headers: &HeaderMap,
    jar: CookieJar,
    user: &repo::UserRow,
    family: Uuid,
) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    let refresh = tokens::random_token();
    let expires = OffsetDateTime::now_utc() + time::Duration::days(state.config.refresh_token_days);
    let agent = headers.get(axum::http::header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|s| &s[..s.len().min(200)]);
    repo::insert_refresh(&state.db, UserId(user.id), &tokens::sha256_hex_exact(&refresh), family, expires, agent).await?;
    let access_token = state.jwt.issue(UserId(user.id), user.role());
    let cookie = refresh_cookie(state, refresh, time::Duration::days(state.config.refresh_token_days));
    Ok((
        jar.add(cookie),
        Json(AuthResponse { access_token, expires_in_secs: state.jwt.ttl_secs(), user: user.to_me(state.urls()) }),
    ))
}

fn refresh_cookie(state: &AppState, value: String, max_age: time::Duration) -> Cookie<'static> {
    Cookie::build((REFRESH_COOKIE, value))
        .path(COOKIE_PATH)
        .http_only(true)
        .secure(state.config.cookie_secure)
        .same_site(SameSite::Lax)
        .max_age(max_age)
        .build()
}

/// `/auth/refresh` and `/auth/logout` only accept the CSRF header and an allowed (or absent) Origin.
fn check_csrf(state: &AppState, headers: &HeaderMap) -> Result<(), AppError> {
    let has_header = headers.get(CSRF_HEADER).and_then(|v| v.to_str().ok()) == Some(CSRF_VALUE);
    let origin_ok = match headers.get(axum::http::header::ORIGIN).and_then(|v| v.to_str().ok()) {
        None => true,
        Some(origin) => {
            state.config.cors_origins.iter().any(|o| o == origin)
                || state.config.public_base_url.trim_end_matches('/') == origin
                || headers
                    .get(axum::http::header::HOST)
                    .and_then(|h| h.to_str().ok())
                    .is_some_and(|host| origin.ends_with(&format!("://{host}")))
        }
    };
    if has_header && origin_ok { Ok(()) } else { Err(AppError::Forbidden("Permintaan ditolak")) }
}

async fn refresh(State(state): State<AppState>, headers: HeaderMap, jar: CookieJar) -> ApiResult<(CookieJar, Json<AuthResponse>)> {
    check_csrf(&state, &headers)?;
    let raw = jar.get(REFRESH_COOKIE).map(|c| c.value().to_owned()).ok_or(AppError::Unauthorized)?;
    let row = repo::find_refresh(&state.db, &tokens::sha256_hex_exact(&raw)).await?.ok_or(AppError::Unauthorized)?;
    if row.revoked_at.is_some() {
        // A revoked token came back: assume theft and end the whole session family.
        tracing::warn!(family = %row.family_id, "refresh token reuse detected");
        repo::revoke_family(&state.db, row.family_id).await?;
        return Err(AppError::Unauthorized.into());
    }
    if row.expires_at < OffsetDateTime::now_utc() || !repo::revoke_refresh(&state.db, row.id).await? {
        return Err(AppError::Unauthorized.into());
    }
    let user = repo::active_user(&state.db, UserId(row.user_id)).await?.ok_or(AppError::Unauthorized)?;
    issue_session(&state, &headers, jar, &user, row.family_id).await
}

async fn logout(State(state): State<AppState>, headers: HeaderMap, jar: CookieJar) -> ApiResult<(CookieJar, StatusCode)> {
    check_csrf(&state, &headers)?;
    if let Some(raw) = jar.get(REFRESH_COOKIE).map(|c| c.value().to_owned()) {
        if let Some(row) = repo::find_refresh(&state.db, &tokens::sha256_hex_exact(&raw)).await? {
            repo::revoke_family(&state.db, row.family_id).await?;
        }
    }
    let removal = refresh_cookie(&state, String::new(), time::Duration::ZERO);
    Ok((jar.remove(removal), StatusCode::NO_CONTENT))
}

/// No email service runs locally, so the reset link goes to the server log (a local outbox).
async fn forgot_password(State(state): State<AppState>, Json(req): Json<ForgotPasswordRequest>) -> ApiResult<Json<Ok>> {
    if let Some(user) = repo::find_by_login(&state.db, &req.email).await? {
        let token = tokens::random_token();
        let expires = OffsetDateTime::now_utc() + time::Duration::hours(1);
        repo::insert_reset(&state.db, UserId(user.id), &tokens::sha256_hex_exact(&token), expires).await?;
        let link = format!("{}/reset?token={token}", state.config.cors_origins.first().cloned().unwrap_or_default());
        tracing::info!(target: "nada::outbox", to = %user.email, %link, "password reset link");
    }
    Ok(Json(Ok::YES))
}

async fn reset_password(State(state): State<AppState>, Json(req): Json<ResetPasswordRequest>) -> ApiResult<Json<Ok>> {
    AppError::check(v::collect([v::password(&req.password)]))?;
    let user = repo::consume_reset(&state.db, &tokens::sha256_hex_exact(&req.token))
        .await?
        .ok_or_else(|| AppError::bad_request("invalid_token", "Link sudah kedaluwarsa, minta link baru"))?;
    repo::set_password(&state.db, user, &password::hash(req.password).await?).await?;
    repo::revoke_all_for_user(&state.db, user).await?;
    Ok(Json(Ok::YES))
}

async fn change_password(State(state): State<AppState>, user: AuthUser, Json(req): Json<ChangePasswordRequest>) -> ApiResult<Json<Ok>> {
    AppError::check(v::collect([v::password(&req.new_password).map(|mut e| {
        e.field = "new_password".into();
        e
    })]))?;
    let row = repo::active_user(&state.db, user.id).await?.ok_or(AppError::Unauthorized)?;
    if !password::verify(req.current_password, Some(row.password_hash)).await {
        return Err(AppError::field("current_password", "Kata sandi sekarang salah").into());
    }
    repo::set_password(&state.db, user.id, &password::hash(req.new_password).await?).await?;
    Ok(Json(Ok::YES))
}
