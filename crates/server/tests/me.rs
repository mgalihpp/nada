mod common;

use api_types::{ArtistSummary, Me, Settings};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::TestApp;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

async fn artist(app: &TestApp, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO artists (id, name, name_normalized, slug) VALUES ($1, $2, lower($2), lower($2)) RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(name)
    .fetch_one(&app.state.db)
    .await
    .unwrap()
}

async fn track(app: &TestApp, owner: &Me, artist: Uuid, visibility: &str) {
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms)
         VALUES ($1, 'Lagu', $2, $3, 'ready', $4, $4 = 'public', 200000)",
    )
    .bind(Uuid::now_v7())
    .bind(artist)
    .bind(owner.id.0)
    .bind(visibility)
    .execute(&app.state.db)
    .await
    .unwrap();
}

fn png(dir: &std::path::Path) -> Vec<u8> {
    let out = dir.join("avatar.png");
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0xcc6633:s=128x128", "-frames:v", "1"])
        .arg(&out)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    std::fs::read(out).unwrap()
}

async fn put_raw(app: &TestApp, path: &str, token: Option<&str>, body: Vec<u8>) -> common::Resp {
    let mut b = Request::builder().method(Method::PUT).uri(format!("/api/v1{path}"));
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    app.call(b.body(Body::from(body)).unwrap()).await
}

fn error_fields(res: &common::Resp) -> Vec<String> {
    let body = res.json();
    let fields = body["error"]["fields"].as_array().cloned().unwrap_or_default();
    fields.iter().filter_map(|f| f["field"].as_str().map(str::to_owned)).collect()
}

