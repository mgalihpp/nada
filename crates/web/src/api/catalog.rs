//! Albums, artists, categories, Beranda and the weekly chart.

use api_types::{
    Album, AlbumId, Artist, ArtistId, Category, CategoryPage, ChartEntry, Home, Ok, Page, PageQuery, SetFeaturedAlbumRequest, TrackSummary,
};

use super::users::encode_segment;
use super::{delete, get, send, ApiResult, Body, Method, Query};

pub(crate) fn page_query(path: &str, q: &PageQuery) -> String {
    Query::new().opt("cursor", q.cursor.as_ref()).opt("limit", q.limit).finish(path)
}

pub async fn album(id: AlbumId) -> ApiResult<Album> {
    get(&format!("/albums/{id}")).await
}

pub async fn artist(id: ArtistId) -> ApiResult<Artist> {
    get(&format!("/artists/{id}")).await
}

pub async fn artist_tracks(id: ArtistId, q: &PageQuery) -> ApiResult<Page<TrackSummary>> {
    get(&page_query(&format!("/artists/{id}/tracks"), q)).await
}

/// Raw image bytes (JPEG, PNG or WebP); the server makes the sizes.
pub async fn put_artist_image(id: ArtistId, bytes: Vec<u8>, mime: &str) -> ApiResult<Ok> {
    super::put_bytes(&format!("/artists/{id}/image"), bytes, mime).await
}

pub async fn delete_artist_image(id: ArtistId) -> ApiResult<Ok> {
    send(Method::Delete, &format!("/artists/{id}/image"), Body::None).await
}

/// Sets the artist's "Pilihan artis"; `None` goes back to the newest album.
pub async fn set_featured_album(artist: ArtistId, album: Option<AlbumId>) -> ApiResult<Ok> {
    send(Method::Put, &format!("/artists/{artist}/featured"), Body::json(&SetFeaturedAlbumRequest { album_id: album })).await
}

pub async fn follow_artist(id: ArtistId) -> ApiResult<Ok> {
    send(Method::Put, &format!("/me/follows/artists/{id}"), Body::None).await
}

pub async fn unfollow_artist(id: ArtistId) -> ApiResult<Ok> {
    delete(&format!("/me/follows/artists/{id}")).await
}

pub async fn categories() -> ApiResult<Vec<Category>> {
    get("/categories").await
}

pub async fn category(slug: &str, q: &PageQuery) -> ApiResult<CategoryPage> {
    get(&page_query(&format!("/categories/{}/tracks", encode_segment(slug)), q)).await
}

/// Beranda shelves. Being built by the backend in parallel (SDD: GET /home).
pub async fn home() -> ApiResult<Home> {
    get("/home").await
}

/// Top tracks of the last 7 days (SDD: GET /charts/top).
pub async fn chart_top(limit: Option<u32>) -> ApiResult<Vec<ChartEntry>> {
    get(&Query::new().opt("limit", limit).finish("/charts/top")).await
}
