//! Authorization, table-driven: every route that needs a session refuses without one, and one
//! user can neither see another user's private things nor change anything they own. Private
//! items answer 404 (their existence is not revealed); public items owned by someone else
//! refuse writes with 403 or 404.

mod common;

use api_types::Me;
use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

async fn track(app: &TestApp, owner: &Me, title: &str, visibility: &str) -> Uuid {
    let artist: Uuid = sqlx::query_scalar(
        "INSERT INTO artists (id, name, name_normalized, slug) VALUES ($1, 'Kala Biru', 'kala biru', 'kala-biru')
         ON CONFLICT (name_normalized) DO UPDATE SET name = artists.name RETURNING id",
    )
    .bind(Uuid::now_v7())
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms)
         VALUES ($1, $2, $3, $4, 'ready', $5, $5 = 'public', 200000)",
    )
    .bind(id)
    .bind(title)
    .bind(artist)
    .bind(owner.id.0)
    .bind(visibility)
    .execute(&app.state.db)
    .await
    .unwrap();
    id
}

fn r(method: Method, path: impl Into<String>, body: Option<Value>) -> (Method, String, Option<Value>) {
    (method, path.into(), body)
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn every_private_route_needs_a_session(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let id = Uuid::now_v7();
    let some = Some(json!({}));
    let routes = vec![
        r(Method::POST, "/auth/password", some.clone()),
        r(Method::GET, format!("/albums/{id}"), None),
        r(Method::GET, format!("/artists/{id}"), None),
        r(Method::GET, format!("/artists/{id}/tracks"), None),
        r(Method::PUT, format!("/me/follows/artists/{id}"), None),
        r(Method::DELETE, format!("/me/follows/artists/{id}"), None),
        r(Method::GET, "/categories", None),
        r(Method::GET, "/categories/galau/tracks", None),
        r(Method::POST, "/events", some.clone()),
        r(Method::GET, "/me/history", None),
        r(Method::GET, "/home", None),
        r(Method::GET, "/charts/top", None),
        r(Method::GET, "/me/recommendations", None),
        r(Method::GET, "/me/likes", None),
        r(Method::PUT, format!("/me/likes/{id}"), None),
        r(Method::DELETE, format!("/me/likes/{id}"), None),
        r(Method::GET, "/me/library", None),
        r(Method::PUT, format!("/me/library/playlist/{id}"), None),
        r(Method::DELETE, format!("/me/library/playlist/{id}"), None),
        r(Method::GET, "/me", None),
        r(Method::PATCH, "/me", some.clone()),
        r(Method::PUT, "/me/avatar", None),
        r(Method::DELETE, "/me/avatar", None),
        r(Method::GET, "/me/settings", None),
        r(Method::PATCH, "/me/settings", some.clone()),
        r(Method::GET, "/onboarding/artists", None),
        r(Method::PUT, "/me/taste", some.clone()),
        r(Method::POST, "/me/onboarded", None),
        r(Method::GET, "/me/queue", None),
        r(Method::PUT, "/me/queue", some.clone()),
        r(Method::POST, "/playlists", some.clone()),
        r(Method::GET, format!("/playlists/{id}"), None),
        r(Method::PATCH, format!("/playlists/{id}"), some.clone()),
        r(Method::DELETE, format!("/playlists/{id}"), None),
        r(Method::PUT, format!("/playlists/{id}/cover"), None),
        r(Method::POST, format!("/playlists/{id}/tracks"), some.clone()),
        r(Method::DELETE, format!("/playlists/{id}/tracks"), some.clone()),
        r(Method::PATCH, format!("/playlists/{id}/tracks/reorder"), some.clone()),
        r(Method::GET, "/search?q=senja", None),
        r(Method::GET, "/me/recent-searches", None),
        r(Method::POST, "/me/recent-searches", some.clone()),
        r(Method::DELETE, "/me/recent-searches", None),
        r(Method::DELETE, format!("/me/recent-searches/{id}"), None),
        r(Method::GET, "/tracks", None),
        r(Method::GET, format!("/tracks/{id}"), None),
        r(Method::PATCH, format!("/tracks/{id}"), some.clone()),
        r(Method::DELETE, format!("/tracks/{id}"), None),
        r(Method::GET, format!("/tracks/{id}/playback"), None),
        r(Method::GET, format!("/tracks/{id}/lyrics"), None),
        r(Method::GET, format!("/tracks/{id}/waveform"), None),
        r(Method::PUT, format!("/tracks/{id}/cover"), None),
        r(Method::POST, "/uploads", some.clone()),
        r(Method::GET, format!("/uploads/{id}"), None),
        r(Method::DELETE, format!("/uploads/{id}"), None),
        r(Method::PUT, format!("/uploads/{id}/file"), None),
        r(Method::PUT, format!("/uploads/{id}/cover"), None),
        r(Method::POST, format!("/uploads/{id}/complete"), some.clone()),
        r(Method::POST, format!("/uploads/{id}/retry"), None),
        r(Method::GET, "/me/uploads", None),
        r(Method::GET, "/users/someone", None),
        r(Method::PUT, "/users/someone/follow", None),
        r(Method::DELETE, "/users/someone/follow", None),
        r(Method::GET, "/users/someone/followers", None),
        r(Method::GET, "/users/someone/following", None),
        r(Method::GET, "/admin/users", None),
    ];
    for (method, path, body) in routes {
        let res = app.req(method.clone(), &path, None, body).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn one_user_cannot_see_or_change_another_users_things(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;

    let private_track = track(&app, &a, "Rahasia", "private").await;
    let public_track = track(&app, &a, "Terbuka", "public").await;
    let playlist = |title: &str, visibility: &str| json!({ "title": title, "visibility": visibility, "track_ids": [public_track] });
    let private_pl: Value = app.req(Method::POST, "/playlists", Some(&a_token), Some(playlist("Diam", "private"))).await.json();
    let public_pl: Value = app.req(Method::POST, "/playlists", Some(&a_token), Some(playlist("Ramai", "public"))).await.json();
    let (private_pl, public_pl) = (private_pl["id"].as_str().unwrap().to_owned(), public_pl["id"].as_str().unwrap().to_owned());
    let upload: Value = app
        .req(Method::POST, "/uploads", Some(&a_token), Some(json!({ "filename": "a.mp3", "size_bytes": 1000, "mime": "audio/mpeg" })))
        .await
        .json();
    let upload = upload["id"].as_str().expect("upload created").to_owned();

    let tracks = json!({ "track_ids": [public_track] });
    let hidden = vec![
        r(Method::GET, format!("/tracks/{private_track}"), None),
        r(Method::GET, format!("/tracks/{private_track}/playback"), None),
        r(Method::GET, format!("/tracks/{private_track}/lyrics"), None),
        r(Method::GET, format!("/tracks/{private_track}/waveform"), None),
        r(Method::PATCH, format!("/tracks/{private_track}"), Some(json!({ "title": "Punyaku" }))),
        r(Method::DELETE, format!("/tracks/{private_track}"), None),
        r(Method::PUT, format!("/me/likes/{private_track}"), None),
        r(Method::GET, format!("/playlists/{private_pl}"), None),
        r(Method::PATCH, format!("/playlists/{private_pl}"), Some(json!({ "title": "Punyaku" }))),
        r(Method::DELETE, format!("/playlists/{private_pl}"), None),
        r(Method::POST, format!("/playlists/{private_pl}/tracks"), Some(tracks.clone())),
        r(Method::DELETE, format!("/playlists/{private_pl}/tracks"), Some(tracks.clone())),
        r(Method::PUT, format!("/me/library/playlist/{private_pl}"), None),
        r(Method::GET, format!("/uploads/{upload}"), None),
        r(Method::DELETE, format!("/uploads/{upload}"), None),
        r(Method::POST, format!("/uploads/{upload}/complete"), Some(json!({ "title": "Punyaku" }))),
        r(Method::POST, format!("/uploads/{upload}/retry"), None),
    ];
    for (method, path, body) in hidden {
        let res = app.req(method.clone(), &path, Some(&b_token), body).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{method} {path}: {}", String::from_utf8_lossy(&res.body));
    }

    let refused = vec![
        r(Method::PATCH, format!("/tracks/{public_track}"), Some(json!({ "title": "Punyaku" }))),
        r(Method::DELETE, format!("/tracks/{public_track}"), None),
        r(Method::PATCH, format!("/playlists/{public_pl}"), Some(json!({ "title": "Punyaku" }))),
        r(Method::DELETE, format!("/playlists/{public_pl}"), None),
        r(Method::POST, format!("/playlists/{public_pl}/tracks"), Some(tracks.clone())),
        r(Method::DELETE, format!("/playlists/{public_pl}/tracks"), Some(tracks.clone())),
        r(Method::PATCH, format!("/playlists/{public_pl}/tracks/reorder"), Some(json!({ "track_id": public_track, "after": null }))),
    ];
    for (method, path, body) in refused {
        let res = app.req(method.clone(), &path, Some(&b_token), body).await;
        assert!(
            matches!(res.status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND),
            "{method} {path} answered {}: {}",
            res.status,
            String::from_utf8_lossy(&res.body)
        );
    }

    // Nothing above changed A's things.
    let still: Value = app.get(&format!("/tracks/{private_track}"), &a_token).await.json();
    assert_eq!(still["track"]["title"].as_str().or(still["title"].as_str()), Some("Rahasia"));
    assert_eq!(app.get(&format!("/playlists/{public_pl}"), &a_token).await.status, StatusCode::OK);
    assert_eq!(app.get(&format!("/uploads/{upload}"), &a_token).await.status, StatusCode::OK);
    // Public things stay readable for others.
    assert_eq!(app.get(&format!("/tracks/{public_track}"), &b_token).await.status, StatusCode::OK);
    assert_eq!(app.get(&format!("/playlists/{public_pl}"), &b_token).await.status, StatusCode::OK);
}
