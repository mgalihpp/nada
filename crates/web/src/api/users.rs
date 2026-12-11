//! `/users/{username}` profiles and follows.

use api_types::{Ok, UserProfile, UserRef};

use super::{delete, get, send, ApiResult, Body, Method, Query};

fn base(username: &str) -> String {
    Query::new().finish(&format!("/users/{}", encode_segment(username)))
}

pub async fn profile(username: &str) -> ApiResult<UserProfile> {
    get(&base(username)).await
}

pub async fn follow(username: &str) -> ApiResult<Ok> {
    send(Method::Put, &format!("{}/follow", base(username)), Body::None).await
}

pub async fn unfollow(username: &str) -> ApiResult<Ok> {
    delete(&format!("{}/follow", base(username))).await
}

pub async fn followers(username: &str) -> ApiResult<Vec<UserRef>> {
    get(&format!("{}/followers", base(username))).await
}

pub async fn following(username: &str) -> ApiResult<Vec<UserRef>> {
    get(&format!("{}/following", base(username))).await
}

/// Usernames are validated server-side, but a path segment must never carry `/` or `?`.
pub(crate) fn encode_segment(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
