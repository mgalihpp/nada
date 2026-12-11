use api_types::{Role, UserId};
use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use nada_core::policy::Actor;
use nada_core::AppError;

use crate::error::ApiError;
use crate::state::AppState;

/// Add `user: AuthUser` to a handler to require login. Verifies the Bearer JWT, then loads the
/// user so deactivated accounts are rejected even with a valid token.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: UserId,
    pub role: Role,
    pub username: String,
}

impl AuthUser {
    pub fn actor(&self) -> Actor {
        Actor { id: self.id, role: self.role }
    }
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .ok_or(AppError::Unauthorized)?;
        let (id, _) = state.jwt.verify(token.trim()).ok_or(AppError::Unauthorized)?;
        let user = nada_db::auth::active_user(&state.db, id).await?.ok_or(AppError::Unauthorized)?;
        Ok(AuthUser { id, role: user.role(), username: user.username })
    }
}

/// Like `AuthUser` but optional: `None` for anonymous callers.
pub struct MaybeAuthUser(pub Option<AuthUser>);

impl FromRequestParts<AppState> for MaybeAuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        if parts.headers.get(AUTHORIZATION).is_none() {
            return Ok(MaybeAuthUser(None));
        }
        AuthUser::from_request_parts(parts, state).await.map(|u| MaybeAuthUser(Some(u)))
    }
}
