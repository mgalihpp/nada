mod common;

use api_types::{AddTracksResponse, CategoryPage, Me, Playlist, Visibility};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::{Resp, TestApp};
use serde_json::{json, Value};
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

async fn track(app: &TestApp, owner: &Me, title: &str, visibility: &str) -> Uuid {
    let artist = artist(app, &format!("Artis {title}")).await;
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms, cover_key)
         VALUES ($1, $2, $3, $4, 'ready', $5, $5 = 'public', 100000, $6)",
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

async fn send(app: &TestApp, method: Method, path: &str, token: &str, body: Value) -> Resp {
    app.req(method, path, Some(token), Some(body)).await
}

async fn create(app: &TestApp, token: &str, body: Value) -> Playlist {
    let res = send(app, Method::POST, "/playlists", token, body).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    res.parse()
}

fn order(p: &Playlist) -> Vec<Uuid> {
    p.tracks.iter().map(|t| t.track.id.0).collect()
}

async fn get(app: &TestApp, id: Uuid, token: &str) -> Resp {
    app.get(&format!("/playlists/{id}"), token).await
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn create_defaults_private_and_validates(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (_, other) = app.register("bima").await;
    let t1 = track(&app, &me, "Satu", "private").await;
    let t2 = track(&app, &other, "Dua", "public").await;
    let secret = track(&app, &other, "Rahasia", "private").await;

    let p = create(&app, &token, json!({ "title": " Pagi ", "track_ids": [t1, t2, t1], "category": "galau" })).await;
    assert_eq!(p.playlist.title, "Pagi");
    assert_eq!(p.playlist.visibility, Visibility::Private);
    assert_eq!((order(&p), p.playlist.track_count, p.duration_ms), (vec![t1, t2], 2, 200_000));
    assert!(p.is_owner && !p.saved);
    assert_eq!(p.category.map(|c| c.slug), Some("galau".into()));
    assert!(p.tracks[0].position < p.tracks[1].position);
    assert_eq!(p.tracks[0].added_by.as_ref().map(|u| u.id), Some(me.id));

    assert_eq!(app.req(Method::POST, "/playlists", None, Some(json!({ "title": "x" }))).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(send(&app, Method::POST, "/playlists", &token, json!({ "title": "  " })).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let unknown = json!({ "title": "x", "category": "dangdut-koplo" });
    assert_eq!(send(&app, Method::POST, "/playlists", &token, unknown).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let leak = json!({ "title": "x", "track_ids": [secret] });
    assert_eq!(send(&app, Method::POST, "/playlists", &token, leak).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn private_playlist_is_hidden_and_unlisted_is_link_only(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let (admin_token, admin) = app.register("admin1").await;
    app.make_admin(&admin).await;
    let t = track(&app, &a, "Lagu", "public").await;

    let private = create(&app, &a_token, json!({ "title": "Rahasia", "track_ids": [t], "category": "galau" })).await;
    let private = private.playlist.id.0;
    assert_eq!(get(&app, private, &b_token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, private, &admin_token).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::GET, &format!("/playlists/{private}"), None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(get(&app, Uuid::now_v7(), &a_token).await.status, StatusCode::NOT_FOUND);

    let unlisted = create(&app, &a_token, json!({ "title": "Link", "visibility": "unlisted", "category": "galau" })).await;
    let public = create(&app, &a_token, json!({ "title": "Umum", "visibility": "public", "category": "galau" })).await;
    let seen: Playlist = get(&app, unlisted.playlist.id.0, &b_token).await.parse();
    assert!(!seen.is_owner);

    let page: CategoryPage = app.get("/categories/galau/tracks", &b_token).await.parse();
    let listed: Vec<Uuid> = page.playlists.iter().map(|p| p.id.0).collect();
    assert_eq!(listed, vec![public.playlist.id.0]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn tracks_inside_respect_track_visibility(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let (_, c) = app.register("citra").await;
    let a_public = track(&app, &a, "Umum", "public").await;
    let a_unlisted = track(&app, &a, "Link", "unlisted").await;
    let a_private = track(&app, &a, "Pribadi", "private").await;
    let hidden = track(&app, &c, "Disembunyikan", "public").await;
    sqlx::query("UPDATE tracks SET hidden = true WHERE id = $1").bind(hidden).execute(&app.state.db).await.unwrap();

    let p = create(&app, &a_token, json!({ "title": "Campur", "visibility": "public", "track_ids": [a_private, a_public, a_unlisted] })).await;
    assert_eq!((order(&p), p.playlist.mosaic.len()), (vec![a_private, a_public, a_unlisted], 3));
    let id = p.playlist.id.0;
    sqlx::query("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES ($1, $2, 99999)")
        .bind(id)
        .bind(hidden)
        .execute(&app.state.db)
        .await
        .unwrap();

    let seen: Playlist = get(&app, id, &b_token).await.parse();
    assert_eq!(order(&seen), vec![a_public, a_unlisted]);
    assert_eq!((seen.playlist.track_count, seen.playlist.mosaic.len(), seen.duration_ms), (2, 2, 200_000));
    let own: Playlist = get(&app, id, &a_token).await.parse();
    assert_eq!(own.playlist.track_count, 3);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn mosaic_is_four_distinct_covers_until_a_cover_is_uploaded(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let mut ids = Vec::new();
    for i in 0..6 {
        ids.push(track(&app, &me, &format!("Lagu {i}"), "public").await);
    }
    sqlx::query("UPDATE tracks SET cover_key = 'covers/shared/v1' WHERE id = ANY($1)")
        .bind(&ids[..2])
        .execute(&app.state.db)
        .await
        .unwrap();
    let p = create(&app, &token, json!({ "title": "Mosaik", "track_ids": ids })).await;
    let mosaic = &p.playlist.mosaic;
    assert_eq!(mosaic.len(), 4);
    assert!(mosaic[0].contains("covers/shared/v1/300"), "{mosaic:?}");
    assert!(mosaic[1].contains(&ids[2].to_string()), "first cover is deduped: {mosaic:?}");
    assert!(p.playlist.cover.is_none());

    let res = put_raw(&app, &format!("/playlists/{}/cover", p.playlist.id), Some(&token), png()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let with_cover: Playlist = res.parse();
    assert!(with_cover.playlist.cover.is_some());
    assert!(with_cover.playlist.mosaic.is_empty());
}

fn png() -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("cover.png");
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x3366cc:s=128x128", "-frames:v", "1"])
        .arg(&out)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    std::fs::read(out).unwrap()
}

async fn put_raw(app: &TestApp, path: &str, token: Option<&str>, body: Vec<u8>) -> Resp {
    let mut b = Request::builder().method(Method::PUT).uri(format!("/api/v1{path}"));
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    app.call(b.body(Body::from(body)).unwrap()).await
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn cover_upload_is_owner_only_and_needs_an_image(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, _) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let p = create(&app, &a_token, json!({ "title": "Umum", "visibility": "public" })).await;
    let path = format!("/playlists/{}/cover", p.playlist.id);
    assert_eq!(put_raw(&app, &path, Some(&b_token), png()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(put_raw(&app, &path, Some(&a_token), Vec::new()).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(put_raw(&app, &path, Some(&a_token), b"not an image".to_vec()).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(put_raw(&app, &path, None, png()).await.status, StatusCode::UNAUTHORIZED);

    let first: Playlist = put_raw(&app, &path, Some(&a_token), png()).await.parse();
    let second: Playlist = put_raw(&app, &path, Some(&a_token), png()).await.parse();
    assert_ne!(first.playlist.cover.map(|c| c.medium), second.playlist.cover.map(|c| c.medium));
    let prefixes: Vec<String> = std::fs::read_dir(app.state.config.media_dir.join(format!("covers/playlists/{}", p.playlist.id)))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(prefixes.len(), 1, "old cover removed: {prefixes:?}");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn edit_and_delete_are_owner_or_admin(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, _) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let (admin_token, admin) = app.register("admin1").await;
    app.make_admin(&admin).await;
    let p = create(&app, &a_token, json!({ "title": "Umum", "visibility": "public", "description": "lama" })).await;
    let private = create(&app, &a_token, json!({ "title": "Rahasia" })).await;
    let path = format!("/playlists/{}", p.playlist.id);

    assert_eq!(send(&app, Method::PATCH, &path, &b_token, json!({ "title": "Punyaku" })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.req(Method::DELETE, &path, Some(&b_token), None).await.status, StatusCode::FORBIDDEN);
    let private_path = format!("/playlists/{}", private.playlist.id);
    assert_eq!(send(&app, Method::PATCH, &private_path, &b_token, json!({ "title": "x" })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(send(&app, Method::PATCH, &path, &a_token, json!({ "title": "" })).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.req(Method::PATCH, &path, None, Some(json!({}))).await.status, StatusCode::UNAUTHORIZED);

    let edited: Playlist =
        send(&app, Method::PATCH, &path, &a_token, json!({ "title": "Baru", "description": "", "visibility": "unlisted", "category": "senang" }))
            .await
            .parse();
    assert_eq!((edited.playlist.title.as_str(), edited.description, edited.playlist.visibility), ("Baru", None, Visibility::Unlisted));
    assert_eq!(edited.category.map(|c| c.slug), Some("senang".into()));
    let cleared: Playlist = send(&app, Method::PATCH, &path, &a_token, json!({ "category": "" })).await.parse();
    assert_eq!((cleared.category, cleared.playlist.title.as_str()), (None, "Baru"));
    let by_admin: Playlist = send(&app, Method::PATCH, &path, &admin_token, json!({ "title": "Admin" })).await.parse();
    assert_eq!(by_admin.playlist.title, "Admin");

    assert_eq!(app.req(Method::PUT, &format!("/me/library/playlist/{}", p.playlist.id), Some(&b_token), None).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::DELETE, &path, Some(&a_token), None).await.status, StatusCode::OK);
    assert_eq!(get(&app, p.playlist.id.0, &a_token).await.status, StatusCode::NOT_FOUND);
    let saved: i64 = sqlx::query_scalar("SELECT count(*) FROM saved_items WHERE item_id = $1")
        .bind(p.playlist.id.0)
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(saved, 0);
    assert_eq!(app.req(Method::DELETE, &private_path, Some(&admin_token), None).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn adding_skips_duplicates_and_checks_tracks(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let t1 = track(&app, &a, "Satu", "public").await;
    let t2 = track(&app, &a, "Dua", "public").await;
    let t3 = track(&app, &b, "Tiga", "unlisted").await;
    let secret = track(&app, &b, "Rahasia", "private").await;
    let p = create(&app, &a_token, json!({ "title": "Umum", "visibility": "public" })).await;
    let path = format!("/playlists/{}/tracks", p.playlist.id);

    let res: AddTracksResponse = send(&app, Method::POST, &path, &a_token, json!({ "track_ids": [t1, t2] })).await.parse();
    assert_eq!((res.added.len(), res.skipped.len()), (2, 0));
    let res: AddTracksResponse = send(&app, Method::POST, &path, &a_token, json!({ "track_ids": [t2, t3, t3] })).await.parse();
    assert_eq!(res.added.iter().map(|t| t.0).collect::<Vec<_>>(), vec![t3]);
    assert_eq!(res.skipped.iter().map(|t| t.0).collect::<Vec<_>>(), vec![t2]);
    let now: Playlist = get(&app, p.playlist.id.0, &a_token).await.parse();
    assert_eq!(order(&now), vec![t1, t2, t3]);
    assert!(now.playlist.updated_at > p.playlist.updated_at);

    assert_eq!(send(&app, Method::POST, &path, &a_token, json!({ "track_ids": [secret] })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(send(&app, Method::POST, &path, &a_token, json!({ "track_ids": [Uuid::now_v7()] })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(send(&app, Method::POST, &path, &a_token, json!({ "track_ids": [] })).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(send(&app, Method::POST, &path, &b_token, json!({ "track_ids": [t3] })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.req(Method::POST, &path, None, Some(json!({ "track_ids": [t1] }))).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn removing_then_undo_restores_the_old_spot(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let t: Vec<Uuid> = [track(&app, &a, "Satu", "public").await, track(&app, &a, "Dua", "public").await, track(&app, &a, "Tiga", "public").await].into();
    let p = create(&app, &a_token, json!({ "title": "Umum", "visibility": "public", "track_ids": t })).await;
    let path = format!("/playlists/{}/tracks", p.playlist.id);
    let old_position = p.tracks[1].position;

    assert_eq!(send(&app, Method::DELETE, &path, &b_token, json!({ "track_ids": [t[1]] })).await.status, StatusCode::FORBIDDEN);
    assert_eq!(send(&app, Method::DELETE, &path, &a_token, json!({ "track_ids": [] })).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let removed: Playlist = send(&app, Method::DELETE, &path, &a_token, json!({ "track_ids": [t[1]] })).await.parse();
    assert_eq!(order(&removed), vec![t[0], t[2]]);

    let bad = json!({ "track_ids": [t[1]], "positions": [1.0, 2.0] });
    assert_eq!(send(&app, Method::POST, &path, &a_token, bad).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let undo = json!({ "track_ids": [t[1]], "positions": [old_position] });
    let res: AddTracksResponse = send(&app, Method::POST, &path, &a_token, undo).await.parse();
    assert_eq!(res.added.len(), 1);
    let restored: Playlist = get(&app, p.playlist.id.0, &a_token).await.parse();
    assert_eq!(order(&restored), t);
    assert_eq!(restored.tracks[1].position, old_position);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn reorder_moves_one_track_and_survives_many_moves(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let mut t = Vec::new();
    for i in 0..3 {
        t.push(track(&app, &a, &format!("Lagu {i}"), "public").await);
    }
    let p = create(&app, &a_token, json!({ "title": "Umum", "visibility": "public", "track_ids": t })).await;
    let path = format!("/playlists/{}/tracks/reorder", p.playlist.id);

    let moved: Playlist = send(&app, Method::PATCH, &path, &a_token, json!({ "track_id": t[2], "after": null })).await.parse();
    assert_eq!(order(&moved), vec![t[2], t[0], t[1]]);
    let moved: Playlist = send(&app, Method::PATCH, &path, &a_token, json!({ "track_id": t[2], "after": t[0] })).await.parse();
    assert_eq!(order(&moved), vec![t[0], t[2], t[1]]);

    for i in 0..70 {
        let mover = if i % 2 == 0 { t[1] } else { t[2] };
        let res = send(&app, Method::PATCH, &path, &a_token, json!({ "track_id": mover, "after": t[0] })).await;
        let now: Playlist = res.parse();
        assert_eq!(order(&now)[..2], [t[0], mover], "move {i}");
    }
    let last: Playlist = get(&app, p.playlist.id.0, &a_token).await.parse();
    assert!(last.tracks.windows(2).all(|w| w[1].position - w[0].position >= nada_core::playlists::MIN_GAP), "renumbered");

    let stranger = json!({ "track_id": Uuid::now_v7(), "after": null });
    assert_eq!(send(&app, Method::PATCH, &path, &a_token, stranger).await.status, StatusCode::NOT_FOUND);
    let to_self = json!({ "track_id": t[0], "after": t[0] });
    assert_eq!(send(&app, Method::PATCH, &path, &a_token, to_self).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let by_other = json!({ "track_id": t[0], "after": null });
    assert_eq!(send(&app, Method::PATCH, &path, &b_token, by_other).await.status, StatusCode::FORBIDDEN);
}
