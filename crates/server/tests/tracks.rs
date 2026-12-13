mod common;

use api_types::{Me, Page, Playback, TrackDetail, TrackSummary};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::TestApp;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

/// Inserts a ready track with both renditions on disk.
async fn seed(app: &TestApp, owner: &Me, title: &str, visibility: &str) -> Uuid {
    let artist: Uuid = sqlx::query_scalar(
        "INSERT INTO artists (id, name, name_normalized, slug) VALUES ($1, 'Kala Biru', 'kala biru', 'kala-biru')
         ON CONFLICT (name_normalized) DO UPDATE SET name = artists.name RETURNING id",
    )
    .bind(Uuid::now_v7())
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    let id = Uuid::now_v7();
    let (k128, k256) = (format!("audio/{id}/128.m4a"), format!("audio/{id}/256.m4a"));
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms,
                             audio_128_key, audio_256_key, original_key, waveform, lyrics_lrc)
         VALUES ($1, $2, $3, $4, 'ready', $5, $5 = 'public', 213000, $6, $7, $8, '[1,2,255]', '[00:01.00] halo')",
    )
    .bind(id)
    .bind(title)
    .bind(artist)
    .bind(owner.id.0)
    .bind(visibility)
    .bind(&k128)
    .bind(&k256)
    .bind(format!("originals/{}/{id}", owner.id))
    .execute(&app.state.db)
    .await
    .unwrap();
    for key in [k128, k256, format!("originals/{}/{id}", owner.id)] {
        app.state.store().save(&key, b"audio").await.unwrap();
    }
    id
}

fn ids(page: &Page<TrackSummary>) -> Vec<Uuid> {
    page.items.iter().map(|t| t.id.0).collect()
}

