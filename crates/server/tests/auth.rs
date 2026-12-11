mod common;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use common::TestApp;
use serde_json::json;
use sqlx::PgPool;

fn refresh_cookie(res: &common::Resp) -> String {
    let set = res.headers.get(header::SET_COOKIE).expect("refresh cookie set").to_str().unwrap();
    assert!(set.contains("HttpOnly") && set.contains("SameSite=Lax") && set.contains("Path=/api/v1/auth"), "{set}");
    set.split(';').next().unwrap().to_owned()
}

async fn refresh(app: &TestApp, cookie: &str, csrf: bool) -> common::Resp {
    let mut b = Request::builder().method(Method::POST).uri("/api/v1/auth/refresh").header(header::COOKIE, cookie);
    if csrf {
        b = b.header("x-requested-with", "nada");
    }
    app.call(b.body(Body::empty()).unwrap()).await
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn register_login_and_me(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let (_, me) = app.register("stunob").await;
    assert_eq!(me.username, "stunob");

    let res = app.req(Method::POST, "/auth/login", None, Some(json!({"login": "stunob@nada.test", "password": "senja-di-braga-77"}))).await;
    assert_eq!(res.status, StatusCode::OK);
    let res = app.req(Method::POST, "/auth/login", None, Some(json!({"login": "stunob", "password": "salah-salah-salah"}))).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.json()["error"]["code"], "invalid_credentials");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn register_validates_and_rejects_duplicates(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app.req(Method::POST, "/auth/register", None, Some(json!({"email": "x", "username": "A", "password": "123"}))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["error"]["fields"].as_array().unwrap().len(), 3);

    app.register("stunob").await;
    let res = app
        .req(Method::POST, "/auth/register", None, Some(json!({"email": "STUNOB@nada.test", "username": "lain", "password": "senja-di-braga-77"})))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.json()["error"]["fields"][0]["field"], "email");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn invite_only_registration(pool: PgPool) {
    let app = TestApp::with(pool, |c| c.invite_only = true).await;
    let body = |code: Option<&str>| json!({"email": "a@nada.test", "username": "anya", "password": "senja-di-braga-77", "invite_code": code});
    let res = app.req(Method::POST, "/auth/register", None, Some(body(None))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = app.req(Method::POST, "/auth/register", None, Some(body(Some("NADA-XXXX-YYYY")))).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "unknown invite must fail");

    let code = server::auth::tokens::invite_code();
    let exp = time::OffsetDateTime::now_utc() + time::Duration::days(1);
    nada_db::auth::insert_invite(&app.state.db, &server::auth::tokens::sha256_hex(&code), None, exp).await.unwrap();
    let res = app.req(Method::POST, "/auth/register", None, Some(body(Some(&code.to_lowercase())))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", String::from_utf8_lossy(&res.body));
    let again = json!({"email": "b@nada.test", "username": "bima", "password": "senja-di-braga-77", "invite_code": code});
    assert_eq!(app.req(Method::POST, "/auth/register", None, Some(again)).await.status, StatusCode::UNPROCESSABLE_ENTITY, "invite is single use");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn refresh_rotates_and_detects_reuse(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app
        .req(Method::POST, "/auth/register", None, Some(json!({"email": "r@nada.test", "username": "rina", "password": "senja-di-braga-77"})))
        .await;
    let first = refresh_cookie(&res);

    assert_eq!(refresh(&app, &first, false).await.status, StatusCode::FORBIDDEN, "CSRF header required");
    let res = refresh(&app, &first, true).await;
    assert_eq!(res.status, StatusCode::OK);
    let second = refresh_cookie(&res);
    assert_ne!(first, second);

    assert_eq!(refresh(&app, &first, true).await.status, StatusCode::UNAUTHORIZED, "reused token rejected");
    assert_eq!(refresh(&app, &second, true).await.status, StatusCode::UNAUTHORIZED, "whole family revoked after reuse");
}

#[sqlx::test(migrator = "nada_db::MIGRATOR")]
async fn protected_route_needs_valid_token(pool: PgPool) {
    let app = TestApp::new(pool).await;
    let res = app.req(Method::POST, "/auth/password", None, Some(json!({"current_password": "a", "new_password": "b"}))).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app.req(Method::POST, "/auth/password", Some("not-a-jwt"), Some(json!({"current_password": "a", "new_password": "b"}))).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let (token, _) = app.register("dimas").await;
    let res = app
        .req(Method::POST, "/auth/password", Some(&token), Some(json!({"current_password": "senja-di-braga-77", "new_password": "pulang-pelan-pelan-9"})))
        .await;
    assert_eq!(res.status, StatusCode::OK);
}
