//! PostgreSQL repositories (sqlx). Each module implements the matching repository trait from
//! `nada_core::repo`. Shared row types and SQL fragments live in `rows`.
#![forbid(unsafe_code)]

pub mod rows;

pub mod admin;
pub mod auth;
pub mod catalog;
pub mod events;
pub mod home;
pub mod jobs;
pub mod library;
pub mod player;
pub mod playlists;
pub mod search;
pub mod settings;
pub mod tracks;
pub mod uploads;
pub mod users;

pub use sqlx::PgPool;

/// Wraps SQL assembled only from `'static` fragments in this crate (column lists, predicates).
/// User input never goes here; it is always a bind parameter.
pub fn fragments(sql: String) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(sql)
}

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Connects and runs embedded migrations.
pub async fn connect(url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(url)
        .await?;
    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

/// Maps sqlx errors into the app error, turning unique violations into 409.
pub fn db_err(err: sqlx::Error) -> nada_core::AppError {
    if let sqlx::Error::Database(db) = &err {
        if db.is_unique_violation() {
            return nada_core::AppError::conflict("conflict", "Data sudah ada");
        }
        if db.is_foreign_key_violation() {
            return nada_core::AppError::NotFound("Data terkait");
        }
    }
    nada_core::AppError::internal(err)
}
