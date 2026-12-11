//! `/tracks/*`: listing, detail, edit, playback URL, lyrics, waveform.

use api_types::{Lyrics, Ok, Page, Playback, TrackDetail, TrackId, TrackListQuery, TrackMetadataInput, TrackSummary, Waveform};

use super::{delete, get, patch, put_bytes, ApiResult, Query};

pub async fn list(q: &TrackListQuery) -> ApiResult<Page<TrackSummary>> {
    let path = Query::new()
        .opt("cursor", q.cursor.as_ref())
        .opt("limit", q.limit)
        .opt("category", q.category.as_ref())
        .opt("sort", q.sort.as_ref())
        .finish("/tracks");
    get(&path).await
}

pub async fn get_track(id: TrackId) -> ApiResult<TrackDetail> {
    get(&format!("/tracks/{id}")).await
}

/// Owner or admin only. Switching to public needs `rights_confirmed`.
pub async fn update(id: TrackId, input: &TrackMetadataInput) -> ApiResult<TrackDetail> {
    patch(&format!("/tracks/{id}"), input).await
}

pub async fn delete_track(id: TrackId) -> ApiResult<Ok> {
    delete(&format!("/tracks/{id}")).await
}

/// Signed audio URL, valid for about 10 minutes.
pub async fn playback(id: TrackId) -> ApiResult<Playback> {
    get(&format!("/tracks/{id}/playback")).await
}

pub async fn lyrics(id: TrackId) -> ApiResult<Lyrics> {
    get(&format!("/tracks/{id}/lyrics")).await
}

pub async fn waveform(id: TrackId) -> ApiResult<Waveform> {
    get(&format!("/tracks/{id}/waveform")).await
}

pub async fn put_cover(id: TrackId, bytes: Vec<u8>, mime: &str) -> ApiResult<TrackDetail> {
    put_bytes(&format!("/tracks/{id}/cover"), bytes, mime).await
}
