mod common;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use common::TestApp;
use sqlx::PgPool;

const AUDIO: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

/// The signed path the API would hand out, without the public base URL.
fn signed_path(app: &TestApp, key: &str, exp: i64) -> String {
    let url = app.state.signer.sign(key, exp);
    url.strip_prefix(&app.state.config.public_base_url).unwrap().to_owned()
}

async fn get(app: &TestApp, path: &str, range: Option<&str>) -> common::Resp {
    let mut b = Request::builder().uri(path);
    if let Some(r) = range {
        b = b.header(header::RANGE, r);
    }
    app.call(b.body(Body::empty()).unwrap()).await
}

async fn app_with_audio(pool: PgPool) -> TestApp {
    let app = TestApp::new(pool).await;
    app.state.store().save("audio/t1/128.m4a", AUDIO).await.unwrap();
    app
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn serves_whole_file_with_immutable_cache(pool: PgPool) {
    let app = app_with_audio(pool).await;
    let res = get(&app, &signed_path(&app, "audio/t1/128.m4a", now() + 600), None).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, AUDIO);
    let cache = res.headers.get(header::CACHE_CONTROL).unwrap().to_str().unwrap();
    assert!(cache.contains("immutable") && cache.contains("max-age=31536000"), "{cache}");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn range_gives_206_with_the_slice(pool: PgPool) {
    let app = app_with_audio(pool).await;
    let res = get(&app, &signed_path(&app, "audio/t1/128.m4a", now() + 600), Some("bytes=10-19")).await;
    assert_eq!(res.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(res.body, &AUDIO[10..20]);
    assert_eq!(res.headers.get(header::CONTENT_RANGE).unwrap(), &format!("bytes 10-19/{}", AUDIO.len()));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn unsatisfiable_range_is_416(pool: PgPool) {
    let app = app_with_audio(pool).await;
    let res = get(&app, &signed_path(&app, "audio/t1/128.m4a", now() + 600), Some("bytes=1000-2000")).await;
    assert_eq!(res.status, StatusCode::RANGE_NOT_SATISFIABLE);
    assert!(res.headers.get(header::CACHE_CONTROL).is_none());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn bad_missing_or_expired_signature_is_403(pool: PgPool) {
    let app = app_with_audio(pool).await;
    let good = signed_path(&app, "audio/t1/128.m4a", now() + 600);
    let tampered = good.replace("sig=", "sig=00");
    let other_key = good.replace("audio/t1/128.m4a", "audio/t1/256.m4a");
    let expired = signed_path(&app, "audio/t1/128.m4a", now() - 1);
    for path in [tampered.as_str(), other_key.as_str(), expired.as_str(), "/media/audio/t1/128.m4a"] {
        let res = get(&app, path, None).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(res.json()["error"]["code"], "forbidden");
    }
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn traversal_is_rejected_even_when_signed(pool: PgPool) {
    let app = app_with_audio(pool).await;
    let parent = app.state.storage.root().parent().unwrap().to_path_buf();
    let secret = parent.join(format!("nada-secret-{}.txt", uuid::Uuid::now_v7()));
    std::fs::write(&secret, b"rahasia").unwrap();
    let name = secret.file_name().unwrap().to_str().unwrap();
    let key = format!("../{name}");
    let exp = now() + 600;
    let sig = app.state.signer.sign(&key, exp).rsplit_once("sig=").unwrap().1.to_owned();
    let res = get(&app, &format!("/media/..%2F{name}?exp={exp}&sig={sig}"), None).await;
    std::fs::remove_file(&secret).unwrap();
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert!(!res.body.windows(7).any(|w| w == b"rahasia"));
}
