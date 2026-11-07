// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `alert_rules` and `alerts` tables.

use sqlx::FromRow;

use super::{Db, now_s};
use crate::alerts::{RuleConfig, RuleKind};

/// Saved rule settings, with the section 5 defaults for rules never saved.
pub async fn load_rules(db: &Db) -> Result<Vec<RuleConfig>, sqlx::Error> {
    let rows: Vec<(RuleKind, bool, f64, i64)> =
        sqlx::query_as("SELECT rule, enabled, threshold, duration_s FROM alert_rules")
            .fetch_all(db)
            .await?;
    Ok(RuleKind::ALL
        .iter()
        .map(|kind| {
            rows.iter()
                .find(|(k, ..)| k == kind)
                .map(|&(kind, enabled, threshold, duration_s)| RuleConfig {
                    kind,
                    enabled,
                    threshold,
                    duration_s: duration_s.clamp(0, i64::from(u32::MAX)) as u32,
                })
                .unwrap_or_else(|| kind.default_config())
        })
        .collect())
}

pub async fn save_rules(db: &Db, rules: &[RuleConfig]) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    for r in rules {
        sqlx::query(
            "INSERT OR REPLACE INTO alert_rules (rule, enabled, threshold, duration_s, updated_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(r.kind)
        .bind(r.enabled)
        .bind(r.threshold)
        .bind(i64::from(r.duration_s))
        .bind(now_s())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

#[derive(Debug, Clone, FromRow)]
pub struct AlertRow {
    pub id: i64,
    pub rule: RuleKind,
    pub raised_at: i64,
    pub cleared_at: Option<i64>,
    pub value: f64,
    pub peak_value: f64,
    pub threshold: f64,
    pub clear_level: f64,
    pub acknowledged_at: Option<i64>,
    pub acknowledged_by: Option<i64>,
    /// Hidden from the alert list by Clear.
    pub dismissed_at: Option<i64>,
}

pub async fn max_id(db: &Db) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT COALESCE(MAX(id), 0) FROM alerts")
        .fetch_one(db)
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_raised(
    db: &Db,
    id: i64,
    rule: RuleKind,
    raised_at: i64,
    value: f64,
    threshold: f64,
    clear_level: f64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO alerts (id, rule, raised_at, value, peak_value, threshold, clear_level) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(rule)
    .bind(raised_at)
    .bind(value)
    .bind(value)
    .bind(threshold)
    .bind(clear_level)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn mark_cleared(db: &Db, id: i64, cleared_at: i64, peak: f64) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE alerts SET cleared_at = ?, peak_value = MAX(peak_value, ?) WHERE id = ?")
        .bind(cleared_at)
        .bind(peak)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn get(db: &Db, id: i64) -> Result<Option<AlertRow>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM alerts WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn open_alerts(db: &Db) -> Result<Vec<AlertRow>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM alerts WHERE cleared_at IS NULL ORDER BY raised_at")
        .fetch_all(db)
        .await
}

pub async fn list(db: &Db, active_only: bool, limit: i64) -> Result<Vec<AlertRow>, sqlx::Error> {
    let sql = if active_only {
        "SELECT * FROM alerts WHERE cleared_at IS NULL AND dismissed_at IS NULL ORDER BY raised_at DESC LIMIT ?"
    } else {
        "SELECT * FROM alerts WHERE dismissed_at IS NULL ORDER BY raised_at DESC LIMIT ?"
    };
    sqlx::query_as(sql).bind(limit).fetch_all(db).await
}

/// Deletes every alert that has cleared (active ones stay). Returns how many.
pub async fn delete_cleared(db: &Db) -> Result<u64, sqlx::Error> {
    Ok(
        sqlx::query("DELETE FROM alerts WHERE cleared_at IS NOT NULL")
            .execute(db)
            .await?
            .rows_affected(),
    )
}

/// Hides acknowledged alerts that are still active. They are kept (not
/// deleted) so the engine can still mark them cleared later.
pub async fn dismiss_acknowledged(db: &Db) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query(
        "UPDATE alerts SET dismissed_at = ?
         WHERE cleared_at IS NULL AND acknowledged_at IS NOT NULL AND dismissed_at IS NULL",
    )
    .bind(now_s())
    .execute(db)
    .await?
    .rows_affected())
}

/// Returns `false` when there is no such alert.
pub async fn acknowledge(db: &Db, id: i64, user_id: i64) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query(
        "UPDATE alerts SET acknowledged_at = COALESCE(acknowledged_at, ?), acknowledged_by = COALESCE(acknowledged_by, ?)
         WHERE id = ?",
    )
    .bind(now_s())
    .bind(user_id)
    .bind(id)
    .execute(db)
    .await?
    .rows_affected()
        == 1)
}
