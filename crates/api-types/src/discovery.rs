//! Query types for discovery endpoints (recommendations, listening history).

use serde::{Deserialize, Serialize};

use crate::TrackId;

/// `GET /me/recommendations`. `seed` biases picks toward that track's artist and category
/// (autoplay after the queue ends); the seed itself is never returned.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecommendationQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<TrackId>,
}
