mod common;

use api_types::{Me, PlayerStateResponse, RepeatMode};
use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::{json, Value};
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

async fn track(app: &TestApp, owner: &Me, title: &str, visibility: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, uploader_id, status, visibility, rights_confirmed, duration_ms)
         VALUES ($1, $2, $3, 'ready', $4, $4 = 'public', 200000)",
    )
    .bind(id)
    .bind(title)
    .bind(owner.id.0)
    .bind(visibility)
    .execute(&app.state.db)
    .await
    .unwrap();
    id
}

fn state(tracks: &[Uuid], idx: u32, updated_at: Option<OffsetDateTime>) -> Value {
    json!({
        "queue": tracks.iter().map(|t| json!({ "track_id": t, "user_added": false })).collect::<Vec<_>>(),
        "idx": idx,
        "position_ms": 42000,
        "shuffle": true,
        "repeat": "all",
        "device_id": "laptop",
        "context": { "source": "playlist", "label": "Galau", "href": "/playlist/x" },
        "updated_at": updated_at.map(|t| t.format(&time::format_description::well_known::Rfc3339).unwrap()),
    })
}

async fn put(app: &TestApp, token: &str, body: Value) -> common::Resp {
    app.req(Method::PUT, "/me/queue", Some(token), Some(body)).await
}

fn queue_ids(res: &PlayerStateResponse) -> Vec<Uuid> {
    res.state.as_ref().map(|s| s.queue.iter().map(|e| e.track_id.0).collect()).unwrap_or_default()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn queue_needs_a_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert_eq!(app.req(Method::GET, "/me/queue", None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.req(Method::PUT, "/me/queue", None, Some(state(&[], 0, None))).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn queue_round_trips(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let empty: PlayerStateResponse = app.get("/me/queue", &token).await.parse();
    assert!(empty.state.is_none() && empty.tracks.is_empty());

    let a = track(&app, &me, "Satu", "private").await;
    let b = track(&app, &me, "Dua", "public").await;
    let res = put(&app, &token, state(&[a, b, a], 1, None)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());

    let got: PlayerStateResponse = app.get("/me/queue", &token).await.parse();
    let s = got.state.clone().expect("stored");
    assert_eq!(queue_ids(&got), vec![a, b, a]);
    assert_eq!((s.idx, s.position_ms, s.shuffle, s.repeat, s.device_id.as_str()), (1, 42000, true, RepeatMode::All, "laptop"));
    assert_eq!(s.context.map(|c| c.label), Some("Galau".into()));
    assert!(s.updated_at.is_some());
    assert_eq!(got.tracks.iter().map(|t| t.id.0).collect::<Vec<_>>(), vec![a, b]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn write_based_on_an_old_version_is_ignored(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let a = track(&app, &me, "Satu", "public").await;
    let b = track(&app, &me, "Dua", "public").await;
    let c = track(&app, &me, "Tiga", "public").await;
    let first: PlayerStateResponse = put(&app, &token, state(&[a], 0, None)).await.parse();
    let v1 = first.state.and_then(|s| s.updated_at).expect("version");

    let laptop: PlayerStateResponse = put(&app, &token, state(&[b], 0, Some(v1))).await.parse();
    assert_eq!(queue_ids(&laptop), vec![b]);
    let v2 = laptop.state.and_then(|s| s.updated_at).expect("version");
    assert!(v2 > v1);

    let phone: PlayerStateResponse = put(&app, &token, state(&[c], 0, Some(v1))).await.parse();
    assert_eq!(queue_ids(&phone), vec![b], "the phone gets the newer queue back");

    let forced: PlayerStateResponse = put(&app, &token, state(&[c], 0, None)).await.parse();
    assert_eq!(queue_ids(&forced), vec![c]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn tracks_made_private_drop_out_of_the_queue(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (_, other) = app.register("bima").await;
    let a = track(&app, &other, "Satu", "public").await;
    let b = track(&app, &other, "Dua", "unlisted").await;
    let c = track(&app, &me, "Tiga", "private").await;
    put(&app, &token, state(&[a, b, c], 2, None)).await;
    sqlx::query("UPDATE tracks SET visibility = 'private' WHERE id = $1").bind(a).execute(&app.state.db).await.unwrap();

    let got: PlayerStateResponse = app.get("/me/queue", &token).await.parse();
    assert_eq!(queue_ids(&got), vec![b, c]);
    assert_eq!(got.state.map(|s| s.idx), Some(1));
    assert_eq!(got.tracks.iter().map(|t| t.id.0).collect::<Vec<_>>(), vec![b, c]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn invalid_state_is_422(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let a = track(&app, &me, "Satu", "public").await;
    assert_eq!(put(&app, &token, state(&[a], 1, None)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(put(&app, &token, state(&vec![a; 501], 0, None)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(put(&app, &token, state(&vec![a; 500], 499, None)).await.status, StatusCode::OK);
}
