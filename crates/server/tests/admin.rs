mod common;

use api_types::{AdminUser, Category, Invite, Me, Page, TrackSummary, UserProfile};
use axum::http::{Method, StatusCode};
use common::TestApp;
use serde_json::{json, Value};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

async fn admin_and_user(app: &TestApp) -> (String, Me, String, Me) {
    let (admin_token, admin) = app.register("admin").await;
    app.make_admin(&admin).await;
    let (user_token, user) = app.register("bima").await;
    (admin_token, admin, user_token, user)
}

async fn seed_track(app: &TestApp, owner: &Me) -> Uuid {
    let artist: Uuid = sqlx::query_scalar(
        "INSERT INTO artists (id, name, name_normalized, slug) VALUES ($1, 'Kala Biru', 'kala biru', 'kala-biru') RETURNING id",
    )
    .bind(Uuid::now_v7())
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO tracks (id, title, artist_id, uploader_id, status, visibility, rights_confirmed, duration_ms)
         VALUES ($1, 'Lagu', $2, $3, 'ready', 'public', true, 200000)",
    )
    .bind(id)
    .bind(artist)
    .bind(owner.id.0)
    .execute(&app.state.db)
    .await
    .unwrap();
    id
}

fn category(slug: &str) -> Value {
    json!({"slug": slug, "name": " Dangdut  Koplo ", "color": "#a1b2c3", "is_mood": false, "sort_order": 3, "description": "Buat joget"})
}

