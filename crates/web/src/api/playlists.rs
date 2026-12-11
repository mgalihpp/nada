//! `/playlists/*`. Adding tracks reports which were already there.

use api_types::{
    AddTracksResponse, CreatePlaylistRequest, Ok, Playlist, PlaylistId, PlaylistTracksRequest, ReorderRequest, TrackId,
    UpdatePlaylistRequest,
};

use super::{delete, get, patch, post, put_bytes, send, ApiResult, Body, Method};

pub async fn create(req: &CreatePlaylistRequest) -> ApiResult<Playlist> {
    post("/playlists", req).await
}

pub async fn get_playlist(id: PlaylistId) -> ApiResult<Playlist> {
    get(&format!("/playlists/{id}")).await
}

pub async fn update(id: PlaylistId, req: &UpdatePlaylistRequest) -> ApiResult<Playlist> {
    patch(&format!("/playlists/{id}"), req).await
}

pub async fn delete_playlist(id: PlaylistId) -> ApiResult<Ok> {
    delete(&format!("/playlists/{id}")).await
}

pub async fn put_cover(id: PlaylistId, bytes: Vec<u8>, mime: &str) -> ApiResult<Playlist> {
    put_bytes(&format!("/playlists/{id}/cover"), bytes, mime).await
}

/// Appends tracks. Pass `positions` to put removed tracks back where they were (Undo).
pub async fn add_tracks(id: PlaylistId, track_ids: Vec<TrackId>, positions: Vec<f64>) -> ApiResult<AddTracksResponse> {
    post(&format!("/playlists/{id}/tracks"), &PlaylistTracksRequest { track_ids, positions }).await
}

/// DELETE with a JSON body listing the tracks to drop.
pub async fn remove_tracks(id: PlaylistId, track_ids: Vec<TrackId>) -> ApiResult<Playlist> {
    let body = Body::json(&PlaylistTracksRequest { track_ids, positions: Vec::new() });
    send(Method::Delete, &format!("/playlists/{id}/tracks"), body).await
}

/// Moves `track_id` right after `after` (first when `None`).
pub async fn reorder(id: PlaylistId, track_id: TrackId, after: Option<TrackId>) -> ApiResult<Playlist> {
    patch(&format!("/playlists/{id}/tracks/reorder"), &ReorderRequest { track_id, after }).await
}
