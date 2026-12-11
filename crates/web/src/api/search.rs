//! Search and recent searches. The backend for these is being built in parallel; shapes
//! follow `api-types` (`SearchResults`, `RecentSearch`, `RecentSearchInput`).

use api_types::{Ok, RecentSearch, RecentSearchId, RecentSearchInput, SearchQuery, SearchResults};

use super::{delete, get, post, ApiResult, Query};

pub async fn search(q: &SearchQuery) -> ApiResult<SearchResults> {
    let path = Query::new().push("q", &q.q).push("type", q.kind.as_str()).opt("cursor", q.cursor.as_ref()).finish("/search");
    get(&path).await
}

pub async fn recent() -> ApiResult<Vec<RecentSearch>> {
    get("/me/recent-searches").await
}

/// Records a query or a tapped result in the history.
pub async fn add_recent(input: &RecentSearchInput) -> ApiResult<RecentSearch> {
    post("/me/recent-searches", input).await
}

pub async fn clear_recent() -> ApiResult<Ok> {
    delete("/me/recent-searches").await
}

pub async fn delete_recent(id: RecentSearchId) -> ApiResult<Ok> {
    delete(&format!("/me/recent-searches/{id}")).await
}
