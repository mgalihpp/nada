//! Admin tools: invites, track hiding, account activation, categories.

use api_types::*;
use nada_core::media::UrlSigner;
use nada_core::AppResult;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::auth::UserRow;
use crate::db_err;

// ---------------------------------------------------------------- invites

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InviteListRow {
    pub id: Uuid,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
    pub used_by_id: Option<Uuid>,
    pub used_by_username: Option<String>,
    pub used_by_display_name: Option<String>,
    pub used_by_avatar_key: Option<String>,
}

impl InviteListRow {
    pub fn to_dto(&self, signer: &dyn UrlSigner) -> Invite {
        let used_by = match (self.used_by_id, &self.used_by_username, &self.used_by_display_name) {
            (Some(id), Some(username), Some(display_name)) => Some(UserRef {
                id: UserId(id),
                username: username.clone(),
                display_name: display_name.clone(),
                avatar_url: signer.avatar(self.used_by_avatar_key.as_deref()),
            }),
            _ => None,
        };
        Invite { id: InviteId(self.id), code: None, created_at: self.created_at, expires_at: self.expires_at, used_by }
    }
}

pub async fn list_invites(db: &PgPool) -> AppResult<Vec<InviteListRow>> {
    sqlx::query_as::<_, InviteListRow>(
        "SELECT i.id, i.created_at, i.expires_at, u.id AS used_by_id, u.username AS used_by_username,
                u.display_name AS used_by_display_name, u.avatar_key AS used_by_avatar_key
         FROM invites i LEFT JOIN users u ON u.id = i.used_by
         ORDER BY i.created_at DESC",
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn delete_invite(db: &PgPool, id: InviteId) -> AppResult<bool> {
    let res = sqlx::query("DELETE FROM invites WHERE id = $1").bind(id.0).execute(db).await.map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}

// ---------------------------------------------------------------- tracks

pub async fn set_track_hidden(db: &PgPool, id: TrackId, hidden: bool) -> AppResult<bool> {
    let res = sqlx::query("UPDATE tracks SET hidden = $2 WHERE id = $1")
        .bind(id.0)
        .bind(hidden)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}

// ---------------------------------------------------------------- users

pub async fn list_users(db: &PgPool) -> AppResult<Vec<UserRow>> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, email::text AS email, username, display_name, password_hash, role, avatar_key, avatar_color, bio, onboarded,
                is_active, created_at
         FROM users ORDER BY created_at DESC",
    )
    .fetch_all(db)
    .await
    .map_err(db_err)
}

pub async fn set_active(db: &PgPool, id: UserId, active: bool) -> AppResult<bool> {
    let res = sqlx::query("UPDATE users SET is_active = $2 WHERE id = $1")
        .bind(id.0)
        .bind(active)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}

// ---------------------------------------------------------------- categories

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CategoryRow {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub color: String,
    pub image_key: Option<String>,
    pub is_mood: bool,
    pub description: Option<String>,
    pub sort_order: i32,
    pub track_count: i64,
}

impl CategoryRow {
    pub fn to_dto(&self, signer: &dyn UrlSigner) -> Category {
        Category {
            id: CategoryId(self.id),
            slug: self.slug.clone(),
            name: self.name.clone(),
            color: self.color.clone(),
            image_url: signer.avatar(self.image_key.as_deref()),
            is_mood: self.is_mood,
            description: self.description.clone(),
            sort_order: self.sort_order,
            track_count: self.track_count,
        }
    }
}

const CATEGORY_RETURNING: &str = "RETURNING id, slug, name, color, image_key, is_mood, description, sort_order,
    (SELECT count(*) FROM tracks t WHERE t.category_id = categories.id AND t.status = 'ready'
       AND t.visibility = 'public' AND NOT t.hidden)::bigint AS track_count";

/// True when another category (not `except`) already uses `slug`.
pub async fn slug_taken(db: &PgPool, slug: &str, except: Option<&str>) -> AppResult<bool> {
    let (taken,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM categories WHERE slug = $1 AND slug IS DISTINCT FROM $2)")
            .bind(slug)
            .bind(except)
            .fetch_one(db)
            .await
            .map_err(db_err)?;
    Ok(taken)
}

pub async fn insert_category(db: &PgPool, c: &CategoryInput) -> AppResult<CategoryRow> {
    sqlx::query_as::<_, CategoryRow>(crate::fragments(format!(
        "INSERT INTO categories (id, slug, name, color, is_mood, sort_order, description) VALUES ($1, $2, $3, $4, $5, $6, $7)
         {CATEGORY_RETURNING}"
    )))
    .bind(Uuid::now_v7())
    .bind(&c.slug)
    .bind(&c.name)
    .bind(&c.color)
    .bind(c.is_mood)
    .bind(c.sort_order)
    .bind(&c.description)
    .fetch_one(db)
    .await
    .map_err(db_err)
}

pub async fn update_category(db: &PgPool, slug: &str, c: &CategoryInput) -> AppResult<Option<CategoryRow>> {
    sqlx::query_as::<_, CategoryRow>(crate::fragments(format!(
        "UPDATE categories SET slug = $2, name = $3, color = $4, is_mood = $5, sort_order = $6, description = $7,
           updated_at = now() WHERE slug = $1
         {CATEGORY_RETURNING}"
    )))
    .bind(slug)
    .bind(&c.slug)
    .bind(&c.name)
    .bind(&c.color)
    .bind(c.is_mood)
    .bind(c.sort_order)
    .bind(&c.description)
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

pub async fn delete_category(db: &PgPool, slug: &str) -> AppResult<bool> {
    let res = sqlx::query("DELETE FROM categories WHERE slug = $1").bind(slug).execute(db).await.map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}
