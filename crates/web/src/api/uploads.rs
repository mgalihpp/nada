//! Upload sessions. The file itself goes through `platform::upload::put_file` (XHR with
//! progress and cancel); everything else is here.

use api_types::{CreateUploadRequest, Ok, Page, PageQuery, TrackMetadataInput, UploadId, UploadSession, UploadStatus};

use super::catalog::page_query;
use super::{delete, get, post, put_bytes, send, ApiResult, Body, Method};

pub async fn create(req: &CreateUploadRequest) -> ApiResult<UploadSession> {
    post("/uploads", req).await
}

pub async fn status(id: UploadId) -> ApiResult<UploadStatus> {
    get(&format!("/uploads/{id}")).await
}

pub async fn cancel(id: UploadId) -> ApiResult<Ok> {
    delete(&format!("/uploads/{id}")).await
}

/// Path for the raw file PUT, used by the XHR uploader.
pub fn file_url(id: UploadId) -> String {
    format!("{}/uploads/{id}/file", api_types::API_PREFIX)
}

pub async fn put_cover(id: UploadId, bytes: Vec<u8>, mime: &str) -> ApiResult<UploadStatus> {
    put_bytes(&format!("/uploads/{id}/cover"), bytes, mime).await
}

/// Saves the metadata and queues processing.
pub async fn complete(id: UploadId, input: &TrackMetadataInput) -> ApiResult<UploadStatus> {
    post(&format!("/uploads/{id}/complete"), input).await
}

/// Re-runs processing of a failed upload without sending the file again.
pub async fn retry(id: UploadId) -> ApiResult<UploadStatus> {
    send(Method::Post, &format!("/uploads/{id}/retry"), Body::None).await
}

pub async fn mine(q: &PageQuery) -> ApiResult<Page<UploadStatus>> {
    get(&page_query("/me/uploads", q)).await
}
