mod common;

use api_types::{Album, Artist, Category, CategoryPage, Me, Page, TrackSummary};
use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::json;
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

async fn album(app: &TestApp, artist: Uuid, title: &str, year: Option<i32>) -> Uuid {
    sqlx::query_scalar(
        "INSERT INTO albums (id, title, title_normalized, artist_id, release_date)
         VALUES ($1, $2, lower($2), $3, make_date($4, 1, 1)) RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(title)
    .bind(artist)
    .bind(year)
    .fetch_one(&app.state.db)
    .await
    .unwrap()
}

struct Seed<'a> {
    owner: &'a Me,
    artist: Uuid,
    album: Option<Uuid>,
    track_no: Option<i32>,
    category: Option<&'a str>,
    plays: i64,
}

async fn track(app: &TestApp, s: Seed<'_>, title: &str, visibility: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, album_id, track_no, category_id, play_count, uploader_id, status,
                             visibility, rights_confirmed, duration_ms)
         VALUES ($1, $2, $3, $4, $5, (SELECT id FROM categories WHERE slug = $6), $7, $8, 'ready', $9, $9 = 'public', 100000)",
    )
    .bind(id)
    .bind(title)
    .bind(s.artist)
    .bind(s.album)
    .bind(s.track_no)
    .bind(s.category)
    .bind(s.plays)
    .bind(s.owner.id.0)
    .bind(visibility)
    .execute(&app.state.db)
    .await
    .unwrap();
    id
}

fn seed(owner: &Me, artist: Uuid) -> Seed<'_> {
    Seed { owner, artist, album: None, track_no: None, category: None, plays: 0 }
}

async fn plays_this_week(app: &TestApp, user: &Me, track: Uuid, n: usize) {
    for _ in 0..n {
        sqlx::query("INSERT INTO play_events (id, user_id, track_id, event) VALUES ($1, $2, $3, 'start')")
            .bind(Uuid::now_v7())
            .bind(user.id.0)
            .bind(track)
            .execute(&app.state.db)
            .await
            .unwrap();
    }
}

async fn refresh_stats(app: &TestApp) {
    sqlx::query("REFRESH MATERIALIZED VIEW track_stats_7d").execute(&app.state.db).await.unwrap();
}

fn ids(tracks: &[TrackSummary]) -> Vec<Uuid> {
    tracks.iter().map(|t| t.id.0).collect()
}

