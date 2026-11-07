// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Small JSON values by key (settings and cache metadata).

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Db, now_s};

pub async fn get<T: DeserializeOwned>(db: &Db, key: &str) -> Result<Option<T>, sqlx::Error> {
    let raw: Option<String> = sqlx::query_scalar("SELECT value FROM kv WHERE key = ?")
        .bind(key)
        .fetch_optional(db)
        .await?;
    Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
}

pub async fn set<T: Serialize>(db: &Db, key: &str, value: &T) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(value).map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    sqlx::query("INSERT OR REPLACE INTO kv (key, value, updated_at) VALUES (?, ?, ?)")
        .bind(key)
        .bind(json)
        .bind(now_s())
        .execute(db)
        .await?;
    Ok(())
}
