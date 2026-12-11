mod common;

use api_types::{Me, ProfileStats, UserProfile, UserRef};
use axum::http::{Method, StatusCode};
use common::TestApp;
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

async fn track(app: &TestApp, owner: &Me, artist: Uuid, title: &str, visibility: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms, cover_key)
         VALUES ($1, $2, $3, $4, 'ready', $5, $5 = 'public', 120000, $6)",
    )
    .bind(id)
    .bind(title)
    .bind(artist)
    .bind(owner.id.0)
    .bind(visibility)
    .bind(format!("covers/tracks/{id}/v1"))
    .execute(&app.state.db)
    .await
    .unwrap();
    id
}

async fn playlist(app: &TestApp, owner: &Me, title: &str, visibility: &str, tracks: &[Uuid]) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO playlists (id, owner_id, title, visibility) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(owner.id.0)
        .bind(title)
        .bind(visibility)
        .execute(&app.state.db)
        .await
        .unwrap();
    for (i, t) in tracks.iter().enumerate() {
        sqlx::query("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES ($1, $2, $3)")
            .bind(id)
            .bind(t)
            .bind(i as i32)
            .execute(&app.state.db)
            .await
            .unwrap();
    }
    id
}

async fn play(app: &TestApp, user: &Me, track: Uuid, event: &str, position_ms: i32, days_ago: i32) {
    sqlx::query(
        "INSERT INTO play_events (id, user_id, track_id, event, position_ms, created_at)
         VALUES ($1, $2, $3, $4, $5, now() - make_interval(days => $6))",
    )
    .bind(Uuid::now_v7())
    .bind(user.id.0)
    .bind(track)
    .bind(event)
    .bind(position_ms)
    .bind(days_ago)
    .execute(&app.state.db)
    .await
    .unwrap();
}

