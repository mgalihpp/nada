mod common;

use api_types::{Library, LibraryItem, Me, Page, Playlist, TrackSummary};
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

async fn track(app: &TestApp, owner: &Me, artist: Uuid, album: Option<Uuid>, title: &str, visibility: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, album_id, uploader_id, status, visibility, rights_confirmed, duration_ms)
         VALUES ($1, $2, $3, $4, $5, 'ready', $6, $6 = 'public', 100000)",
    )
    .bind(id)
    .bind(title)
    .bind(artist)
    .bind(album)
    .bind(owner.id.0)
    .bind(visibility)
    .execute(&app.state.db)
    .await
    .unwrap();
    id
}

async fn ok(app: &TestApp, method: Method, path: &str, token: &str) {
    let res = app.req(method, path, Some(token), None).await;
    assert_eq!(res.status, StatusCode::OK, "{path}: {}", String::from_utf8_lossy(&res.body));
}

async fn status(app: &TestApp, method: Method, path: &str, token: Option<&str>) -> StatusCode {
    app.req(method, path, token, None).await.status
}

async fn playlist(app: &TestApp, token: &str, title: &str, visibility: &str) -> Uuid {
    let res = app.req(Method::POST, "/playlists", Some(token), Some(json!({ "title": title, "visibility": visibility }))).await;
    res.parse::<Playlist>().playlist.id.0
}

fn ids(page: &Page<TrackSummary>) -> Vec<Uuid> {
    page.items.iter().map(|t| t.id.0).collect()
}

fn label(item: &LibraryItem) -> String {
    match item {
        LibraryItem::LikedSongs { count } => format!("liked:{count}"),
        LibraryItem::Uploads { count } => format!("uploads:{count}"),
        LibraryItem::Playlist { playlist, .. } => format!("playlist:{}", playlist.title),
        LibraryItem::Album { album } => format!("album:{}", album.title),
        LibraryItem::Artist { artist } => format!("artist:{}", artist.name),
    }
}

