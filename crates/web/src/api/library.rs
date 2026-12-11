//! Likes and the Koleksi list.

use api_types::{Library, LibraryKind, LibraryQuery, Ok, Page, PageQuery, TrackId, TrackSummary};

use super::catalog::page_query;
use super::{delete, get, send, ApiResult, Body, Method, Query};

pub async fn likes(q: &PageQuery) -> ApiResult<Page<TrackSummary>> {
    get(&page_query("/me/likes", q)).await
}

pub async fn like(id: TrackId) -> ApiResult<Ok> {
    send(Method::Put, &format!("/me/likes/{id}"), Body::None).await
}

pub async fn unlike(id: TrackId) -> ApiResult<Ok> {
    delete(&format!("/me/likes/{id}")).await
}

pub async fn set_liked(id: TrackId, liked: bool) -> ApiResult<Ok> {
    if liked { like(id).await } else { unlike(id).await }
}

pub async fn library(q: &LibraryQuery) -> ApiResult<Library> {
    let path = Query::new()
        .push("type", q.filter.as_str())
        .push("sort", q.sort.as_str())
        .opt("q", q.q.as_ref())
        .finish("/me/library");
    get(&path).await
}

/// Saves a playlist or album to Koleksi. `id` is the playlist or album id.
pub async fn save(kind: LibraryKind, id: impl std::fmt::Display) -> ApiResult<Ok> {
    send(Method::Put, &format!("/me/library/{}/{id}", kind.as_str()), Body::None).await
}

pub async fn unsave(kind: LibraryKind, id: impl std::fmt::Display) -> ApiResult<Ok> {
    delete(&format!("/me/library/{}/{id}", kind.as_str())).await
}
