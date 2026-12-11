//! Users, refresh tokens, invites, password resets.

use api_types::{Me, Role, UserId};
use nada_core::media::UrlSigner;
use nada_core::AppResult;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::db_err;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub display_name: String,
    pub password_hash: String,
    pub role: String,
    pub avatar_key: Option<String>,
    pub bio: Option<String>,
    pub onboarded: bool,
    pub is_active: bool,
    pub created_at: OffsetDateTime,
}

impl UserRow {
    pub fn role(&self) -> Role {
        Role::parse(&self.role).unwrap_or_default()
    }

    pub fn to_me(&self, signer: &dyn UrlSigner) -> Me {
        Me {
            id: UserId(self.id),
            email: self.email.clone(),
            username: self.username.clone(),
            display_name: self.display_name.clone(),
            role: self.role(),
            avatar_url: signer.avatar(self.avatar_key.as_deref()),
            bio: self.bio.clone(),
            onboarded: self.onboarded,
            created_at: self.created_at,
        }
    }
}

const USER_COLS: &str = "id, email::text AS email, username, display_name, password_hash, role, avatar_key, bio, onboarded, is_active, created_at";

pub async fn active_user(db: &PgPool, id: UserId) -> AppResult<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(crate::fragments(format!("SELECT {USER_COLS} FROM users WHERE id = $1 AND is_active")))
        .bind(id.0)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

pub async fn find_by_login(db: &PgPool, login: &str) -> AppResult<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(crate::fragments(format!(
        "SELECT {USER_COLS} FROM users WHERE (email = $1::citext OR username = lower($1)) AND is_active"
    )))
    .bind(login.trim())
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

pub async fn find_by_username(db: &PgPool, username: &str) -> AppResult<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(crate::fragments(format!("SELECT {USER_COLS} FROM users WHERE username = lower($1) AND is_active")))
        .bind(username)
        .fetch_optional(db)
        .await
        .map_err(db_err)
}

pub struct NewUser<'a> {
    pub email: &'a str,
    pub username: &'a str,
    pub display_name: &'a str,
    pub password_hash: &'a str,
    pub role: Role,
}

pub async fn create_user(tx: &mut sqlx::PgConnection, u: NewUser<'_>) -> AppResult<UserRow> {
    let id = Uuid::now_v7();
    let row = sqlx::query_as::<_, UserRow>(crate::fragments(format!(
        "INSERT INTO users (id, email, username, display_name, password_hash, role)
         VALUES ($1, $2, lower($3), $4, $5, $6) RETURNING {USER_COLS}"
    )))
    .bind(id)
    .bind(u.email.trim())
    .bind(u.username.trim())
    .bind(u.display_name)
    .bind(u.password_hash)
    .bind(u.role.as_str())
    .fetch_one(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query("INSERT INTO user_settings (user_id) VALUES ($1)").bind(id).execute(&mut *tx).await.map_err(db_err)?;
    Ok(row)
}

pub async fn email_or_username_taken(db: &PgPool, email: &str, username: &str) -> AppResult<(bool, bool)> {
    let row: (bool, bool) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM users WHERE email = $1::citext), EXISTS(SELECT 1 FROM users WHERE username = lower($2))",
    )
    .bind(email.trim())
    .bind(username.trim())
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    Ok(row)
}

pub async fn set_password(db: &PgPool, user: UserId, hash: &str) -> AppResult<()> {
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1").bind(user.0).bind(hash).execute(db).await.map_err(db_err)?;
    Ok(())
}

// ---------------------------------------------------------------- refresh tokens

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefreshRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub family_id: Uuid,
    pub expires_at: OffsetDateTime,
    pub revoked_at: Option<OffsetDateTime>,
}

pub async fn insert_refresh(
    db: &PgPool,
    user: UserId,
    token_hash: &str,
    family: Uuid,
    expires_at: OffsetDateTime,
    user_agent: Option<&str>,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, family_id, expires_at, user_agent) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(user.0)
    .bind(token_hash)
    .bind(family)
    .bind(expires_at)
    .bind(user_agent)
    .execute(db)
    .await
    .map_err(db_err)?;
    Ok(())
}

pub async fn find_refresh(db: &PgPool, token_hash: &str) -> AppResult<Option<RefreshRow>> {
    sqlx::query_as::<_, RefreshRow>(
        "SELECT id, user_id, family_id, expires_at, revoked_at FROM refresh_tokens WHERE token_hash = $1",
    )
    .bind(token_hash)
    .fetch_optional(db)
    .await
    .map_err(db_err)
}

/// Revokes one token. Returns false when it was already revoked (a reuse).
pub async fn revoke_refresh(db: &PgPool, id: Uuid) -> AppResult<bool> {
    let res = sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(id)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}

pub async fn revoke_family(db: &PgPool, family: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE family_id = $1 AND revoked_at IS NULL")
        .bind(family)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

pub async fn revoke_all_for_user(db: &PgPool, user: UserId) -> AppResult<()> {
    sqlx::query("UPDATE refresh_tokens SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user.0)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

// ---------------------------------------------------------------- invites

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct InviteRow {
    pub id: Uuid,
    pub expires_at: OffsetDateTime,
    pub used_by: Option<Uuid>,
    pub created_at: OffsetDateTime,
}

pub async fn insert_invite(db: &PgPool, code_hash: &str, created_by: Option<UserId>, expires_at: OffsetDateTime) -> AppResult<InviteRow> {
    sqlx::query_as::<_, InviteRow>(
        "INSERT INTO invites (id, code_hash, created_by, expires_at) VALUES ($1, $2, $3, $4)
         RETURNING id, expires_at, used_by, created_at",
    )
    .bind(Uuid::now_v7())
    .bind(code_hash)
    .bind(created_by.map(|u| u.0))
    .bind(expires_at)
    .fetch_one(db)
    .await
    .map_err(db_err)
}

/// Atomically claims an unused, unexpired invite for `user`. Returns false when invalid.
pub async fn claim_invite(tx: &mut sqlx::PgConnection, code_hash: &str, user: UserId) -> AppResult<bool> {
    let res = sqlx::query(
        "UPDATE invites SET used_by = $2, used_at = now()
         WHERE code_hash = $1 AND used_by IS NULL AND expires_at > now()",
    )
    .bind(code_hash)
    .bind(user.0)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    Ok(res.rows_affected() == 1)
}

pub async fn invite_is_valid(db: &PgPool, code_hash: &str) -> AppResult<bool> {
    let (ok,): (bool,) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM invites WHERE code_hash = $1 AND used_by IS NULL AND expires_at > now())",
    )
    .bind(code_hash)
    .fetch_one(db)
    .await
    .map_err(db_err)?;
    Ok(ok)
}

// ---------------------------------------------------------------- password resets

pub async fn insert_reset(db: &PgPool, user: UserId, token_hash: &str, expires_at: OffsetDateTime) -> AppResult<()> {
    sqlx::query("INSERT INTO password_resets (id, user_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)")
        .bind(Uuid::now_v7())
        .bind(user.0)
        .bind(token_hash)
        .bind(expires_at)
        .execute(db)
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Marks a reset token used and returns its user, or `None` when invalid or expired.
pub async fn consume_reset(db: &PgPool, token_hash: &str) -> AppResult<Option<UserId>> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        "UPDATE password_resets SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now() RETURNING user_id",
    )
    .bind(token_hash)
    .fetch_optional(db)
    .await
    .map_err(db_err)?;
    Ok(row.map(|(id,)| UserId(id)))
}
