// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `sessions` table. Only the SHA-256 hash of a token is stored, so a copy of
//! the database file contains no usable token.

use sqlx::FromRow;

use super::{Db, now_s};
use crate::auth::Role;

/// A valid session joined with its user.
#[derive(Debug, Clone, FromRow)]
pub struct SessionUser {
    pub session_id: i64,
    pub expires_at: i64,
    pub user_id: i64,
    pub username: String,
    pub role: Role,
}

pub async fn create(
    db: &Db,
    user_id: i64,
    token_hash: &str,
    expires_at: i64,
    user_agent: Option<&str>,
) -> Result<i64, sqlx::Error> {
    let now = now_s();
    let id = sqlx::query(
        "INSERT INTO sessions (user_id, token_hash, created_at, expires_at, last_used_at, user_agent)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(now)
    .bind(expires_at)
    .bind(now)
    .bind(user_agent)
    .execute(db)
    .await?
    .last_insert_rowid();
    Ok(id)
}

/// Looks up an unexpired session of a user who is not disabled, and records
/// that it was used.
pub async fn find_valid(db: &Db, token_hash: &str) -> Result<Option<SessionUser>, sqlx::Error> {
    let now = now_s();
    let found: Option<SessionUser> = sqlx::query_as(
        "SELECT s.id AS session_id, s.expires_at, u.id AS user_id, u.username, u.role
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ? AND u.disabled_at IS NULL",
    )
    .bind(token_hash)
    .bind(now)
    .fetch_optional(db)
    .await?;
    if let Some(s) = &found {
        // Only write when the stored value is at least a minute old, to keep
        // every request from becoming a database write.
        sqlx::query("UPDATE sessions SET last_used_at = ? WHERE id = ? AND last_used_at < ?")
            .bind(now)
            .bind(s.session_id)
            .bind(now - 60)
            .execute(db)
            .await?;
    }
    Ok(found)
}

pub async fn delete(db: &Db, session_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE id = ?")
        .bind(session_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Deletes every session of `user_id` except `keep`.
pub async fn delete_others(db: &Db, user_id: i64, keep: i64) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM sessions WHERE user_id = ? AND id != ?")
            .bind(user_id)
            .bind(keep)
            .execute(db)
            .await?
            .rows_affected(),
    )
}

pub async fn delete_expired(db: &Db) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query("DELETE FROM sessions WHERE expires_at <= ?")
        .bind(now_s())
        .execute(db)
        .await?
        .rows_affected())
}
