//! Play events, queue sync across devices, history and recommendations.

use api_types::{EventBatch, HistoryEntry, Page, PageQuery, PlayerStateDto, PlayerStateResponse, RecommendationQuery, TrackSummary};

use super::catalog::page_query;
use super::{get, send_unit, ApiResult, Body, Method, Query};

/// At most 50 events per request.
pub async fn post_events(batch: &EventBatch) -> ApiResult<()> {
    send_unit(Method::Post, "/events", Body::json(batch)).await
}

pub async fn queue() -> ApiResult<PlayerStateResponse> {
    get("/me/queue").await
}

/// `state.updated_at` must be the version last received from the server (`None` forces the
/// write). The answer is the state now stored: ours, or a newer one from another device.
pub async fn put_queue(state: &PlayerStateDto) -> ApiResult<PlayerStateResponse> {
    super::send(Method::Put, "/me/queue", Body::json(state)).await
}

pub async fn history(q: &PageQuery) -> ApiResult<Page<HistoryEntry>> {
    get(&page_query("/me/history", q)).await
}

/// Songs similar to `seed`, for autoplay when the queue ends.
pub async fn recommendations(q: &RecommendationQuery) -> ApiResult<Vec<TrackSummary>> {
    get(&Query::new().opt("limit", q.limit).opt("seed", q.seed).finish("/me/recommendations")).await
}