fn png(dir: &std::path::Path) -> Vec<u8> {
    let out = dir.join("cover.png");
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x3366cc:s=128x128", "-frames:v", "1"])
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

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn listing_hides_other_peoples_private_and_unlisted(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let public = seed(&app, &a, "Publik", "public").await;
    let private = seed(&app, &a, "Rahasia", "private").await;
    let unlisted = seed(&app, &a, "Link saja", "unlisted").await;
    let mine = seed(&app, &b, "Punya Bima", "private").await;

    let page: Page<TrackSummary> = app.get("/tracks", &b_token).await.parse();
    assert_eq!(ids(&page), vec![mine, public]);
    let page: Page<TrackSummary> = app.get("/tracks", &a_token).await.parse();
    assert_eq!(ids(&page), vec![unlisted, private, public]);

    assert_eq!(app.get(&format!("/tracks/{private}"), &b_token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&format!("/tracks/{private}/playback"), &b_token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&format!("/tracks/{unlisted}"), &b_token).await.status, StatusCode::OK);
    let own: TrackDetail = app.get(&format!("/tracks/{private}"), &a_token).await.parse();
    assert!(own.is_owner);

    let admin_token = {
        let (t, admin) = app.register("admin1").await;
        app.make_admin(&admin).await;
        t
    };
    assert_eq!(app.get(&format!("/tracks/{private}"), &admin_token).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::GET, "/tracks", None, None).await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn listing_pages_sorts_and_filters(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let t1 = seed(&app, &me, "Satu", "public").await;
    let t2 = seed(&app, &me, "Dua", "public").await;
    let t3 = seed(&app, &me, "Tiga", "public").await;
    sqlx::query("UPDATE tracks SET play_count = 9, category_id = (SELECT id FROM categories WHERE slug = 'galau') WHERE id = $1")
        .bind(t1)
        .execute(&app.state.db)
        .await
        .unwrap();

    let first: Page<TrackSummary> = app.get("/tracks?limit=2", &token).await.parse();
    assert_eq!(ids(&first), vec![t3, t2]);
    let cursor = first.next_cursor.expect("second page");
    let second: Page<TrackSummary> = app.get(&format!("/tracks?limit=2&cursor={cursor}"), &token).await.parse();
    assert_eq!((ids(&second), second.next_cursor), (vec![t1], None));

    let popular: Page<TrackSummary> = app.get("/tracks?sort=popular&limit=1", &token).await.parse();
    assert_eq!(ids(&popular), vec![t1]);
    let next: Page<TrackSummary> =
        app.get(&format!("/tracks?sort=popular&limit=1&cursor={}", popular.next_cursor.unwrap()), &token).await.parse();
    assert_eq!(ids(&next), vec![t3]);

    let galau: Page<TrackSummary> = app.get("/tracks?category=galau", &token).await.parse();
    assert_eq!(ids(&galau), vec![t1]);
    assert_eq!(app.get("/tracks?sort=acak", &token).await.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn patch_resolves_artist_album_category_and_search(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let t1 = seed(&app, &me, "Satu", "private").await;
    let t2 = seed(&app, &me, "Dua", "private").await;

    let body = json!({"title": "Senja di Braga", "artist": "Sora Senandika", "album": "Pagi", "category": "santai", "track_no": 2});
    let res = app.req(Method::PATCH, &format!("/tracks/{t1}"), Some(&token), Some(body)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let d: TrackDetail = res.parse();
    assert_eq!((d.track.title.as_str(), d.track.artist.name.as_str(), d.track_no), ("Senja di Braga", "Sora Senandika", Some(2)));
    assert_eq!(d.track.album.as_ref().unwrap().title, "Pagi");
    assert_eq!(d.track.category.as_ref().unwrap().slug, "santai");

    let d2: TrackDetail = app
        .req(Method::PATCH, &format!("/tracks/{t2}"), Some(&token), Some(json!({"artist": "  sora   SENANDIKA ", "album": "pagi"})))
        .await
        .parse();
    assert_eq!(d2.track.artist.id, d.track.artist.id, "artist deduped by name key");
    assert_eq!(d2.track.album.as_ref().unwrap().id, d.track.album.as_ref().unwrap().id, "album deduped per artist");

    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM tracks WHERE search_vector @@ to_tsquery('simple', 'braga')")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(found, 1);

    let cleared: TrackDetail =
        app.req(Method::PATCH, &format!("/tracks/{t1}"), Some(&token), Some(json!({"album": "", "category": ""}))).await.parse();
    assert!(cleared.track.album.is_none() && cleared.track.category.is_none());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn patch_rules_and_permissions(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (other, _) = app.register("bima").await;
    let t = seed(&app, &me, "Satu", "unlisted").await;
    let path = format!("/tracks/{t}");

    let res = app.req(Method::PATCH, &path, Some(&token), Some(json!({"visibility": "public"}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["error"]["fields"][0]["field"], "rights_confirmed");
    let res = app.req(Method::PATCH, &path, Some(&token), Some(json!({"visibility": "public", "rights_confirmed": true}))).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(app.req(Method::PATCH, &path, Some(&token), Some(json!({"category": "nggak-ada"}))).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.req(Method::PATCH, &path, Some(&token), Some(json!({"lyrics_lrc": "bukan lrc"}))).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    assert_eq!(app.req(Method::PATCH, &path, Some(&other), Some(json!({"title": "x"}))).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.req(Method::PATCH, &path, None, Some(json!({"title": "x"}))).await.status, StatusCode::UNAUTHORIZED);
    let missing = format!("/tracks/{}", Uuid::now_v7());
    assert_eq!(app.req(Method::PATCH, &missing, Some(&token), Some(json!({"title": "x"}))).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn delete_removes_row_and_files(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (other, _) = app.register("bima").await;
    let t = seed(&app, &me, "Satu", "public").await;
    let path = format!("/tracks/{t}");

    assert_eq!(app.req(Method::DELETE, &path, None, None).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.req(Method::DELETE, &path, Some(&other), None).await.status, StatusCode::FORBIDDEN);
    assert_eq!(app.req(Method::DELETE, &path, Some(&token), None).await.status, StatusCode::OK);
    assert_eq!(app.get(&path, &token).await.status, StatusCode::NOT_FOUND);
    assert!(app.state.store().open(&format!("audio/{t}/128.m4a")).await.is_err());
    assert!(app.state.store().open(&format!("originals/{}/{t}", me.id)).await.is_err());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn playback_follows_quality_and_needs_ready(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let t = seed(&app, &me, "Satu", "private").await;

    let p: Playback = app.get(&format!("/tracks/{t}/playback"), &token).await.parse();
    assert_eq!((p.bitrate_kbps, p.duration_ms, p.format.as_str()), (128, 213000, "aac"));
    assert!(p.url.contains(&format!("/media/audio/{t}/128.m4a?exp=")) && p.url.contains("&sig="));
    let media_path = p.url.strip_prefix(&app.state.config.public_base_url).unwrap();
    let res = app.call(Request::builder().uri(media_path).body(Body::empty()).unwrap()).await;
    assert_eq!((res.status, res.body.as_slice()), (StatusCode::OK, b"audio".as_slice()));

    sqlx::query("INSERT INTO user_settings (user_id, audio_quality) VALUES ($1, 'high')
         ON CONFLICT (user_id) DO UPDATE SET audio_quality = 'high'")
        .bind(me.id.0)
        .execute(&app.state.db)
        .await
        .unwrap();
    let p: Playback = app.get(&format!("/tracks/{t}/playback"), &token).await.parse();
    assert_eq!(p.bitrate_kbps, 256);

    sqlx::query("UPDATE tracks SET status = 'processing' WHERE id = $1").bind(t).execute(&app.state.db).await.unwrap();
    let res = app.get(&format!("/tracks/{t}/playback"), &token).await;
    assert_eq!((res.status, res.json()["error"]["code"].as_str()), (StatusCode::CONFLICT, Some("track_not_ready")));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn lyrics_and_waveform(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (other, _) = app.register("bima").await;
    let t = seed(&app, &me, "Satu", "private").await;

    let lyrics: api_types::Lyrics = app.get(&format!("/tracks/{t}/lyrics"), &token).await.parse();
    assert_eq!(lyrics.lines, vec![api_types::lrc::LyricLine { time_ms: 1000, text: "halo".into() }]);
    let wave: api_types::Waveform = app.get(&format!("/tracks/{t}/waveform"), &token).await.parse();
    assert_eq!(wave.peaks, vec![1, 2, 255]);
    assert_eq!(app.get(&format!("/tracks/{t}/lyrics"), &other).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&format!("/tracks/{t}/waveform"), &other).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn cover_replaces_previous_version(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (other, _) = app.register("bima").await;
    let t = seed(&app, &me, "Satu", "public").await;
    let dir = tempfile::tempdir().unwrap();
    let image = png(dir.path());
    let path = format!("/tracks/{t}/cover");

    assert_eq!(put_raw(&app, &path, None, image.clone()).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(put_raw(&app, &path, Some(&other), image.clone()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(put_raw(&app, &path, Some(&token), b"bukan gambar".to_vec()).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    let first: TrackDetail = put_raw(&app, &path, Some(&token), image.clone()).await.parse();
    assert!(first.track.cover.as_ref().unwrap().color.is_some());
    let old_prefix: String = sqlx::query_scalar("SELECT cover_key FROM tracks WHERE id = $1").bind(t).fetch_one(&app.state.db).await.unwrap();
    assert!(app.state.store().open(&format!("{old_prefix}/640.jpg")).await.is_ok());

    put_raw(&app, &path, Some(&token), image).await;
    let new_prefix: String = sqlx::query_scalar("SELECT cover_key FROM tracks WHERE id = $1").bind(t).fetch_one(&app.state.db).await.unwrap();
    assert_ne!(new_prefix, old_prefix);
    assert!(app.state.store().open(&format!("{old_prefix}/640.jpg")).await.is_err());
    assert!(app.state.store().open(&format!("{new_prefix}/64.jpg")).await.is_ok());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn patch_sets_the_album_year(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let t = seed(&app, &me, "Satu", "private").await;
    let path = format!("/tracks/{t}");

    let d: TrackDetail =
        app.req(Method::PATCH, &path, Some(&token), Some(json!({"artist": "Sora", "album": "Pagi", "year": 2019}))).await.parse();
    assert_eq!(d.album_year, Some(2019));
    // Same album, only the year changes.
    let d: TrackDetail = app.req(Method::PATCH, &path, Some(&token), Some(json!({"year": 2021}))).await.parse();
    assert_eq!(d.album_year, Some(2021));
    // Editing something else keeps the year.
    let d: TrackDetail = app.req(Method::PATCH, &path, Some(&token), Some(json!({"title": "Dua"}))).await.parse();
    assert_eq!(d.album_year, Some(2021));

    let res = app.req(Method::PATCH, &path, Some(&token), Some(json!({"year": 20}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["error"]["fields"][0]["field"], "year");
}
