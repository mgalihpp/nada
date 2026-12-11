mod common;

use api_types::{Me, RecentSearch, SearchHit, SearchResults};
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

async fn album(app: &TestApp, artist: Uuid, title: &str) -> Uuid {
    sqlx::query_scalar("INSERT INTO albums (id, title, title_normalized, artist_id) VALUES ($1, $2, lower($2), $3) RETURNING id")
        .bind(Uuid::now_v7())
        .bind(title)
        .bind(artist)
        .fetch_one(&app.state.db)
        .await
        .unwrap()
}

struct Seed<'a> {
    owner: &'a Me,
    title: &'a str,
    artist: Uuid,
    album: Option<Uuid>,
    visibility: &'a str,
    lyrics: Option<&'a str>,
}

async fn track(app: &TestApp, s: Seed<'_>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, album_id, uploader_id, status, visibility, rights_confirmed, duration_ms, lyrics_lrc)
         VALUES ($1, $2, $3, $4, $5, 'ready', $6, $6 = 'public', 200000, $7)",
    )
    .bind(id)
    .bind(s.title)
    .bind(s.artist)
    .bind(s.album)
    .bind(s.owner.id.0)
    .bind(s.visibility)
    .bind(s.lyrics)
    .execute(&app.state.db)
    .await
    .unwrap();
    sqlx::query("SELECT refresh_track_search($1)").bind(id).execute(&app.state.db).await.unwrap();
    id
}

async fn simple(app: &TestApp, owner: &Me, artist_id: Uuid, title: &str, visibility: &str) -> Uuid {
    track(app, Seed { owner, title, artist: artist_id, album: None, visibility, lyrics: None }).await
}

async fn playlist(app: &TestApp, owner: &Me, title: &str, visibility: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO playlists (id, owner_id, title, visibility) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(owner.id.0)
        .bind(title)
        .bind(visibility)
        .execute(&app.state.db)
        .await
        .unwrap();
    id
}

async fn search(app: &TestApp, token: &str, query: &str) -> SearchResults {
    let res = app.get(&format!("/search?q={}", query.replace(' ', "%20")), token).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.json());
    res.parse()
}