async fn library(app: &TestApp, token: &str, query: &str) -> Vec<String> {
    let lib: Library = app.get(&format!("/me/library{query}"), token).await.parse();
    lib.items.iter().map(label).collect()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn likes_are_idempotent_newest_first_and_paged(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (_, b) = app.register("bima").await;
    let ar = artist(&app, "Kala Biru").await;
    let t1 = track(&app, &b, ar, None, "Satu", "public").await;
    let t2 = track(&app, &b, ar, None, "Dua", "unlisted").await;
    let t3 = track(&app, &a, ar, None, "Tiga", "private").await;
    let secret = track(&app, &b, ar, None, "Rahasia", "private").await;

    for t in [t1, t2, t2, t3] {
        ok(&app, Method::PUT, &format!("/me/likes/{t}"), &a_token).await;
    }
    let page: Page<TrackSummary> = app.get("/me/likes", &a_token).await.parse();
    assert_eq!(ids(&page), vec![t3, t2, t1]);
    assert!(page.items.iter().all(|t| t.liked));

    let first: Page<TrackSummary> = app.get("/me/likes?limit=2", &a_token).await.parse();
    assert_eq!(ids(&first), vec![t3, t2]);
    let cursor = first.next_cursor.expect("second page");
    let second: Page<TrackSummary> = app.get(&format!("/me/likes?limit=2&cursor={cursor}"), &a_token).await.parse();
    assert_eq!((ids(&second), second.next_cursor), (vec![t1], None));
    assert_eq!(status(&app, Method::GET, "/me/likes?cursor=rusak", Some(&a_token)).await, StatusCode::BAD_REQUEST);

    assert_eq!(status(&app, Method::PUT, &format!("/me/likes/{secret}"), Some(&a_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::PUT, &format!("/me/likes/{}", Uuid::now_v7()), Some(&a_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::PUT, &format!("/me/likes/{t1}"), None).await, StatusCode::UNAUTHORIZED);
    assert_eq!(status(&app, Method::GET, "/me/likes", None).await, StatusCode::UNAUTHORIZED);

    sqlx::query("UPDATE tracks SET visibility = 'private' WHERE id = $1").bind(t2).execute(&app.state.db).await.unwrap();
    let page: Page<TrackSummary> = app.get("/me/likes", &a_token).await.parse();
    assert_eq!(ids(&page), vec![t3, t1], "a liked track that went private disappears");
    assert_eq!(library(&app, &a_token, "?type=playlists").await, ["liked:2"]);

    ok(&app, Method::DELETE, &format!("/me/likes/{t1}"), &a_token).await;
    ok(&app, Method::DELETE, &format!("/me/likes/{t1}"), &a_token).await;
    ok(&app, Method::DELETE, &format!("/me/likes/{t2}"), &a_token).await;
    let page: Page<TrackSummary> = app.get("/me/likes", &a_token).await.parse();
    assert_eq!(ids(&page), vec![t3]);
    assert_eq!(status(&app, Method::DELETE, &format!("/me/likes/{t1}"), None).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn library_pins_filters_sorts_and_searches(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let senja = artist(&app, "Senja").await;
    let arka = artist(&app, "Arka").await;
    let al = album(&app, senja, "Gerimis").await;
    track(&app, &b, senja, Some(al), "Hujan", "public").await;
    track(&app, &b, arka, None, "Pagi", "public").await;
    track(&app, &a, arka, None, "Milikku", "private").await;

    playlist(&app, &a_token, "Zebra", "private").await;
    let others = playlist(&app, &b_token, "Bunga", "public").await;
    playlist(&app, &b_token, "Tidak disimpan", "public").await;
    ok(&app, Method::PUT, &format!("/me/library/playlist/{others}"), &a_token).await;
    ok(&app, Method::PUT, &format!("/me/library/playlist/{others}"), &a_token).await;
    ok(&app, Method::PUT, &format!("/me/library/album/{al}"), &a_token).await;
    ok(&app, Method::PUT, &format!("/me/follows/artists/{senja}"), &a_token).await;

    assert_eq!(
        library(&app, &a_token, "").await,
        ["liked:0", "uploads:1", "artist:Senja", "album:Gerimis", "playlist:Bunga", "playlist:Zebra"]
    );
    assert_eq!(
        library(&app, &a_token, "?sort=alphabetical").await,
        ["liked:0", "uploads:1", "playlist:Bunga", "album:Gerimis", "artist:Senja", "playlist:Zebra"]
    );
    assert_eq!(
        library(&app, &a_token, "?sort=creator").await,
        ["liked:0", "uploads:1", "playlist:Zebra", "playlist:Bunga", "album:Gerimis", "artist:Senja"]
    );
    assert_eq!(library(&app, &a_token, "?type=playlists&sort=added").await, ["liked:0", "playlist:Bunga", "playlist:Zebra"]);
    assert_eq!(library(&app, &a_token, "?type=albums").await, ["album:Gerimis"]);
    assert_eq!(library(&app, &a_token, "?type=artists").await, ["artist:Senja"]);
    assert_eq!(library(&app, &a_token, "?type=uploads").await, ["uploads:1"]);
    assert_eq!(library(&app, &a_token, "?q=GERI").await, ["album:Gerimis"]);
    assert_eq!(status(&app, Method::GET, "/me/library?type=lagu", Some(&a_token)).await, StatusCode::BAD_REQUEST);
    assert_eq!(status(&app, Method::GET, "/me/library", None).await, StatusCode::UNAUTHORIZED);

    ok(&app, Method::DELETE, &format!("/me/library/album/{al}"), &a_token).await;
    ok(&app, Method::DELETE, &format!("/me/library/album/{al}"), &a_token).await;
    ok(&app, Method::DELETE, &format!("/me/follows/artists/{senja}"), &a_token).await;
    assert_eq!(library(&app, &a_token, "?type=albums").await, Vec::<String>::new());
    assert_eq!(library(&app, &a_token, "?type=artists").await, Vec::<String>::new());
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn saved_items_vanish_when_they_stop_being_visible(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, _) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let ar = artist(&app, "Senja").await;
    let al = album(&app, ar, "Gerimis").await;
    let t = track(&app, &b, ar, Some(al), "Hujan", "public").await;
    let unlisted = playlist(&app, &b_token, "Link", "unlisted").await;

    ok(&app, Method::PUT, &format!("/me/library/playlist/{unlisted}"), &a_token).await;
    ok(&app, Method::PUT, &format!("/me/library/album/{al}"), &a_token).await;
    ok(&app, Method::PUT, &format!("/me/follows/artists/{ar}"), &a_token).await;
    assert_eq!(library(&app, &a_token, "?sort=alphabetical").await, ["liked:0", "uploads:0", "album:Gerimis", "playlist:Link", "artist:Senja"]);

    let res = app.req(Method::PATCH, &format!("/playlists/{unlisted}"), Some(&b_token), Some(json!({ "visibility": "private" }))).await;
    assert_eq!(res.status, StatusCode::OK);
    sqlx::query("UPDATE tracks SET visibility = 'private' WHERE id = $1").bind(t).execute(&app.state.db).await.unwrap();
    assert_eq!(library(&app, &a_token, "").await, ["liked:0", "uploads:0"]);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn saving_needs_a_viewable_item(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, _) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let ar = artist(&app, "Senja").await;
    let hidden_album = album(&app, ar, "Rahasia").await;
    track(&app, &b, ar, Some(hidden_album), "Diam", "private").await;
    let private = playlist(&app, &b_token, "Pribadi", "private").await;
    let mine = playlist(&app, &a_token, "Punyaku", "private").await;

    assert_eq!(status(&app, Method::PUT, &format!("/me/library/playlist/{private}"), Some(&a_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::PUT, &format!("/me/library/album/{hidden_album}"), Some(&a_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::PUT, &format!("/me/library/lagu/{private}"), Some(&a_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::DELETE, &format!("/me/library/lagu/{private}"), Some(&a_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::PUT, &format!("/me/library/album/{hidden_album}"), None).await, StatusCode::UNAUTHORIZED);

    ok(&app, Method::PUT, &format!("/me/library/playlist/{mine}"), &a_token).await;
    assert_eq!(library(&app, &a_token, "?type=playlists").await, ["liked:0", "playlist:Punyaku"], "own playlist listed once");
}
