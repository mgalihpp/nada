//! `/auth/*`. Bad credentials come back as `ApiError` with code `invalid_credentials`.

use api_types::{
    AuthConfig, AuthResponse, ChangePasswordRequest, ForgotPasswordRequest, LoginRequest, Ok, RegisterRequest,
    ResetPasswordRequest,
};

use super::{get, post, send_unit, set_access_token, ApiResult, Body, Method};

pub async fn config() -> ApiResult<AuthConfig> {
    get("/auth/config").await
}

pub async fn login(req: &LoginRequest) -> ApiResult<AuthResponse> {
    let auth: AuthResponse = post("/auth/login", req).await?;
    set_access_token(Some(auth.access_token.clone()));
    Result::Ok(auth)
}

pub async fn register(req: &RegisterRequest) -> ApiResult<AuthResponse> {
    let auth: AuthResponse = post("/auth/register", req).await?;
    set_access_token(Some(auth.access_token.clone()));
    Result::Ok(auth)
}

/// Single-flight refresh through the refresh cookie.
pub async fn refresh() -> ApiResult<AuthResponse> {
    super::refresh().await
}

/// Revokes the refresh token family. The access token is dropped even if the call fails.
pub async fn logout() -> ApiResult<()> {
    let result = send_unit(Method::Post, "/auth/logout", Body::None).await;
    set_access_token(None);
    result
}

pub async fn forgot_password(req: &ForgotPasswordRequest) -> ApiResult<Ok> {
    post("/auth/forgot-password", req).await
}

pub async fn reset_password(req: &ResetPasswordRequest) -> ApiResult<Ok> {
    post("/auth/reset-password", req).await
}

pub async fn change_password(req: &ChangePasswordRequest) -> ApiResult<Ok> {
    post("/auth/password", req).await
}

/// `ok` is false when the invite code is unknown, used or expired.
pub async fn check_invite(code: &str) -> ApiResult<Ok> {
    post("/auth/invites/check", &serde_json::json!({ "code": code })).await
}
