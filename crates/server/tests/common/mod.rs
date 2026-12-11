//! Integration test harness: the real router over a fresh database per test.
#![allow(dead_code)]

use api_types::{AuthResponse, Me};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use server::{AppState, Config};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct TestApp {
    pub app: Router,
    pub state: AppState,
    _media: tempfile::TempDir,
}

pub struct Resp {
    pub status: StatusCode,
    pub headers: axum::http::HeaderMap,
    pub body: Vec<u8>,
}

impl Resp {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    pub fn parse<T: serde::de::DeserializeOwned>(&self) -> T {
        serde_json::from_slice(&self.body).unwrap_or_else(|e| panic!("bad body ({e}): {}", String::from_utf8_lossy(&self.body)))
    }
}

pub fn test_config(media_dir: &std::path::Path) -> Config {
    Config {
        database_url: String::new(),
        jwt_secret: "test-jwt-secret-test-jwt-secret-0123".into(),
        media_signing_key: "test-media-key-test-media-key-012345".into(),
        access_token_minutes: 15,
        refresh_token_days: 30,
        media_dir: media_dir.to_path_buf(),
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        cors_origins: vec!["http://localhost:8080".into()],
        public_base_url: "http://localhost:3000".into(),
        upload_max_bytes: 100 * 1024 * 1024,
        worker_enabled: false,
        worker_concurrency: 1,
        invite_only: false,
        ffmpeg: "ffmpeg".into(),
        ffprobe: "ffprobe".into(),
        web_dist: None,
        cookie_secure: false,
        rate_limit: false,
    }
}

impl TestApp {
    pub async fn new(pool: PgPool) -> Self {
        Self::with(pool, |_| {}).await
    }

    pub async fn with(pool: PgPool, tweak: impl FnOnce(&mut Config)) -> Self {
        let media = tempfile::tempdir().unwrap();
        let mut config = test_config(media.path());
        tweak(&mut config);
        let state = AppState::new(config, pool).unwrap();
        Self { app: server::app(state.clone()), state, _media: media }
    }

    pub async fn call(&self, req: Request<Body>) -> Resp {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let body = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        Resp { status, headers, body }
    }

    /// JSON request. `path` is relative to `/api/v1` unless it starts with `/media` or `/healthz`.
    pub async fn req(&self, method: Method, path: &str, token: Option<&str>, body: Option<Value>) -> Resp {
        let uri = if path.starts_with("/media") || path.starts_with("/healthz") { path.to_owned() } else { format!("/api/v1{path}") };
        let mut b = Request::builder().method(method).uri(uri);
        if let Some(t) = token {
            b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let req = match body {
            Some(v) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap(),
            None => b.body(Body::empty()).unwrap(),
        };
        self.call(req).await
    }

    pub async fn get(&self, path: &str, token: &str) -> Resp {
        self.req(Method::GET, path, Some(token), None).await
    }

    pub async fn register(&self, username: &str) -> (String, Me) {
        let res = self
            .req(
                Method::POST,
                "/auth/register",
                None,
                Some(serde_json::json!({
                    "email": format!("{username}@nada.test"),
                    "username": username,
                    "password": "senja-di-braga-77",
                })),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "register failed: {}", String::from_utf8_lossy(&res.body));
        let auth: AuthResponse = res.parse();
        (auth.access_token, auth.user)
    }

    pub async fn make_admin(&self, user: &Me) {
        sqlx::query("UPDATE users SET role = 'admin' WHERE id = $1").bind(user.id.0).execute(&self.state.db).await.unwrap();
    }
}