async fn avatar_key(app: &TestApp, me: &Me) -> Option<String> {
    sqlx::query_scalar("SELECT avatar_key FROM users WHERE id = $1").bind(me.id.0).fetch_one(&app.state.db).await.unwrap()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn get_me_needs_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    assert_eq!(app.req(Method::GET, "/me", None, None).await.status, StatusCode::UNAUTHORIZED);
    let got: Me = app.get("/me", &token).await.parse();
    assert_eq!(got, me);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn patch_me_updates_profile(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let res = app
        .req(Method::PATCH, "/me", Some(&token), Some(json!({"display_name": " Ayu  Lestari ", "username": "Ayu.L", "bio": "Suka senja"})))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let me: Me = res.parse();
    assert_eq!((me.display_name.as_str(), me.username.as_str(), me.bio.as_deref()), ("Ayu Lestari", "ayu.l", Some("Suka senja")));

    let cleared: Me = app.req(Method::PATCH, "/me", Some(&token), Some(json!({"bio": ""}))).await.parse();
    assert_eq!((cleared.bio, cleared.username.as_str()), (None, "ayu.l"));
    let same: Me = app.req(Method::PATCH, "/me", Some(&token), Some(json!({"username": "ayu.l"}))).await.parse();
    assert_eq!(same.username, "ayu.l");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn patch_me_rejects_bad_fields_and_taken_username(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    app.register("bima").await;
    assert_eq!(app.req(Method::PATCH, "/me", None, Some(json!({"bio": "x"}))).await.status, StatusCode::UNAUTHORIZED);

    let res = app
        .req(Method::PATCH, "/me", Some(&token), Some(json!({"display_name": "  ", "username": "a!", "bio": "x".repeat(301)})))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_fields(&res), ["display_name", "username", "bio"], "{}", res.json());

    let res = app.req(Method::PATCH, "/me", Some(&token), Some(json!({"username": "bima"}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_fields(&res), ["username"]);
    let me: Me = app.get("/me", &token).await.parse();
    assert_eq!(me.username, "ayu");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn avatar_replaces_and_deletes_files(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let dir = tempfile::tempdir().unwrap();
    let image = png(dir.path());

    assert_eq!(put_raw(&app, "/me/avatar", None, image.clone()).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(put_raw(&app, "/me/avatar", Some(&token), b"bukan gambar".to_vec()).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(put_raw(&app, "/me/avatar", Some(&token), Vec::new()).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    let first: Me = put_raw(&app, "/me/avatar", Some(&token), image.clone()).await.parse();
    assert!(first.avatar_url.is_some());
    let old = avatar_key(&app, &me).await.unwrap();
    assert!(old.starts_with(&format!("covers/avatars/{}/", me.id)), "{old}");
    assert!(app.state.store().open(&format!("{old}/300.jpg")).await.is_ok());

    put_raw(&app, "/me/avatar", Some(&token), image).await;
    let new = avatar_key(&app, &me).await.unwrap();
    assert_ne!(new, old);
    assert!(app.state.store().open(&format!("{old}/300.jpg")).await.is_err());
    assert!(app.state.store().open(&format!("{new}/64.jpg")).await.is_ok());

    assert_eq!(app.req(Method::DELETE, "/me/avatar", None, None).await.status, StatusCode::UNAUTHORIZED);
    let cleared: Me = app.req(Method::DELETE, "/me/avatar", Some(&token), None).await.parse();
    assert_eq!(cleared.avatar_url, None);
    assert_eq!(avatar_key(&app, &me).await, None);
    assert!(app.state.store().open(&format!("{new}/64.jpg")).await.is_err());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn settings_read_and_update(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    assert_eq!(app.req(Method::GET, "/me/settings", None, None).await.status, StatusCode::UNAUTHORIZED);
    let before: Settings = app.get("/me/settings", &token).await.parse();

    let res = app.req(Method::PATCH, "/me/settings", Some(&token), Some(json!({"crossfade_sec": 6, "normalize_volume": !before.normalize_volume}))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let after: Settings = res.parse();
    assert_eq!((after.crossfade_sec, after.normalize_volume, after.theme), (6, !before.normalize_volume, before.theme));
    assert_eq!(app.get("/me/settings", &token).await.parse::<Settings>(), after);

    let res = app.req(Method::PATCH, "/me/settings", Some(&token), Some(json!({"crossfade_sec": 13}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_fields(&res), ["crossfade_sec"]);
    assert_eq!(app.get("/me/settings", &token).await.parse::<Settings>().crossfade_sec, 6);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn onboarding_artists_rank_by_public_tracks(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (big, small, hidden) = (artist(&app, "Kala Biru").await, artist(&app, "Senja").await, artist(&app, "Rahasia").await);
    track(&app, &me, big, "public").await;
    track(&app, &me, big, "public").await;
    track(&app, &me, small, "public").await;
    track(&app, &me, hidden, "private").await;

    assert_eq!(app.req(Method::GET, "/onboarding/artists", None, None).await.status, StatusCode::UNAUTHORIZED);
    let list: Vec<ArtistSummary> = app.get("/onboarding/artists", &token).await.parse();
    let got: Vec<(Uuid, i64)> = list.iter().map(|a| (a.id.0, a.track_count)).collect();
    assert_eq!(got, vec![(big, 2), (small, 1)]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn taste_follows_artists_and_finishes_onboarding(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let a = artist(&app, "Satu").await;
    let b = artist(&app, "Dua").await;
    let c = artist(&app, "Tiga").await;

    assert_eq!(app.req(Method::PUT, "/me/taste", None, Some(json!({"artist_ids": [a, b, c]}))).await.status, StatusCode::UNAUTHORIZED);
    let res = app.req(Method::PUT, "/me/taste", Some(&token), Some(json!({"artist_ids": [a, b, a]}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_fields(&res), ["artist_ids"]);
    let res = app.req(Method::PUT, "/me/taste", Some(&token), Some(json!({"artist_ids": [a, b, Uuid::now_v7()]}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(!app.get("/me", &token).await.parse::<Me>().onboarded);

    let res = app.req(Method::PUT, "/me/taste", Some(&token), Some(json!({"artist_ids": [a, b, c]}))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    assert!(res.parse::<Me>().onboarded);
    let followed: Vec<Uuid> = sqlx::query_scalar("SELECT artist_id FROM follows WHERE user_id = $1 ORDER BY artist_id")
        .bind(me.id.0)
        .fetch_all(&app.state.db)
        .await
        .unwrap();
    let mut want = vec![a, b, c];
    want.sort();
    assert_eq!(followed, want);

    let again = app.req(Method::PUT, "/me/taste", Some(&token), Some(json!({"artist_ids": [a, b, c]}))).await;
    assert_eq!(again.status, StatusCode::OK);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn skipping_onboarding_marks_it_done(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    assert!(!me.onboarded);
    assert_eq!(app.req(Method::POST, "/me/onboarded", None, None).await.status, StatusCode::UNAUTHORIZED);
    let done: Me = app.req(Method::POST, "/me/onboarded", Some(&token), None).await.parse();
    assert!(done.onboarded);
    assert!(app.get("/me", &token).await.parse::<Me>().onboarded);
}