fn usernames(list: &[UserRef]) -> Vec<&str> {
    list.iter().map(|u| u.username.as_str()).collect()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn profile_needs_token_and_existing_user(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    assert_eq!(app.req(Method::GET, "/users/ayu", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.get("/users/hantu", &token).await.status, StatusCode::NOT_FOUND);
    for path in ["/users/hantu/followers", "/users/hantu/following"] {
        assert_eq!(app.get(path, &token).await.status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn profile_hides_private_items_from_others(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let ar = artist(&app, "Kala Biru").await;
    let public = track(&app, &a, ar, "Terbuka", "public").await;
    let private = track(&app, &a, ar, "Rahasia", "private").await;
    let unlisted = track(&app, &a, ar, "Link", "unlisted").await;
    let open_list = playlist(&app, &a, "Buat semua", "public", &[public, private]).await;
    let secret_list = playlist(&app, &a, "Buat sendiri", "private", &[private]).await;

    let seen: UserProfile = app.get("/users/AYU", &b_token).await.parse();
    assert!(!seen.is_me);
    assert_eq!(seen.user.username, "ayu");
    assert_eq!(seen.public_uploads.iter().map(|t| t.id.0).collect::<Vec<_>>(), vec![public]);
    assert_eq!(seen.public_playlists.iter().map(|p| p.id.0).collect::<Vec<_>>(), vec![open_list]);
    assert_eq!(seen.public_playlists[0].mosaic.len(), 1, "private track cover must not leak into the mosaic");
    assert_eq!((seen.stats.uploads, seen.stats.public_playlists), (1, 1));
    assert!(seen.top_artists.is_empty() && seen.top_tracks.is_empty());

    let own: UserProfile = app.get("/users/ayu", &a_token).await.parse();
    assert!(own.is_me && !own.following);
    let mut uploads: Vec<Uuid> = own.public_uploads.iter().map(|t| t.id.0).collect();
    uploads.sort();
    let mut want = vec![public, private, unlisted];
    want.sort();
    assert_eq!(uploads, want);
    let mut lists: Vec<Uuid> = own.public_playlists.iter().map(|p| p.id.0).collect();
    lists.sort();
    let mut want = vec![open_list, secret_list];
    want.sort();
    assert_eq!(lists, want);
    assert_eq!((own.stats.uploads, own.stats.public_playlists), (3, 2));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn own_profile_counts_last_30_days(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let big = artist(&app, "Kala Biru").await;
    let small = artist(&app, "Senja").await;
    let t1 = track(&app, &b, big, "Satu", "public").await;
    let t2 = track(&app, &b, small, "Dua", "public").await;
    let t3 = track(&app, &b, big, "Tiga", "public").await;

    play(&app, &a, t1, "start", 0, 1).await;
    play(&app, &a, t1, "start", 0, 2).await;
    play(&app, &a, t3, "start", 0, 2).await;
    play(&app, &a, t2, "start", 0, 3).await;
    play(&app, &a, t2, "start", 0, 40).await;
    play(&app, &a, t1, "complete", 0, 1).await;
    play(&app, &a, t2, "complete", 60_000, 3).await;
    play(&app, &a, t2, "complete", 60_000, 40).await;
    sqlx::query("INSERT INTO follows (user_id, artist_id) VALUES ($1, $2)").bind(a.id.0).bind(big).execute(&app.state.db).await.unwrap();
    app.req(Method::PUT, "/users/bima/follow", Some(&a_token), None).await;
    app.req(Method::PUT, "/users/ayu/follow", Some(&b_token), None).await;

    let own: UserProfile = app.get("/users/ayu", &a_token).await.parse();
    assert_eq!(
        own.stats,
        ProfileStats { followers: 1, following: 2, public_playlists: 0, uploads: 0, minutes_listened_30d: 3, plays_30d: 4 }
    );
    assert_eq!(own.top_artists.iter().map(|x| x.id.0).collect::<Vec<_>>(), vec![big, small]);
    assert_eq!(own.top_tracks.first().map(|t| t.id.0), Some(t1));
    assert_eq!(own.top_tracks.len(), 3);

    let other: UserProfile = app.get("/users/ayu", &b_token).await.parse();
    assert!(other.following && other.top_tracks.is_empty() && other.top_artists.is_empty());
    assert_eq!(other.stats.plays_30d, 4);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn follow_is_idempotent_and_listed(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, _) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let (c_token, _) = app.register("citra").await;

    assert_eq!(app.req(Method::PUT, "/users/bima/follow", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.req(Method::PUT, "/users/hantu/follow", Some(&a_token), None).await.status, StatusCode::NOT_FOUND);
    let res = app.req(Method::PUT, "/users/ayu/follow", Some(&a_token), None).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["error"]["fields"][0]["field"], "username");

    for _ in 0..2 {
        assert_eq!(app.req(Method::PUT, "/users/bima/follow", Some(&a_token), None).await.status, StatusCode::OK);
    }
    app.req(Method::PUT, "/users/bima/follow", Some(&c_token), None).await;
    app.req(Method::PUT, "/users/citra/follow", Some(&b_token), None).await;

    let followers: Vec<UserRef> = app.get("/users/bima/followers", &a_token).await.parse();
    assert_eq!(usernames(&followers), ["citra", "ayu"]);
    let following: Vec<UserRef> = app.get("/users/bima/following", &a_token).await.parse();
    assert_eq!(usernames(&following), ["citra"]);
    assert!(app.get("/users/bima", &a_token).await.parse::<UserProfile>().following);
    assert_eq!(app.req(Method::GET, "/users/bima/followers", None, None).await.status, StatusCode::UNAUTHORIZED);

    for _ in 0..2 {
        assert_eq!(app.req(Method::DELETE, "/users/bima/follow", Some(&a_token), None).await.status, StatusCode::OK);
    }
    assert_eq!(app.req(Method::DELETE, "/users/bima/follow", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.req(Method::DELETE, "/users/hantu/follow", Some(&a_token), None).await.status, StatusCode::NOT_FOUND);
    let followers: Vec<UserRef> = app.get("/users/bima/followers", &a_token).await.parse();
    assert_eq!(usernames(&followers), ["citra"]);
    let profile: UserProfile = app.get("/users/bima", &a_token).await.parse();
    assert!(!profile.following);
    assert_eq!((profile.stats.followers, profile.stats.following), (1, 1));
}
