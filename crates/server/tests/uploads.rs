mod common;

use api_types::{Page, Playback, TrackDetail, TrackStatus, UploadSession, UploadStatus, Waveform};
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::TestApp;
use nada_worker::WorkerConfig;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn worker(app: &TestApp) -> WorkerConfig {
    WorkerConfig {
        db: app.state.db.clone(),
        storage: app.state.storage.clone(),
        ffmpeg: "ffmpeg".into(),
        ffprobe: "ffprobe".into(),
        concurrency: 1,
    }
}

/// An 8-second 440 Hz tone with an embedded title tag, encoded by the local ffmpeg.
fn sine_mp3(dir: &std::path::Path) -> Vec<u8> {
    let out = dir.join("tone.mp3");
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=440:duration=8"])
        .args(["-metadata", "title=Judul dari Tag", "-metadata", "album=Album Tag"])
        .arg(&out)
        .status()
        .unwrap()
        .success();
    assert!(ok, "ffmpeg must be on PATH");
    std::fs::read(out).unwrap()
}

async fn put_raw(app: &TestApp, path: &str, token: Option<&str>, body: Vec<u8>) -> common::Resp {
    let mut b = Request::builder().method(Method::PUT).uri(format!("/api/v1{path}"));
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    app.call(b.body(Body::from(body)).unwrap()).await
}

async fn start(app: &TestApp, token: &str, name: &str, size: usize) -> UploadSession {
    let res = app
        .req(Method::POST, "/uploads", Some(token), Some(json!({"filename": name, "size_bytes": size, "mime": "audio/mpeg"})))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    res.parse()
}

