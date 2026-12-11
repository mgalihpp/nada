//! `/admin/*`. Every call answers 403 for non-admins.

use api_types::{
    AdminUser, Category, CategoryInput, CreateInviteRequest, HideTrackRequest, Invite, InviteId, Ok, SetUserActiveRequest,
    TrackId, UserId,
};

use super::users::encode_segment;
use super::{delete, get, patch, post, ApiResult};

pub async fn create_invite(req: &CreateInviteRequest) -> ApiResult<Invite> {
    post("/admin/invites", req).await
}

pub async fn invites() -> ApiResult<Vec<Invite>> {
    get("/admin/invites").await
}

pub async fn delete_invite(id: InviteId) -> ApiResult<Ok> {
    delete(&format!("/admin/invites/{id}")).await
}

pub async fn set_track_hidden(id: TrackId, hidden: bool) -> ApiResult<Ok> {
    patch(&format!("/admin/tracks/{id}/hidden"), &HideTrackRequest { hidden }).await
}

pub async fn users() -> ApiResult<Vec<AdminUser>> {
    get("/admin/users").await
}

pub async fn set_user_active(id: UserId, active: bool) -> ApiResult<Ok> {
    patch(&format!("/admin/users/{id}/active"), &SetUserActiveRequest { active }).await
}

pub async fn create_category(req: &CategoryInput) -> ApiResult<Category> {
    post("/admin/categories", req).await
}

pub async fn update_category(slug: &str, req: &CategoryInput) -> ApiResult<Category> {
    patch(&format!("/admin/categories/{}", encode_segment(slug)), req).await
}

pub async fn delete_category(slug: &str) -> ApiResult<Ok> {
    delete(&format!("/admin/categories/{}", encode_segment(slug))).await
}
