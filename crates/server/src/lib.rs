//! Nada HTTP API: router, auth extractor, thin handlers. Exposed as a library so integration
//! tests can drive the real router with `tower::ServiceExt::oneshot`.
#![forbid(unsafe_code)]

pub mod auth;
pub mod colors;
pub mod config;
pub mod error;
pub mod openapi;
pub mod routes;
pub mod state;

pub use config::Config;
pub use error::{ApiError, ApiResult};
pub use state::AppState;

/// Builds the full application router for a given state.
pub fn app(state: AppState) -> axum::Router {
    routes::router(state)
}
