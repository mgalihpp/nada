//! Typed client for the Nada HTTP API. Every function returns `api-types` values.
//!
//! The access token lives in memory only. A 401 triggers one single-flight refresh through the
//! refresh cookie, then one retry; if that fails the session ends and the app goes to login.

mod client;
mod error;
mod query;

pub mod admin;
pub mod auth;
pub mod catalog;
pub mod library;
pub mod me;
pub mod player;
pub mod playlists;
pub mod search;
pub mod tracks;
pub mod uploads;
pub mod users;

pub use client::{access_token, refresh, set_access_token, set_session_listener, SessionEvent};
pub use error::ApiError;
pub use query::Query;

pub(crate) use client::{delete, get, patch, post, put, put_bytes, send, send_unit, Body, Method};

pub type ApiResult<T> = Result<T, ApiError>;

/// What the client does after a response, decided without I/O so it can be tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// Hand the response to the caller (success or a normal error).
    Accept,
    /// Refresh the access token once, then repeat the request.
    RefreshAndRetry,
    /// The refresh did not help: the session is over.
    EndSession,
}

/// Auth endpoints answer 401 for bad credentials; those go back to the form, never to refresh.
pub fn after_status(status: u16, path: &str, retried: bool) -> After {
    if status != 401 || path.starts_with("/auth/") {
        return After::Accept;
    }
    if retried { After::EndSession } else { After::RefreshAndRetry }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unauthorized_refreshes_once_then_ends_the_session() {
        assert_eq!(after_status(401, "/me", false), After::RefreshAndRetry);
        assert_eq!(after_status(401, "/me", true), After::EndSession);
    }

    #[test]
    fn auth_endpoints_and_other_statuses_are_returned_as_is() {
        assert_eq!(after_status(401, "/auth/login", false), After::Accept);
        assert_eq!(after_status(401, "/auth/refresh", false), After::Accept);
        assert_eq!(after_status(404, "/home", false), After::Accept);
        assert_eq!(after_status(502, "/search", true), After::Accept);
        assert_eq!(after_status(200, "/me", false), After::Accept);
    }
}
