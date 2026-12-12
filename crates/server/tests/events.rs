mod common;

use api_types::{HistoryEntry, Me, Page, PlaySource};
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

fn event(track: Uuid, kind: &str) -> Value {
    json!({ "track_id": track, "event": kind, "position_ms": 0, "source": "search" })
}

async fn send(app: &TestApp, token: &str, events: Vec<Value>) -> common::Resp {
    app.req(Method::POST, "/events", Some(token), Some(json!({ "events": events }))).await
}

async fn stored(app: &TestApp, user: &Me) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM play_events WHERE user_id = $1").bind(user.id.0).fetch_one(&app.state.db).await.unwrap()
}

async fn play_count(app: &TestApp, track: Uuid) -> i64 {
    sqlx::query_scalar("SELECT play_count FROM tracks WHERE id = $1").bind(track).fetch_one(&app.state.db).await.unwrap()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn events_need_a_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app.req(Method::POST, "/events", None, Some(json!({ "events": [] }))).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.req(Method::GET, "/me/history", None, None).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn batch_over_fifty_is_rejected_whole(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let t = track(&app, &me, "Senja", "public").await;

    let res = send(&app, &token, vec![event(t, "start"); 51]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(stored(&app, &me).await, 0);

    assert_eq!(send(&app, &token, vec![event(t, "start"); 50]).await.status, StatusCode::OK);
    assert_eq!((stored(&app, &me).await, play_count(&app, t).await), (50, 50));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn only_viewable_tracks_are_recorded_and_starts_counted(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (_, other) = app.register("bima").await;
    let public = track(&app, &other, "Publik", "public").await;
    let unlisted = track(&app, &other, "Link", "unlisted").await;
    let secret = track(&app, &other, "Rahasia", "private").await;
    let mine = track(&app, &me, "Punyaku", "private").await;

    let res = send(
        &app,
        &token,
        vec![
            event(public, "start"),
            event(public, "complete"),
            event(secret, "start"),
            event(unlisted, "start"),
            event(mine, "skip"),
            event(Uuid::now_v7(), "start"),
        ],
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    assert_eq!(stored(&app, &me).await, 4);
    assert_eq!(play_count(&app, public).await, 1);
    assert_eq!(play_count(&app, unlisted).await, 1);
    assert_eq!(play_count(&app, secret).await, 0);
    assert_eq!(play_count(&app, mine).await, 0);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn private_session_stores_nothing(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let t = track(&app, &me, "Senja", "public").await;
    let res = app.req(Method::PATCH, "/me/settings", Some(&token), Some(json!({ "private_session": true }))).await;
    assert_eq!(res.status, StatusCode::OK);

    assert_eq!(send(&app, &token, vec![event(t, "start")]).await.status, StatusCode::OK);
    assert_eq!((stored(&app, &me).await, play_count(&app, t).await), (0, 0));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn history_lists_starts_newest_first_with_cursor(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (_, other) = app.register("bima").await;
    let a = track(&app, &me, "Satu", "public").await;
    let b = track(&app, &other, "Dua", "public").await;
    let c = track(&app, &me, "Tiga", "private").await;
    send(&app, &token, vec![event(a, "start"), event(a, "complete")]).await;
    send(&app, &token, vec![event(b, "start"), event(c, "start")]).await;
    sqlx::query("UPDATE tracks SET visibility = 'private' WHERE id = $1").bind(b).execute(&app.state.db).await.unwrap();

    let first: Page<HistoryEntry> = app.get("/me/history?limit=1", &token).await.parse();
    assert_eq!(first.items.iter().map(|e| e.track.id.0).collect::<Vec<_>>(), vec![c]);
    assert_eq!(first.items[0].source, PlaySource::Search);
    let cursor = first.next_cursor.expect("more history");
    let rest: Page<HistoryEntry> = app.get(&format!("/me/history?limit=5&cursor={cursor}"), &token).await.parse();
    assert_eq!((rest.items.iter().map(|e| e.track.id.0).collect::<Vec<_>>(), rest.next_cursor), (vec![a], None));

    assert_eq!(app.get("/me/history?cursor=rusak", &token).await.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn history_shows_each_track_once_at_its_latest_play(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let a = track(&app, &me, "Satu", "public").await;
    let b = track(&app, &me, "Dua", "public").await;
    send(&app, &token, vec![event(a, "start"), event(b, "start"), event(a, "start")]).await;
    // Spread the three plays in time: a, then b, then a again.
    let ids: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM play_events WHERE event = 'start' ORDER BY created_at, id").fetch_all(&app.state.db).await.unwrap();
    for (n, (id,)) in ids.iter().enumerate() {
        sqlx::query("UPDATE play_events SET created_at = now() - make_interval(mins => $2) WHERE id = $1")
            .bind(id)
            .bind(10 - n as i32)
            .execute(&app.state.db)
            .await
            .unwrap();
    }
    let page: Page<HistoryEntry> = app.get("/me/history?limit=1", &token).await.parse();
    assert_eq!(page.items.iter().map(|e| e.track.id.0).collect::<Vec<_>>(), vec![a]);
    let cursor = page.next_cursor.expect("more history");
    let rest: Page<HistoryEntry> = app.get(&format!("/me/history?limit=5&cursor={cursor}"), &token).await.parse();
    assert_eq!((rest.items.iter().map(|e| e.track.id.0).collect::<Vec<_>>(), rest.next_cursor), (vec![b], None));
}
