//! `invites` table: setup and invite codes, stored as hashes.

use serde::Serialize;
use sqlx::{FromRow, Sqlite, Transaction};

use super::{Db, now_s};
use crate::auth::Role;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct Invite {
    pub id: i64,
    #[serde(skip)]
    pub code_hash: String,
    pub code_hint: String,
    pub role: Role,
    pub created_by: Option<i64>,
    pub is_setup: bool,
    pub created_at: i64,
    pub expires_at: i64,
    pub used_at: Option<i64>,
    pub used_by: Option<i64>,
}

pub async fn create(
    db: &Db,
    code_hash: &str,
    code_hint: &str,
    role: Role,
    created_by: Option<i64>,
    expires_at: i64,
) -> Result<i64, sqlx::Error> {
    Ok(sqlx::query(
        "INSERT INTO invites (code_hash, code_hint, role, created_by, is_setup, created_at, expires_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(code_hash)
    .bind(code_hint)
    .bind(role)
    .bind(created_by)
    .bind(created_by.is_none())
    .bind(now_s())
    .bind(expires_at)
    .execute(db)
    .await?
    .last_insert_rowid())
}

/// Replaces any unused setup code with a new one (a restart before
/// registration issues a fresh code; the old plaintext cannot be recovered).
pub async fn replace_setup_code(
    db: &Db,
    code_hash: &str,
    code_hint: &str,
    expires_at: i64,
) -> Result<i64, sqlx::Error> {
    sqlx::query("DELETE FROM invites WHERE is_setup = 1 AND used_at IS NULL")
        .execute(db)
        .await?;
    create(db, code_hash, code_hint, Role::Admin, None, expires_at).await
}

/// An unused, unexpired invite with this hash. A setup code only counts
/// while there are no users: once an admin exists (from the app or from
/// `create-user`), a leftover setup code must not create a second one.
const USABLE_SQL: &str = "SELECT * FROM invites
     WHERE code_hash = ? AND used_at IS NULL AND expires_at > ?
       AND (is_setup = 0 OR NOT EXISTS (SELECT 1 FROM users))";

/// Looks a code up inside the registration transaction.
pub async fn find_usable(
    tx: &mut Transaction<'_, Sqlite>,
    code_hash: &str,
) -> Result<Option<Invite>, sqlx::Error> {
    sqlx::query_as(USABLE_SQL)
        .bind(code_hash)
        .bind(now_s())
        .fetch_optional(&mut **tx)
        .await
}

/// Same lookup outside a transaction (for the code check endpoint).
pub async fn peek_usable(db: &Db, code_hash: &str) -> Result<Option<Invite>, sqlx::Error> {
    sqlx::query_as(USABLE_SQL)
        .bind(code_hash)
        .bind(now_s())
        .fetch_optional(db)
        .await
}

/// Burns the code. Returns `false` if someone else used it first.
pub async fn mark_used(
    tx: &mut Transaction<'_, Sqlite>,
    id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query("UPDATE invites SET used_at = ?, used_by = ? WHERE id = ? AND used_at IS NULL")
            .bind(now_s())
            .bind(user_id)
            .bind(id)
            .execute(&mut **tx)
            .await?
            .rows_affected()
            == 1,
    )
}

/// Deletes every unused setup code (called once an admin account exists).
pub async fn delete_setup_codes(db: &Db) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM invites WHERE is_setup = 1 AND used_at IS NULL")
            .execute(db)
            .await?
            .rows_affected(),
    )
}

/// Open invites created by admins (unused and unexpired).
pub async fn list_open(db: &Db) -> Result<Vec<Invite>, sqlx::Error> {
    sqlx::query_as(
        "SELECT * FROM invites WHERE is_setup = 0 AND used_at IS NULL AND expires_at > ?
         ORDER BY created_at DESC",
    )
    .bind(now_s())
    .fetch_all(db)
    .await
}

/// Revokes an admin invite. Returns `false` if there was no such open invite.
pub async fn delete(db: &Db, id: i64) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM invites WHERE id = ? AND is_setup = 0 AND used_at IS NULL")
            .bind(id)
            .execute(db)
            .await?
            .rows_affected()
            == 1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{ensure_setup_code, invites, tokens};
    use crate::storage::{connect_memory, users};

    #[tokio::test]
    async fn setup_code_stops_working_once_a_user_exists() {
        let db = connect_memory().await.unwrap();
        let shown = ensure_setup_code(&db).await.unwrap().expect("no users yet");
        let hash = tokens::hash_token(&invites::normalise(&shown));
        assert!(peek_usable(&db, &hash).await.unwrap().is_some());

        // An admin made with `create-user` while the code is still open.
        users::create(&db, "admin", "x", Role::Admin).await.unwrap();
        assert!(peek_usable(&db, &hash).await.unwrap().is_none());
        let mut tx = db.begin().await.unwrap();
        assert!(find_usable(&mut tx, &hash).await.unwrap().is_none());
        drop(tx);

        // The next start removes the leftover row.
        assert_eq!(ensure_setup_code(&db).await.unwrap(), None);
        let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM invites WHERE is_setup = 1")
            .fetch_one(&db)
            .await
            .unwrap();
        assert_eq!(left, 0);
    }

    #[tokio::test]
    async fn admin_invites_still_work_when_users_exist() {
        let db = connect_memory().await.unwrap();
        let admin = users::create(&db, "admin", "x", Role::Admin).await.unwrap();
        create(&db, "h", "WW-AAAA", Role::Viewer, Some(admin), now_s() + 60)
            .await
            .unwrap();
        assert!(peek_usable(&db, "h").await.unwrap().is_some());
    }
}