fn track_ids(r: &SearchResults) -> Vec<Uuid> {
    r.tracks.items.iter().map(|t| t.id.0).collect()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn every_endpoint_needs_a_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let id = Uuid::now_v7();
    for (method, path) in [
        (Method::GET, "/search?q=senja".to_string()),
        (Method::GET, "/me/recent-searches".to_string()),
        (Method::POST, "/me/recent-searches".to_string()),
        (Method::DELETE, "/me/recent-searches".to_string()),
        (Method::DELETE, format!("/me/recent-searches/{id}")),
    ] {
        let res = app.req(method.clone(), &path, None, Some(json!({ "type": "query", "query": "x" }))).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{method} {path}");
    }
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn finds_by_title_artist_album_and_lyrics(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let kala = artist(&app, "Kala Biru").await;
    let bandung = album(&app, kala, "Langit Bandung").await;
    let senja = track(
        &app,
        Seed {
            owner: &me,
            title: "Senja di Braga",
            artist: kala,
            album: Some(bandung),
            visibility: "public",
            lyrics: Some("[00:01.00] hujan turun pelan\n[00:05.00] di jalan kenangan"),
        },
    )
    .await;
    let other = simple(&app, &me, artist(&app, "Sora").await, "Pagi Cerah", "public").await;

    let r = search(&app, &token, "senja").await;
    assert_eq!(track_ids(&r), vec![senja]);
    assert!(matches!(r.top, Some(SearchHit::Track(ref t)) if t.id.0 == senja));

    let r = search(&app, &token, "kala biru").await;
    assert_eq!(track_ids(&r), vec![senja]);
    assert_eq!(r.artists.items.iter().map(|a| a.id.0).collect::<Vec<_>>(), vec![kala]);
    assert!(matches!(r.top, Some(SearchHit::Artist(ref a)) if a.id.0 == kala));

    let r = search(&app, &token, "Bandung").await;
    assert_eq!(track_ids(&r), vec![senja]);
    assert_eq!(r.albums.items.iter().map(|a| a.id.0).collect::<Vec<_>>(), vec![bandung]);

    assert_eq!(track_ids(&search(&app, &token, "hujan turun").await), vec![senja]);
    assert_eq!(track_ids(&search(&app, &token, "cerah").await), vec![other]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn tolerates_typos_prefixes_and_accents(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let senja = simple(&app, &me, artist(&app, "Kala Biru").await, "Senja di Braga", "public").await;
    simple(&app, &me, artist(&app, "Sora").await, "Pagi Cerah", "public").await;

    assert_eq!(track_ids(&search(&app, &token, "senja brga").await), vec![senja]);
    assert_eq!(track_ids(&search(&app, &token, "senj").await), vec![senja]);
    assert_eq!(track_ids(&search(&app, &token, "Senjá di Br").await), vec![senja]);
    assert_eq!(track_ids(&search(&app, &token, "kala bir").await), vec![senja]);

    let empty = search(&app, &token, "   ").await;
    assert!(empty.tracks.items.is_empty() && empty.top.is_none());
    let syntax = search(&app, &token, "%26!:()").await;
    assert!(syntax.tracks.items.is_empty());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn other_peoples_private_items_never_show(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let (other_token, other) = app.register("bima").await;
    let secret_artist = artist(&app, "Rahasia Band").await;
    let secret_album = album(&app, secret_artist, "Rahasia Album").await;
    let secret = track(
        &app,
        Seed { owner: &other, title: "Rahasia Senja", artist: secret_artist, album: Some(secret_album), visibility: "private", lyrics: None },
    )
    .await;
    let unlisted = simple(&app, &other, artist(&app, "Lain").await, "Rahasia Link", "unlisted").await;
    let hidden = simple(&app, &other, artist(&app, "Lain").await, "Rahasia Hidden", "public").await;
    sqlx::query("UPDATE tracks SET hidden = true WHERE id = $1").bind(hidden).execute(&app.state.db).await.unwrap();
    let mine = simple(&app, &me, artist(&app, "Aku").await, "Rahasia Kamar", "private").await;
    playlist(&app, &other, "Rahasia Playlist Pribadi", "private").await;
    let public_list = playlist(&app, &other, "Rahasia Playlist Umum", "public").await;

    let r = search(&app, &token, "rahasia").await;
    assert_eq!(track_ids(&r), vec![mine]);
    assert_eq!(r.uploads.items.iter().map(|t| t.id.0).collect::<Vec<_>>(), vec![mine]);
    assert!(r.artists.items.iter().all(|a| a.id.0 != secret_artist));
    assert!(r.albums.items.is_empty());
    assert_eq!(r.playlists.items.iter().map(|p| p.id.0).collect::<Vec<_>>(), vec![public_list]);

    let theirs = search(&app, &other_token, "rahasia").await;
    let mut ids = track_ids(&theirs);
    ids.sort();
    let mut expected = vec![secret, unlisted, hidden];
    expected.sort();
    assert_eq!(ids, expected);
    assert_eq!(theirs.albums.items.len(), 1);
    assert_eq!(theirs.playlists.items.len(), 2);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn type_filter_pages_with_cursor(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let kala = artist(&app, "Kala Biru").await;
    for n in 0..25 {
        simple(&app, &me, kala, &format!("Lagu Ombak {n}"), "public").await;
    }

    let all = search(&app, &token, "ombak").await;
    assert_eq!(all.tracks.items.len(), 5);
    assert_eq!(all.tracks.next_cursor.as_deref(), Some("5"));

    let first: SearchResults = app.get("/search?q=ombak&type=tracks", &token).await.parse();
    assert_eq!(first.tracks.items.len(), 20);
    assert!(first.top.is_none() && first.artists.items.is_empty() && first.uploads.items.is_empty());
    let cursor = first.tracks.next_cursor.clone().expect("second page");
    let second: SearchResults = app.get(&format!("/search?q=ombak&type=tracks&cursor={cursor}"), &token).await.parse();
    assert_eq!((second.tracks.items.len(), second.tracks.next_cursor.clone()), (5, None));
    let mut seen: Vec<Uuid> = track_ids(&first).into_iter().chain(track_ids(&second)).collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 25);

    let uploads: SearchResults = app.get("/search?q=ombak&type=uploads", &token).await.parse();
    assert_eq!((uploads.uploads.items.len(), uploads.tracks.items.len()), (20, 0));

    app.register("ombak_laut").await;
    let users: SearchResults = app.get("/search?q=ombak&type=users", &token).await.parse();
    assert_eq!(users.users.items.iter().map(|u| u.username.as_str()).collect::<Vec<_>>(), vec!["ombak_laut"]);
    assert!(users.tracks.items.is_empty());

    assert_eq!(app.get("/search?q=ombak&type=tracks&cursor=-1", &token).await.status, StatusCode::BAD_REQUEST);
    assert!(app.get("/search?q=ombak&type=lagu", &token).await.status.is_client_error());
}

async fn add(app: &TestApp, token: &str, body: serde_json::Value) -> common::Resp {
    app.req(Method::POST, "/me/recent-searches", Some(token), Some(body)).await
}

async fn recent(app: &TestApp, token: &str) -> Vec<RecentSearch> {
    app.get("/me/recent-searches", token).await.parse()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn recent_searches_dedupe_cap_and_resolve(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _) = app.register("ayu").await;
    let (other_token, other) = app.register("bima").await;
    let kala = artist(&app, "Kala Biru").await;
    let theirs = simple(&app, &other, kala, "Senja", "public").await;
    let secret = simple(&app, &other, kala, "Rahasia", "private").await;

    for n in 0..22 {
        assert_eq!(add(&app, &token, json!({ "type": "query", "query": format!("lagu {n}") })).await.status, StatusCode::OK);
    }
    let list = recent(&app, &token).await;
    assert_eq!(list.len(), 20);
    assert_eq!(list[0].query.as_deref(), Some("lagu 21"));
    assert_eq!(list[19].query.as_deref(), Some("lagu 2"));

    let res = add(&app, &token, json!({ "type": "query", "query": "  LAGU   5 " })).await;
    assert_eq!(res.status, StatusCode::OK);
    let list = recent(&app, &token).await;
    assert_eq!(list.len(), 20);
    assert_eq!(list[0].query.as_deref(), Some("LAGU 5"));
    assert_eq!(list.iter().filter(|r| r.query.as_deref().is_some_and(|q| q.eq_ignore_ascii_case("lagu 5"))).count(), 1);

    let added: RecentSearch = add(&app, &token, json!({ "type": "track", "id": theirs })).await.parse();
    assert!(matches!(added.item, Some(SearchHit::Track(ref t)) if t.id.0 == theirs));
    add(&app, &token, json!({ "type": "artist", "id": kala })).await;
    add(&app, &token, json!({ "type": "user", "id": other.id })).await;
    add(&app, &token, json!({ "type": "track", "id": theirs })).await;
    let list = recent(&app, &token).await;
    assert_eq!(list.len(), 20);
    assert!(matches!(list[0].item, Some(SearchHit::Track(_))));
    assert!(matches!(list[1].item, Some(SearchHit::User(_))));
    assert!(matches!(list[2].item, Some(SearchHit::Artist(_))));

    assert_eq!(add(&app, &token, json!({ "type": "track", "id": secret })).await.status, StatusCode::NOT_FOUND);
    assert_eq!(add(&app, &token, json!({ "type": "query", "query": " " })).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    sqlx::query("UPDATE tracks SET visibility = 'private' WHERE id = $1").bind(theirs).execute(&app.state.db).await.unwrap();
    let list = recent(&app, &token).await;
    assert_eq!(list.len(), 18, "the track and its artist, now without listed tracks, drop out");
    assert!(list.iter().all(|r| !matches!(r.item, Some(SearchHit::Track(_) | SearchHit::Artist(_)))));

    let target = list[0].id;
    let path = format!("/me/recent-searches/{target}");
    assert_eq!(app.req(Method::DELETE, &path, Some(&other_token), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.req(Method::DELETE, &path, Some(&token), None).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::DELETE, &path, Some(&token), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.req(Method::DELETE, "/me/recent-searches", Some(&token), None).await.status, StatusCode::OK);
    assert!(recent(&app, &token).await.is_empty());
}