fn first_field(res: &common::Resp) -> Value {
    res.json()["error"]["fields"][0]["field"].clone()
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn every_admin_route_rejects_anonymous_and_regular_users(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, _, user_token, user) = admin_and_user(&app).await;
    let id = Uuid::now_v7();
    let routes: Vec<(Method, String, Option<Value>)> = vec![
        (Method::POST, "/admin/invites".into(), Some(json!({}))),
        (Method::GET, "/admin/invites".into(), None),
        (Method::DELETE, format!("/admin/invites/{id}"), None),
        (Method::PATCH, format!("/admin/tracks/{id}/hidden"), Some(json!({"hidden": true}))),
        (Method::GET, "/admin/users".into(), None),
        (Method::PATCH, format!("/admin/users/{id}/active"), Some(json!({"active": false}))),
        (Method::POST, "/admin/categories".into(), Some(category("pop"))),
        (Method::PATCH, "/admin/categories/pop".into(), Some(category("pop"))),
        (Method::DELETE, "/admin/categories/pop".into(), None),
    ];
    for (method, path, body) in routes {
        let anon = app.req(method.clone(), &path, None, body.clone()).await;
        assert_eq!(anon.status, StatusCode::UNAUTHORIZED, "{method} {path}");
        let regular = app.req(method.clone(), &path, Some(&user_token), body).await;
        assert_eq!(regular.status, StatusCode::FORBIDDEN, "{method} {path}");
    }
    assert_eq!(user.role, api_types::Role::User);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn invites_create_list_and_delete(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _, _, user) = admin_and_user(&app).await;

    let res = app.req(Method::POST, "/admin/invites", Some(&token), Some(json!({}))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let invite: Invite = res.parse();
    let code = invite.code.clone().unwrap();
    let lifetime = invite.expires_at - OffsetDateTime::now_utc();
    assert!(lifetime > Duration::days(7) - Duration::minutes(1) && lifetime <= Duration::days(7), "{lifetime}");
    let check = app.req(Method::POST, "/auth/invites/check", None, Some(json!({"code": code}))).await;
    assert_eq!(check.status, StatusCode::OK, "{}", String::from_utf8_lossy(&check.body));

    let long: Invite = app.req(Method::POST, "/admin/invites", Some(&token), Some(json!({"days_valid": 90}))).await.parse();
    assert!(long.expires_at - OffsetDateTime::now_utc() > Duration::days(89));
    for days in [0, 91] {
        let res = app.req(Method::POST, "/admin/invites", Some(&token), Some(json!({"days_valid": days}))).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{days}");
        assert_eq!(first_field(&res), "days_valid");
    }

    sqlx::query("UPDATE invites SET used_by = $2, used_at = now() WHERE id = $1")
        .bind(invite.id.0)
        .bind(user.id.0)
        .execute(&app.state.db)
        .await
        .unwrap();
    let list: Vec<Invite> = app.get("/admin/invites", &token).await.parse();
    assert_eq!(list.len(), 2);
    assert!(list.iter().all(|i| i.code.is_none()));
    let used = list.iter().find(|i| i.id == invite.id).unwrap();
    assert_eq!(used.used_by.as_ref().map(|u| u.username.as_str()), Some("bima"));

    let path = format!("/admin/invites/{}", long.id);
    assert_eq!(app.req(Method::DELETE, &path, Some(&token), None).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::DELETE, &path, Some(&token), None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(app.get("/admin/invites", &token).await.parse::<Vec<Invite>>().len(), 1);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn hiding_a_track_removes_it_from_listings(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _, user_token, user) = admin_and_user(&app).await;
    let (other_token, _) = app.register("citra").await;
    let track = seed_track(&app, &user).await;
    let path = format!("/admin/tracks/{track}/hidden");

    let listed = |page: Page<TrackSummary>| page.items.iter().any(|t| t.id.0 == track);
    assert!(listed(app.get("/tracks", &other_token).await.parse()));
    assert_eq!(app.req(Method::PATCH, &path, Some(&token), Some(json!({"hidden": true}))).await.status, StatusCode::OK);
    assert!(!listed(app.get("/tracks", &other_token).await.parse()));
    assert!(listed(app.get("/tracks", &user_token).await.parse()), "the uploader still sees their own track");

    assert_eq!(app.req(Method::PATCH, &path, Some(&token), Some(json!({"hidden": false}))).await.status, StatusCode::OK);
    assert!(listed(app.get("/tracks", &other_token).await.parse()));

    let missing = format!("/admin/tracks/{}/hidden", Uuid::now_v7());
    assert_eq!(app.req(Method::PATCH, &missing, Some(&token), Some(json!({"hidden": true}))).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn deactivating_a_user_locks_them_out(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, admin, user_token, user) = admin_and_user(&app).await;

    let users: Vec<AdminUser> = app.get("/admin/users", &token).await.parse();
    let mut names: Vec<(&str, bool)> = users.iter().map(|u| (u.user.username.as_str(), u.is_active)).collect();
    names.sort();
    assert_eq!(names, [("admin", true), ("bima", true)]);

    let res = app.req(Method::PATCH, &format!("/admin/users/{}/active", admin.id), Some(&token), Some(json!({"active": false}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(first_field(&res), "active");
    let missing = format!("/admin/users/{}/active", Uuid::now_v7());
    assert_eq!(app.req(Method::PATCH, &missing, Some(&token), Some(json!({"active": false}))).await.status, StatusCode::NOT_FOUND);

    let path = format!("/admin/users/{}/active", user.id);
    assert_eq!(app.req(Method::PATCH, &path, Some(&token), Some(json!({"active": false}))).await.status, StatusCode::OK);
    assert_eq!(app.get("/me", &user_token).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.get("/users/bima", &token).await.status, StatusCode::NOT_FOUND);
    let login = app.req(Method::POST, "/auth/login", None, Some(json!({"login": "bima", "password": "senja-di-braga-77"}))).await;
    assert_ne!(login.status, StatusCode::OK);
    let users: Vec<AdminUser> = app.get("/admin/users", &token).await.parse();
    assert!(users.iter().any(|u| u.user.id == user.id && !u.is_active));

    assert_eq!(app.req(Method::PATCH, &path, Some(&token), Some(json!({"active": true}))).await.status, StatusCode::OK);
    assert_eq!(app.get("/me", &user_token).await.status, StatusCode::OK);
    assert_eq!(app.get("/users/bima", &token).await.parse::<UserProfile>().user.id, user.id);
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn categories_create_update_delete(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (token, _, _, _) = admin_and_user(&app).await;

    let res = app.req(Method::POST, "/admin/categories", Some(&token), Some(category("dangdut-koplo"))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let created: Category = res.parse();
    assert_eq!((created.slug.as_str(), created.name.as_str(), created.color.as_str()), ("dangdut-koplo", "Dangdut Koplo", "#A1B2C3"));
    assert_eq!(created.track_count, 0);
    assert_eq!((created.sort_order, created.description.as_deref()), (3, Some("Buat joget")));

    let dup = app.req(Method::POST, "/admin/categories", Some(&token), Some(category("dangdut-koplo"))).await;
    assert_eq!(dup.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(first_field(&dup), "slug");
    for bad in ["Dangdut", "dang dut", "-pop"] {
        let res = app.req(Method::POST, "/admin/categories", Some(&token), Some(category(bad))).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
        assert_eq!(first_field(&res), "slug");
    }
    app.req(Method::POST, "/admin/categories", Some(&token), Some(category("pop"))).await;

    let taken = app.req(Method::PATCH, "/admin/categories/dangdut-koplo", Some(&token), Some(category("pop"))).await;
    assert_eq!(taken.status, StatusCode::UNPROCESSABLE_ENTITY);
    let renamed: Category = app
        .req(Method::PATCH, "/admin/categories/dangdut-koplo", Some(&token), Some(json!({"slug": "koplo", "name": "Koplo", "color": "#000000"})))
        .await
        .parse();
    assert_eq!((renamed.id, renamed.slug.as_str(), renamed.name.as_str()), (created.id, "koplo", "Koplo"));
    let same: Category = app.req(Method::PATCH, "/admin/categories/koplo", Some(&token), Some(category("koplo"))).await.parse();
    assert_eq!(same.name, "Dangdut Koplo");
    let listed: Vec<Category> = app.get("/categories", &token).await.parse();
    let koplo = listed.iter().find(|c| c.slug == "koplo").expect("listed");
    assert_eq!((koplo.sort_order, koplo.description.as_deref()), (3, Some("Buat joget")), "an edit keeps order and description");
    let missing = app.req(Method::PATCH, "/admin/categories/dangdut-koplo", Some(&token), Some(category("dangdut-koplo"))).await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    assert_eq!(app.req(Method::DELETE, "/admin/categories/koplo", Some(&token), None).await.status, StatusCode::OK);
    assert_eq!(app.req(Method::DELETE, "/admin/categories/koplo", Some(&token), None).await.status, StatusCode::NOT_FOUND);
}