/// Creates a session, sends the bytes, and completes with `meta`.
async fn upload(app: &TestApp, token: &str, bytes: Vec<u8>, meta: serde_json::Value) -> UploadSession {
    let s = start(app, token, "Lagu Saya.mp3", bytes.len()).await;
    let res = put_raw(app, &format!("/uploads/{}/file", s.id), Some(token), bytes).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let res = app.req(Method::POST, &format!("/uploads/{}/complete", s.id), Some(token), Some(meta)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let status: UploadStatus = res.parse();
    assert_eq!(status.status, TrackStatus::Processing);
    s
}

/// Claims the next job and runs it the way the worker loop does.
async fn run_next_job(app: &TestApp) {
    let job = nada_db::jobs::claim(&app.state.db).await.unwrap().expect("a queued job");
    nada_worker::run_job(&worker(app), job).await;
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn upload_flow_end_to_end(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let dir = tempfile::tempdir().unwrap();
    let s = upload(&app, &token, sine_mp3(dir.path()), json!({"artist": "Kala Biru", "category": "santai", "lyrics_lrc": "[00:01.00] halo"})).await;

    let started = std::time::Instant::now();
    run_next_job(&app).await;
    let took = started.elapsed();

    let job: (String, i32) = sqlx::query_as("SELECT status, attempts FROM jobs").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(job, ("done".into(), 1));
    let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
    assert_eq!(status.status, TrackStatus::Ready, "{:?}", status.fail_reason);
    let track = status.track.expect("ready upload carries its track");
    assert!((7_900..=8_200).contains(&track.duration_ms), "duration {}", track.duration_ms);
    assert_eq!(track.title, "Judul dari Tag", "tag fills the title the user left empty");
    assert_eq!(track.artist.name, "Kala Biru", "typed artist wins");
    assert_eq!(track.album.as_ref().unwrap().title, "Album Tag");
    assert_eq!(track.category.as_ref().unwrap().slug, "santai");
    assert!(track.has_lyrics);

    let keys: (Option<String>, Option<String>) =
        sqlx::query_as("SELECT audio_128_key, audio_256_key FROM tracks WHERE id = $1").bind(s.track_id.0).fetch_one(&app.state.db).await.unwrap();
    for key in [keys.0.unwrap(), keys.1.unwrap()] {
        let path = app.state.store().local_path(&key).unwrap();
        let probe = nada_media::probe::probe("ffprobe", &path).await.unwrap();
        assert_eq!(probe.codec, "aac", "{key}");
    }
    let wave: Waveform = app.get(&format!("/tracks/{}/waveform", s.track_id), &token).await.parse();
    assert_eq!(wave.peaks.len(), 200);
    assert!(wave.peaks.iter().any(|p| *p > 200));

    let p: Playback = app.get(&format!("/tracks/{}/playback", s.track_id), &token).await.parse();
    let media = p.url.strip_prefix(&app.state.config.public_base_url).unwrap();
    let res = app.call(Request::builder().uri(media).header(header::RANGE, "bytes=0-99").body(Body::empty()).unwrap()).await;
    assert_eq!((res.status, res.body.len()), (StatusCode::PARTIAL_CONTENT, 100));

    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM tracks WHERE search_vector @@ to_tsquery('simple', 'biru')")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(found, 1);
    assert!(took.as_secs() < 30, "8 s tone took {took:?}");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn every_accepted_format_processes_and_embedded_art_becomes_the_cover(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let dir = tempfile::tempdir().unwrap();
    let ffmpeg = |args: &[&str]| assert!(std::process::Command::new("ffmpeg").args(["-v", "error", "-y"]).args(args).status().unwrap().success());
    let at = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    ffmpeg(&["-f", "lavfi", "-i", "color=c=red:s=100x100", "-frames:v", "1", &at("c.png")]);
    ffmpeg(&["-f", "lavfi", "-i", "sine=duration=6", &at("plain.mp3")]);
    let art = at("tone.mp3");
    ffmpeg(&["-i", &at("plain.mp3"), "-i", &at("c.png"), "-map", "0:a", "-map", "1:v", "-c:a", "copy", "-c:v", "png", "-disposition:v", "attached_pic", "-id3v2_version", "3", &art]);

    for ext in ["mp3", "m4a", "flac", "ogg", "wav"] {
        let file = at(&format!("tone.{ext}"));
        if ext != "mp3" {
            ffmpeg(&["-f", "lavfi", "-i", "sine=duration=6", &file]);
        }
        let bytes = std::fs::read(&file).unwrap();
        let s = start(&app, &token, &format!("lagu.{ext}"), bytes.len()).await;
        put_raw(&app, &format!("/uploads/{}/file", s.id), Some(&token), bytes).await;
        app.req(Method::POST, &format!("/uploads/{}/complete", s.id), Some(&token), Some(json!({}))).await;
        run_next_job(&app).await;
        let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
        assert_eq!(status.status, TrackStatus::Ready, "{ext}: {:?}", status.fail_reason);
        let track = status.track.unwrap();
        assert!((5_900..=6_200).contains(&track.duration_ms), "{ext}: {}", track.duration_ms);
        assert_eq!(track.cover.is_some(), ext == "mp3", "{ext}: only the mp3 carries a picture");
    }
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn fake_audio_fails_with_reason_and_can_be_retried(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let fake = "ini bukan lagu, cuma teks yang diganti namanya jadi .mp3\n".repeat(40).into_bytes();
    let s = upload(&app, &token, fake, json!({})).await;

    run_next_job(&app).await;
    let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
    assert_eq!(status.status, TrackStatus::Failed);
    assert!(status.fail_reason.as_deref().unwrap().contains("bukan audio"), "{:?}", status.fail_reason);
    let job: (String, i32) = sqlx::query_as("SELECT status, attempts FROM jobs").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(job, ("done".into(), 1), "a fake file is not retried with backoff");
    let detail: TrackDetail = app.get(&format!("/tracks/{}", s.track_id), &token).await.parse();
    assert_eq!(detail.fail_reason, status.fail_reason);

    let res = app.req(Method::POST, &format!("/uploads/{}/retry", s.id), Some(&token), None).await;
    let retried: UploadStatus = res.parse();
    assert_eq!((retried.status, retried.fail_reason), (TrackStatus::Processing, None));
    let queued: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status = 'queued'").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(queued, 1);
    let res = app.req(Method::POST, &format!("/uploads/{}/retry", s.id), Some(&token), None).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "only failed uploads retry");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn too_short_audio_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("short.wav");
    assert!(std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=duration=2"])
        .arg(&out)
        .status()
        .unwrap()
        .success());
    let s = upload(&app, &token, std::fs::read(out).unwrap(), json!({})).await;
    let outcome = nada_worker::process_track(&worker(&app), s.track_id).await.unwrap();
    assert!(matches!(outcome, nada_worker::Outcome::Rejected(r) if r.contains("terlalu pendek")));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn transient_failures_back_off_then_fail_the_track(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let dir = tempfile::tempdir().unwrap();
    let s = upload(&app, &token, sine_mp3(dir.path()), json!({})).await;
    let broken = WorkerConfig { ffmpeg: "ffmpeg-yang-tidak-ada".into(), ..worker(&app) };

    for attempt in 1..=3 {
        sqlx::query("UPDATE jobs SET run_after = now()").execute(&app.state.db).await.unwrap();
        let job = nada_db::jobs::claim(&app.state.db).await.unwrap().expect("job is queued again");
        assert_eq!(job.attempts, attempt);
        nada_worker::run_job(&broken, job).await;
        if attempt < 3 {
            assert!(nada_db::jobs::claim(&app.state.db).await.unwrap().is_none(), "retry waits for its backoff");
            let wait: f64 = sqlx::query_scalar("SELECT extract(epoch FROM run_after - now())::float8 FROM jobs")
                .fetch_one(&app.state.db)
                .await
                .unwrap();
            let expected = nada_core::uploads::retry_delay(attempt).as_secs_f64();
            assert!((expected - 5.0..=expected).contains(&wait), "attempt {attempt}: waits {wait} s, expected {expected} s");
            let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
            assert_eq!(status.status, TrackStatus::Processing, "track stays processing between retries");
        }
    }
    let job: (String, i32) = sqlx::query_as("SELECT status, attempts FROM jobs").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(job, ("failed".into(), 3));
    let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
    assert_eq!(status.status, TrackStatus::Failed);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn running_job_of_a_dead_worker_is_requeued_until_attempts_run_out(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let s = upload(&app, &token, vec![1, 2, 3, 4], json!({})).await;
    let stale = |attempts: i32| {
        sqlx::query("UPDATE jobs SET status = 'running', attempts = $1, locked_at = now() - interval '1 hour'").bind(attempts)
    };
    let requeue = || nada_db::jobs::requeue_stale(&app.state.db, std::time::Duration::from_secs(600), 3, "gagal");

    stale(1).execute(&app.state.db).await.unwrap();
    assert!(nada_db::jobs::claim(&app.state.db).await.unwrap().is_none());
    assert_eq!(requeue().await.unwrap(), 1);
    let job = nada_db::jobs::claim(&app.state.db).await.unwrap().expect("requeued");
    assert_eq!(job.attempts, 2);

    stale(3).execute(&app.state.db).await.unwrap();
    assert_eq!(requeue().await.unwrap(), 0);
    let job_status: String = sqlx::query_scalar("SELECT status FROM jobs").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(job_status, "failed");
    let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
    assert_eq!((status.status, status.fail_reason.as_deref()), (TrackStatus::Failed, Some("gagal")));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn refresh_stats_job_runs(pool: PgPool) {
    let app = TestApp::new(pool).await;
    assert!(nada_db::jobs::enqueue_unless_pending(&app.state.db, api_types::JobKind::RefreshStats).await.unwrap());
    assert!(!nada_db::jobs::enqueue_unless_pending(&app.state.db, api_types::JobKind::RefreshStats).await.unwrap());
    run_next_job(&app).await;
    let status: String = sqlx::query_scalar("SELECT status FROM jobs").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(status, "done");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn file_over_the_limit_is_413(pool: PgPool) {
    let app = TestApp::with(pool, |c| c.upload_max_bytes = 1024).await;
    let (token, _) = app.register("ayu").await;
    let res = app
        .req(Method::POST, "/uploads", Some(&token), Some(json!({"filename": "a.mp3", "size_bytes": 2048, "mime": "audio/mpeg"})))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    let s = start(&app, &token, "a.mp3", 1000).await;
    let res = put_raw(&app, &format!("/uploads/{}/file", s.id), Some(&token), vec![7u8; 4096]).await;
    assert_eq!(res.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(app.state.store().open(&format!("tmp/uploads/{}.part", s.id)).await.is_err(), "partial file removed");
    let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
    assert_eq!((status.status, status.bytes_received), (TrackStatus::Uploading, 0));
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn create_validates_and_limits_per_day(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    for body in [
        json!({"filename": "a.exe", "size_bytes": 10, "mime": "audio/mpeg"}),
        json!({"filename": "a.mp3", "size_bytes": 0, "mime": "audio/mpeg"}),
        json!({"filename": "a.mp3", "size_bytes": 10, "mime": "text/plain"}),
    ] {
        assert_eq!(app.req(Method::POST, "/uploads", Some(&token), Some(body)).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let s = start(&app, &token, "Pagi Hari.flac", 10).await;
    let detail: TrackDetail = app.get(&format!("/tracks/{}", s.track_id), &token).await.parse();
    assert_eq!((detail.track.title.as_str(), detail.track.status, detail.track.visibility), ("Pagi Hari", TrackStatus::Uploading, api_types::Visibility::Private));

    sqlx::query(
        "INSERT INTO tracks (id, title, uploader_id) SELECT gen_random_uuid(), 'x', $1 FROM generate_series(1, 49);
         ",
    )
    .bind(me.id.0)
    .execute(&app.state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO upload_sessions (id, user_id, track_id, filename, size_bytes, mime, expires_at)
         SELECT gen_random_uuid(), $1, id, 'x.mp3', 10, 'audio/mpeg', now() + interval '1 day' FROM tracks WHERE title = 'x'",
    )
    .bind(me.id.0)
    .execute(&app.state.db)
    .await
    .unwrap();
    let res = app.req(Method::POST, "/uploads", Some(&token), Some(json!({"filename": "a.mp3", "size_bytes": 10, "mime": ""}))).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(res.headers.get(header::RETRY_AFTER).is_some());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn complete_checks_size_and_metadata(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let s = start(&app, &token, "a.mp3", 100).await;
    let path = format!("/uploads/{}/complete", s.id);
    assert_eq!(app.req(Method::POST, &path, Some(&token), Some(json!({}))).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    put_raw(&app, &format!("/uploads/{}/file", s.id), Some(&token), vec![1u8; 100]).await;
    let res = app.req(Method::POST, &path, Some(&token), Some(json!({"visibility": "public"}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app.req(Method::POST, &path, Some(&token), Some(json!({"category": "nggak-ada"}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(app.req(Method::POST, &path, Some(&token), Some(json!({"title": "Oke"}))).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::POST, &path, Some(&token), Some(json!({}))).await.status, StatusCode::CONFLICT);
    let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE kind = 'process_track'").fetch_one(&app.state.db).await.unwrap();
    assert_eq!(jobs, 1);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn every_write_needs_login_and_ownership(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let (other, _) = app.register("bima").await;
    let s = start(&app, &token, "a.mp3", 4).await;
    let id = s.id;

    let res = app.req(Method::POST, "/uploads", None, Some(json!({"filename": "a.mp3", "size_bytes": 4, "mime": ""}))).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    for (path, method) in [
        (format!("/uploads/{id}/file"), Method::PUT),
        (format!("/uploads/{id}/cover"), Method::PUT),
        (format!("/uploads/{id}/complete"), Method::POST),
        (format!("/uploads/{id}/retry"), Method::POST),
        (format!("/uploads/{id}"), Method::DELETE),
        (format!("/uploads/{id}"), Method::GET),
    ] {
        let body = (method == Method::POST).then(|| json!({}));
        assert_eq!(app.req(method.clone(), &path, None, body.clone()).await.status, StatusCode::UNAUTHORIZED, "{method} {path}");
        let res = if method == Method::PUT {
            put_raw(&app, &path, Some(&other), vec![1, 2, 3, 4]).await
        } else {
            app.req(method.clone(), &path, Some(&other), body).await
        };
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{method} {path}");
    }
    assert_eq!(app.req(Method::GET, "/me/uploads", None, None).await.status, StatusCode::UNAUTHORIZED);
    let missing = format!("/uploads/{}", Uuid::now_v7());
    assert_eq!(app.get(&missing, &token).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn cancel_removes_rows_and_files(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let s = start(&app, &token, "a.mp3", 4).await;
    put_raw(&app, &format!("/uploads/{}/file", s.id), Some(&token), vec![1, 2, 3, 4]).await;
    let original = format!("originals/{}/{}", me.id, s.track_id);
    assert!(app.state.store().open(&original).await.is_ok());

    assert_eq!(app.req(Method::DELETE, &format!("/uploads/{}", s.id), Some(&token), None).await.status, StatusCode::OK);
    assert_eq!(app.get(&format!("/uploads/{}", s.id), &token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&format!("/tracks/{}", s.track_id), &token).await.status, StatusCode::NOT_FOUND);
    assert!(app.state.store().open(&original).await.is_err());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn upload_cover_is_used_and_list_is_newest_first(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let (other, _) = app.register("bima").await;
    let first = start(&app, &token, "satu.mp3", 4).await;
    let second = start(&app, &token, "dua.mp3", 4).await;

    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("c.png");
    assert!(std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "color=c=red:s=100x100", "-frames:v", "1"])
        .arg(&png)
        .status()
        .unwrap()
        .success());
    let res = put_raw(&app, &format!("/uploads/{}/cover", first.id), Some(&token), std::fs::read(&png).unwrap()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let detail: TrackDetail = app.get(&format!("/tracks/{}", first.track_id), &token).await.parse();
    assert!(detail.track.cover.is_some());

    let page: Page<UploadStatus> = app.get("/me/uploads?limit=1", &token).await.parse();
    assert_eq!(page.items[0].id, second.id);
    let next: Page<UploadStatus> = app.get(&format!("/me/uploads?limit=1&cursor={}", page.next_cursor.unwrap()), &token).await.parse();
    assert_eq!((next.items[0].id, next.next_cursor), (first.id, None));
    let theirs: Page<UploadStatus> = app.get("/me/uploads", &other).await.parse();
    assert!(theirs.items.is_empty());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn cleanup_removes_abandoned_uploads(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let stale = start(&app, &token, "a.mp3", 4).await;
    let fresh = start(&app, &token, "b.mp3", 4).await;
    put_raw(&app, &format!("/uploads/{}/file", stale.id), Some(&token), vec![1, 2, 3, 4]).await;
    sqlx::query("UPDATE upload_sessions SET expires_at = now() - interval '1 minute' WHERE id = $1")
        .bind(stale.id.0)
        .execute(&app.state.db)
        .await
        .unwrap();

    nada_worker::cleanup_uploads(&worker(&app)).await.unwrap();
    assert_eq!(app.get(&format!("/uploads/{}", stale.id), &token).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.get(&format!("/uploads/{}", fresh.id), &token).await.status, StatusCode::OK);
    assert!(app.state.store().open(&format!("originals/{}/{}", me.id, stale.track_id)).await.is_err());
}

/// PRD target: a 5-minute song is ready within 60 s of the upload finishing. Slow (encodes a
/// 5-minute file), so run it on demand: `cargo test -p server --test uploads -- --ignored`.
#[ignore]
#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn five_minute_song_is_ready_within_60_seconds(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("long.mp3");
    assert!(std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=frequency=330:duration=300", "-f", "lavfi", "-i", "anoisesrc=d=300:a=0.05"])
        .args(["-filter_complex", "amix=inputs=2,aformat=channel_layouts=stereo", "-ar", "44100", "-b:a", "320k"])
        .arg(&out)
        .status()
        .unwrap()
        .success());
    let s = upload(&app, &token, std::fs::read(out).unwrap(), json!({})).await;

    let started = std::time::Instant::now();
    run_next_job(&app).await;
    let took = started.elapsed();
    eprintln!("5-minute song processed in {took:?}");

    let status: UploadStatus = app.get(&format!("/uploads/{}", s.id), &token).await.parse();
    assert_eq!(status.status, TrackStatus::Ready, "{:?}", status.fail_reason);
    assert!(took.as_secs() < 60, "took {took:?}");
}
