//! `/me`, `/me/settings`, avatar and onboarding.

use api_types::{ArtistSummary, Me, Settings, TasteRequest, UpdateMeRequest, UpdateSettingsRequest};

use super::{delete, get, patch, put, put_bytes, send, ApiResult, Body, Method};

pub async fn get_me() -> ApiResult<Me> {
    get("/me").await
}

pub async fn update_me(req: &UpdateMeRequest) -> ApiResult<Me> {
    patch("/me", req).await
}

/// Raw image bytes (JPEG, PNG or WebP); the server makes the sizes.
pub async fn put_avatar(bytes: Vec<u8>, mime: &str) -> ApiResult<Me> {
    put_bytes("/me/avatar", bytes, mime).await
}

pub async fn delete_avatar() -> ApiResult<Me> {
    delete("/me/avatar").await
}

pub async fn settings() -> ApiResult<Settings> {
    get("/me/settings").await
}

pub async fn update_settings(req: &UpdateSettingsRequest) -> ApiResult<Settings> {
    patch("/me/settings", req).await
}

/// Artists to pick from on M04 (onboarding).
pub async fn onboarding_artists() -> ApiResult<Vec<ArtistSummary>> {
    get("/onboarding/artists").await
}

pub async fn set_taste(req: &TasteRequest) -> ApiResult<Me> {
    put("/me/taste", req).await
}

/// "Lewati": marks onboarding done without picking artists.
pub async fn skip_onboarding() -> ApiResult<Me> {
    send(Method::Post, "/me/onboarded", Body::None).await
}
