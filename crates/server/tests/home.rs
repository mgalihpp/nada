mod common;

use api_types::{ChartEntry, Home, Me, ShelfItems, TrackSummary};
use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

async fn artist(app: &TestApp, name: &str) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO artists (id, name, name_normalized, slug) VALUES ($1, $2, lower($2), lower($2))
         ON CONFLICT (name_normalized) DO UPDATE SET name = artists.name RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(name)
    .fetch_one(&app.state.db)
    .await
    .unwrap()
}

async fn track(app: &TestApp, owner: &Me, artist_name: &str, title: &str, visibility: &str) -> Uuid {
    let artist_id = artist(app, artist_name).await;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms)
         VALUES ($1, $2, $3, $4, 'ready', $5, $5 = 'public', 200000)",
    )
    .bind(id)
    .bind(title)
    .bind(artist_id)
    .bind(owner.id.0)
    .bind(visibility)
    .execute(&app.state.db)
    .await
    .unwrap();
    sqlx::query("SELECT refresh_track_search($1)").bind(id).execute(&app.state.db).await.unwrap();
    id
}

async fn play(app: &TestApp, token: &str, track: Uuid, times: usize) {
    let events = vec![json!({ "track_id": track, "event": "start", "position_ms": 0, "source": "quick_pick" }); times];
    let res = app.req(Method::POST, "/events", Some(token), Some(json!({ "events": events }))).await;
    assert_eq!(res.status, StatusCode::OK);
}

/// A start from two days ago: counts for taste and co-listening, but not as "played today".
async fn played_before(app: &TestApp, user: &Me, track: Uuid) {
    sqlx::query(
        "INSERT INTO play_events (id, user_id, track_id, event, created_at) VALUES ($1, $2, $3, 'start', now() - interval '2 days')",
    )
    .bind(Uuid::now_v7())
    .bind(user.id.0)
    .bind(track)
    .execute(&app.state.db)
    .await
    .unwrap();
}

async fn refresh_stats(app: &TestApp) {
    sqlx::query("REFRESH MATERIALIZED VIEW track_stats_7d").execute(&app.state.db).await.unwrap();
}

fn shelf_tracks(home: &Home, id: &str) -> Option<Vec<Uuid>> {
    home.shelves.iter().find(|s| s.id == id).map(|s| match &s.items {
        ShelfItems::Tracks(t) => t.iter().map(|t| t.id.0).collect(),
        ShelfItems::Playlists(p) => p.iter().map(|p| p.id.0).collect(),
        _ => Vec::new(),
    })
}

fn all_home_tracks(home: &Home) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = home.quick_picks.iter().map(|t| t.id.0).collect();
    for shelf in &home.shelves {
        if let ShelfItems::Tracks(t) = &shelf.items {
            out.extend(t.iter().map(|t| t.id.0));
        }
    }
    out
}

