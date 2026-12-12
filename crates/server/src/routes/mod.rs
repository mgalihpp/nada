//! Router assembly. Each domain module owns its paths and exposes `router()`.

mod admin;
mod auth;
mod catalog;
mod events;
mod health;
mod home;
mod library;
mod me;
mod media;
mod player;
mod playlists;
mod search;
mod tracks;
mod uploads;
mod users;

use std::time::Duration;

use axum::http::{header, HeaderName, HeaderValue, Method};
use axum::Router;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .merge(auth::router(&state))
        .merge(me::router())
        .merge(users::router())
        .merge(admin::router())
        .merge(tracks::router())
        .merge(catalog::router())
        .merge(playlists::router())
        .merge(library::router())
        .merge(search::router())
        .merge(home::router())
        .merge(events::router())
        .merge(player::router())
        .layer(CompressionLayer::new())
        .layer(TimeoutLayer::with_status_code(axum::http::StatusCode::REQUEST_TIMEOUT, Duration::from_secs(30)))
        // Streamed uploads on slow links outlive any fixed request timeout.
        .merge(uploads::router());

    let request_id = HeaderName::from_static("x-request-id");
    let mut app = Router::new()
        .nest(api_types::API_PREFIX, api)
        .merge(media::router())
        .merge(health::router())
        .merge(crate::openapi::router())
        .with_state(state.clone());

    if let Some(dist) = &state.config.web_dist {
        let index = dist.join("index.html");
        app = app.fallback_service(ServeDir::new(dist).fallback(ServeFile::new(index)));
    }

    app.layer(cors(&state))
        .layer(SetResponseHeaderLayer::overriding(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")))
        .layer(SetResponseHeaderLayer::overriding(header::REFERRER_POLICY, HeaderValue::from_static("same-origin")))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'wasm-unsafe-eval' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; \
                 img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; font-src 'self'; \
                 worker-src 'self'; manifest-src 'self'; frame-ancestors 'none'",
            ),
        ))
        .layer(PropagateRequestIdLayer::new(request_id.clone()))
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::new(request_id, MakeRequestUuid))
}

fn cors(state: &AppState) -> CorsLayer {
    let origins: Vec<HeaderValue> = state.config.cors_origins.iter().filter_map(|o| o.parse().ok()).collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_credentials(true)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, HeaderName::from_static(api_types::CSRF_HEADER)])
        .max_age(Duration::from_secs(600))
}