async fn status(app: &TestApp, method: Method, path: &str, token: Option<&str>) -> StatusCode {
    app.req(method, path, token, None).await.status
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn album_page_lists_visible_tracks_in_order(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let ar = artist(&app, "Senja").await;
    let al = album(&app, ar, "Gerimis", Some(2024)).await;
    let older = album(&app, ar, "Kemarau", Some(2020)).await;
    let secret_album = album(&app, ar, "Rahasia", None).await;
    let no = |n| Seed { album: Some(al), track_no: Some(n), ..seed(&a, ar) };
    let second = track(&app, no(2), "Bait", "public").await;
    let first = track(&app, no(1), "Awal", "public").await;
    let untracked = track(&app, Seed { album: Some(al), ..seed(&a, ar) }, "Akhir", "public").await;
    let private = track(&app, no(3), "Pribadi", "private").await;
    let unlisted = track(&app, no(4), "Link", "unlisted").await;
    track(&app, Seed { album: Some(older), ..seed(&a, ar) }, "Kering", "public").await;
    track(&app, Seed { album: Some(secret_album), ..seed(&a, ar) }, "Diam", "private").await;

    let page: Album = app.get(&format!("/albums/{al}"), &b_token).await.parse();
    assert_eq!(ids(&page.tracks), vec![first, second, untracked]);
    assert_eq!((page.album.track_count, page.duration_ms, page.album.year, page.saved), (3, 300_000, Some(2024), false));
    assert_eq!(page.more_by_artist.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Kemarau"]);

    let own: Album = app.get(&format!("/albums/{al}"), &a_token).await.parse();
    assert_eq!(ids(&own.tracks), vec![first, second, private, unlisted, untracked]);
    assert_eq!(own.more_by_artist.len(), 2);

    let res = app.req(Method::PUT, &format!("/me/library/album/{al}"), Some(&b_token), None).await;
    assert_eq!(res.status, StatusCode::OK);
    let page: Album = app.get(&format!("/albums/{al}"), &b_token).await.parse();
    assert!(page.saved);

    assert_eq!(status(&app, Method::GET, &format!("/albums/{secret_album}"), Some(&b_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::GET, &format!("/albums/{secret_album}"), Some(&a_token)).await, StatusCode::OK);
    assert_eq!(status(&app, Method::GET, &format!("/albums/{}", Uuid::now_v7()), Some(&b_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::GET, &format!("/albums/{al}"), None).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn artist_page_ranks_by_weekly_plays_and_hides_private(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, b) = app.register("bima").await;
    let ar = artist(&app, "Senja").await;
    let hidden_artist = artist(&app, "Tersembunyi").await;
    let al = album(&app, ar, "Gerimis", Some(2024)).await;
    let evergreen = track(&app, Seed { plays: 500, ..seed(&a, ar) }, "Lama", "public").await;
    let hot = track(&app, Seed { album: Some(al), plays: 3, ..seed(&a, ar) }, "Viral", "public").await;
    let quiet = track(&app, Seed { plays: 10, ..seed(&a, ar) }, "Sepi", "public").await;
    let private = track(&app, Seed { plays: 900, ..seed(&a, ar) }, "Pribadi", "private").await;
    track(&app, seed(&a, hidden_artist), "Diam", "private").await;
    plays_this_week(&app, &b, hot, 3).await;
    plays_this_week(&app, &b, private, 5).await;
    refresh_stats(&app).await;

    let page: Artist = app.get(&format!("/artists/{ar}"), &b_token).await.parse();
    assert_eq!(ids(&page.top_tracks), vec![hot, evergreen, quiet]);
    assert_eq!((page.track_count, page.plays_7d, page.followers, page.following), (3, 3, 0, false));
    assert_eq!(page.albums.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["Gerimis"]);
    let own: Artist = app.get(&format!("/artists/{ar}"), &a_token).await.parse();
    assert_eq!(ids(&own.top_tracks)[0], private);

    let first: Page<TrackSummary> = app.get(&format!("/artists/{ar}/tracks?limit=2"), &b_token).await.parse();
    assert_eq!(ids(&first.items), vec![hot, evergreen]);
    let cursor = first.next_cursor.expect("second page");
    let second: Page<TrackSummary> = app.get(&format!("/artists/{ar}/tracks?limit=2&cursor={cursor}"), &b_token).await.parse();
    assert_eq!((ids(&second.items), second.next_cursor), (vec![quiet], None));

    for _ in 0..2 {
        assert_eq!(status(&app, Method::PUT, &format!("/me/follows/artists/{ar}"), Some(&b_token)).await, StatusCode::OK);
    }
    let page: Artist = app.get(&format!("/artists/{ar}"), &b_token).await.parse();
    assert_eq!((page.followers, page.following), (1, true));
    for _ in 0..2 {
        assert_eq!(status(&app, Method::DELETE, &format!("/me/follows/artists/{ar}"), Some(&b_token)).await, StatusCode::OK);
    }
    let page: Artist = app.get(&format!("/artists/{ar}"), &b_token).await.parse();
    assert_eq!((page.followers, page.following), (0, false));

    for path in [format!("/artists/{hidden_artist}"), format!("/artists/{hidden_artist}/tracks"), format!("/artists/{}", Uuid::now_v7())] {
        assert_eq!(status(&app, Method::GET, &path, Some(&b_token)).await, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(status(&app, Method::PUT, &format!("/me/follows/artists/{hidden_artist}"), Some(&b_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::GET, &format!("/artists/{hidden_artist}"), Some(&a_token)).await, StatusCode::OK);
    assert_eq!(status(&app, Method::GET, &format!("/artists/{ar}"), None).await, StatusCode::UNAUTHORIZED);
    assert_eq!(status(&app, Method::PUT, &format!("/me/follows/artists/{ar}"), None).await, StatusCode::UNAUTHORIZED);
    assert_eq!(status(&app, Method::DELETE, &format!("/me/follows/artists/{ar}"), None).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn categories_count_only_public_tracks(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let ar = artist(&app, "Senja").await;
    let galau = |plays| Seed { category: Some("galau"), plays, ..seed(&me, ar) };
    track(&app, galau(0), "Satu", "public").await;
    track(&app, galau(0), "Dua", "private").await;
    let hidden = track(&app, galau(0), "Tiga", "public").await;
    sqlx::query("UPDATE tracks SET hidden = true WHERE id = $1").bind(hidden).execute(&app.state.db).await.unwrap();

    let list: Vec<Category> = app.get("/categories", &token).await.parse();
    let slugs: Vec<&str> = list.iter().map(|c| c.slug.as_str()).collect();
    assert_eq!(slugs[..3], ["galau", "senang", "70-an"]);
    assert!(!slugs.contains(&"baru-diunggah"));
    assert_eq!(list[0].track_count, 1);
    assert_eq!(status(&app, Method::GET, "/categories", None).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn category_page_ranks_tracks_and_lists_public_playlists(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (a_token, a) = app.register("ayu").await;
    let (b_token, _) = app.register("bima").await;
    let ar = artist(&app, "Senja").await;
    let galau = |plays| Seed { category: Some("galau"), plays, ..seed(&a, ar) };
    let low = track(&app, galau(1), "Sedikit", "public").await;
    let high = track(&app, galau(50), "Banyak", "public").await;
    let private = track(&app, galau(99), "Pribadi", "private").await;
    let unlisted = track(&app, galau(99), "Link", "unlisted").await;
    let other = track(&app, Seed { category: Some("senang"), ..seed(&a, ar) }, "Lain", "public").await;
    for (title, visibility) in [("Publik", "public"), ("Link", "unlisted"), ("Rahasia", "private")] {
        let body = json!({ "title": title, "visibility": visibility, "category": "galau", "track_ids": [high] });
        assert_eq!(app.req(Method::POST, "/playlists", Some(&a_token), Some(body)).await.status, StatusCode::OK);
    }

    let page: CategoryPage = app.get("/categories/galau/tracks?limit=1", &b_token).await.parse();
    assert_eq!((page.category.slug.as_str(), page.category.track_count), ("galau", 2));
    assert_eq!(ids(&page.tracks.items), vec![high]);
    let cursor = page.tracks.next_cursor.expect("second page");
    let next: CategoryPage = app.get(&format!("/categories/galau/tracks?limit=1&cursor={cursor}"), &b_token).await.parse();
    assert_eq!((ids(&next.tracks.items), next.tracks.next_cursor), (vec![low], None));
    assert_eq!(page.playlists.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Publik"]);

    let own: CategoryPage = app.get("/categories/galau/tracks", &a_token).await.parse();
    assert_eq!(ids(&own.tracks.items), vec![unlisted, private, high, low]);
    assert_eq!(own.category.track_count, 4, "the header counts what the owner sees");

    plays_this_week(&app, &a, low, 2).await;
    refresh_stats(&app).await;
    let most: CategoryPage = app.get("/categories/paling-diputar/tracks", &b_token).await.parse();
    assert_eq!((most.category.slug.as_str(), most.category.name.as_str()), ("paling-diputar", "Paling diputar"));
    assert_eq!(ids(&most.tracks.items), vec![low, high, other]);
    assert_eq!(most.category.track_count, 3);
    let newest: CategoryPage = app.get("/categories/baru-diunggah/tracks", &b_token).await.parse();
    assert_eq!(ids(&newest.tracks.items), vec![other, high, low]);
    assert!(newest.playlists.is_empty());
    assert_eq!(newest.category.track_count, 3);
    let own_newest: CategoryPage = app.get("/categories/baru-diunggah/tracks", &a_token).await.parse();
    assert_eq!(own_newest.category.track_count, own_newest.tracks.items.len() as i64);

    assert_eq!(status(&app, Method::GET, "/categories/dangdut-koplo/tracks", Some(&b_token)).await, StatusCode::NOT_FOUND);
    assert_eq!(status(&app, Method::GET, "/categories/galau/tracks?cursor=-1", Some(&b_token)).await, StatusCode::BAD_REQUEST);
    assert_eq!(status(&app, Method::GET, "/categories/galau/tracks", None).await, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn featured_album_is_picked_by_hand_within_the_artist(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, me) = app.register("ayu").await;
    let ar = artist(&app, "Kala Biru").await;
    let old = album(&app, ar, "Lama", Some(2015)).await;
    let new = album(&app, ar, "Baru", Some(2024)).await;
    for al in [old, new] {
        track(&app, Seed { album: Some(al), ..seed(&me, ar) }, "Lagu", "public").await;
    }
    let other = artist(&app, "Rintik").await;
    let foreign = album(&app, other, "Lain", None).await;
    track(&app, Seed { album: Some(foreign), ..seed(&me, other) }, "Lagu", "public").await;
    let path = format!("/artists/{ar}/featured");

    let a: Artist = app.get(&format!("/artists/{ar}"), &token).await.parse();
    assert_eq!(a.featured_album, None);

    let res = app.req(Method::PUT, &path, Some(&token), Some(json!({"album_id": old}))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let a: Artist = app.get(&format!("/artists/{ar}"), &token).await.parse();
    assert_eq!(a.featured_album.map(|f| f.0), Some(old));

    let res = app.req(Method::PUT, &path, Some(&token), Some(json!({"album_id": foreign}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    app.req(Method::PUT, &path, Some(&token), Some(json!({"album_id": null}))).await;
    let a: Artist = app.get(&format!("/artists/{ar}"), &token).await.parse();
    assert_eq!(a.featured_album, None);
}