fn ids(list: &[TrackSummary]) -> Vec<Uuid> {
    list.iter().map(|t| t.id.0).collect()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn every_endpoint_needs_a_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    for path in ["/home", "/charts/top", "/me/recommendations"] {
        assert_eq!(app.req(Method::GET, path, None, None).await.status, StatusCode::UNAUTHORIZED, "{path}");
    }
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn empty_home_invites_an_upload(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (_, other) = app.register("bima").await;
    track(&app, &other, "Lain", "Rahasia", "private").await;

    let home: Home = app.get("/home", &token).await.parse();
    assert!(home.is_empty);
    assert_eq!(home.greeting_name, me.display_name);
    assert!(home.quick_picks.is_empty() && home.shelves.is_empty());
    assert!(!home.moods.is_empty() && home.moods.iter().all(|c| c.is_mood));
    assert!(home.categories.len() >= home.moods.len());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn home_fills_shelves_from_plays_and_hides_private(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (other_token, other) = app.register("bima").await;
    let a = track(&app, &other, "Kala Biru", "Satu", "public").await;
    let b = track(&app, &other, "Kala Biru", "Dua", "public").await;
    let c = track(&app, &other, "Sora", "Tiga", "public").await;
    let secret = track(&app, &other, "Sora", "Rahasia", "private").await;
    let mine = track(&app, &me, "Aku", "Punyaku", "private").await;
    play(&app, &token, a, 3).await;
    play(&app, &token, b, 1).await;
    play(&app, &other_token, secret, 5).await;
    play(&app, &other_token, c, 2).await;
    refresh_stats(&app).await;
    let list = Uuid::now_v7();
    sqlx::query("INSERT INTO playlists (id, owner_id, title) VALUES ($1, $2, 'Favorit')")
        .bind(list)
        .bind(me.id.0)
        .execute(&app.state.db)
        .await
        .unwrap();

    let home: Home = app.get("/home", &token).await.parse();
    assert!(!home.is_empty);
    assert_eq!(&ids(&home.quick_picks)[..2], &[b, a], "recent play first, then the favourite");
    assert_eq!(home.quick_picks.len(), 4, "topped up with the newest listed tracks");
    assert_eq!(shelf_tracks(&home, "continue"), Some(vec![b, a]));
    assert_eq!(shelf_tracks(&home, "top_week"), Some(vec![a, c, b]));
    assert_eq!(shelf_tracks(&home, "new_uploads"), Some(vec![mine, c, b, a]));
    assert_eq!(shelf_tracks(&home, "recent_playlists"), Some(vec![list]));
    let titles: Vec<&str> = home.shelves.iter().map(|s| s.title.as_str()).collect();
    assert!(titles.contains(&"Paling sering diputar minggu ini") && titles.contains(&"Baru diunggah"));
    assert!(!all_home_tracks(&home).contains(&secret));

    let (fresh_token, _) = app.register("citra").await;
    let fresh: Home = app.get("/home", &fresh_token).await.parse();
    assert!(!fresh.is_empty);
    assert!(shelf_tracks(&fresh, "continue").is_none() && shelf_tracks(&fresh, "recent_playlists").is_none());
    assert_eq!(fresh.quick_picks.len(), 3);
    assert!(!all_home_tracks(&fresh).contains(&secret) && !all_home_tracks(&fresh).contains(&mine));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn charts_rank_listed_plays_of_the_week(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let (other_token, other) = app.register("bima").await;
    let a = track(&app, &other, "Kala Biru", "Satu", "public").await;
    let b = track(&app, &other, "Sora", "Dua", "public").await;
    let secret = track(&app, &other, "Sora", "Rahasia", "private").await;
    play(&app, &token, a, 2).await;
    play(&app, &token, b, 4).await;
    play(&app, &other_token, secret, 9).await;

    let before: Vec<ChartEntry> = app.get("/charts/top", &token).await.parse();
    assert!(before.is_empty(), "chart reads the materialized view, refreshed by the worker");

    refresh_stats(&app).await;
    let chart: Vec<ChartEntry> = app.get("/charts/top", &token).await.parse();
    let got: Vec<(u32, i64, Uuid)> = chart.iter().map(|e| (e.rank, e.plays_7d, e.track.id.0)).collect();
    assert_eq!(got, vec![(1, 4, b), (2, 2, a)]);

    let one: Vec<ChartEntry> = app.get("/charts/top?limit=1", &token).await.parse();
    assert_eq!(one.len(), 1);
    let owner: Vec<ChartEntry> = app.get("/charts/top", &other_token).await.parse();
    assert_eq!(owner[0].track.id.0, secret, "owners see their own private plays");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn recommendations_follow_co_listening_and_respect_exclusions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (_, friend) = app.register("bima").await;
    let (_, stranger) = app.register("citra").await;
    let shared = track(&app, &stranger, "Kala Biru", "Bersama", "public").await;
    let co = track(&app, &stranger, "Sora", "Teman Dengar", "public").await;
    let plain = track(&app, &stranger, "Lain", "Biasa", "public").await;
    let liked = track(&app, &stranger, "Lain Lagi", "Disukai", "public").await;
    let today = track(&app, &stranger, "Lain Juga", "Hari Ini", "public").await;
    let secret = track(&app, &friend, "Rahasia", "Rahasia Teman", "private").await;
    let unlisted = track(&app, &friend, "Rahasia", "Link Teman", "unlisted").await;

    played_before(&app, &me, shared).await;
    for t in [shared, co, secret, unlisted] {
        played_before(&app, &friend, t).await;
    }
    play(&app, &token, today, 1).await;
    let res = app.req(Method::PUT, &format!("/me/likes/{liked}"), Some(&token), None).await;
    assert!(res.status.is_success(), "{}", res.json());

    let recs: Vec<TrackSummary> = app.get("/me/recommendations", &token).await.parse();
    let got = ids(&recs);
    assert_eq!(got.first(), Some(&co), "co-listened track first: {got:?}");
    assert!(got.contains(&plain) && got.contains(&shared));
    for excluded in [liked, today, secret, unlisted] {
        assert!(!got.contains(&excluded), "{excluded} must not be recommended");
    }

    let home: Home = app.get("/home", &token).await.parse();
    assert_eq!(shelf_tracks(&home, "for_you").and_then(|v| v.first().copied()), Some(co));

    let seeded: Vec<TrackSummary> = app.get(&format!("/me/recommendations?seed={plain}&limit=2"), &token).await.parse();
    assert_eq!(seeded.len(), 2);
    assert!(!ids(&seeded).contains(&plain), "seed itself is not returned");
    assert_eq!(app.get(&format!("/me/recommendations?seed={secret}"), &token).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn seed_biases_toward_its_artist(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let (_, other) = app.register("bima").await;
    let seed = track(&app, &other, "Kala Biru", "Benih", "public").await;
    for n in 0..5 {
        track(&app, &other, "Sora", &format!("Lain {n}"), "public").await;
    }
    let sibling = track(&app, &other, "Kala Biru", "Saudara", "public").await;
    let recs: Vec<TrackSummary> = app.get(&format!("/me/recommendations?seed={seed}&limit=3"), &token).await.parse();
    assert_eq!(ids(&recs).first(), Some(&sibling));
}
