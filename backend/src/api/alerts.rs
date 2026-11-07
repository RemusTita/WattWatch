// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `/alerts` and `/settings/alerts`.

use axum::Json;
use axum::extract::{Path, Query, State};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::alerts::{AlertEvent, AlertEventKind, RuleConfig, RuleKind};
use crate::auth::{AuthUser, RequireAdmin};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage;

#[derive(Deserialize)]
pub struct AlertQuery {
    /// `active` or `all` (default).
    pub state: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Serialize)]
pub struct AlertView {
    pub id: i64,
    pub rule: RuleKind,
    pub unit: &'static str,
    pub active: bool,
    pub raised_at: DateTime<Utc>,
    pub cleared_at: Option<DateTime<Utc>>,
    pub value: f64,
    pub peak_value: f64,
    pub threshold: f64,
    pub clear_level: f64,
    pub acknowledged_at: Option<DateTime<Utc>>,
}

fn ts(s: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(s, 0).unwrap_or_default()
}

/// `GET /alerts?state=active|all&limit=50`, newest first.
pub async fn list(
    State(state): State<AppState>,
    Query(q): Query<AlertQuery>,
) -> AppResult<Json<Vec<AlertView>>> {
    let active_only = match q.state.as_deref() {
        None | Some("all") => false,
        Some("active") => true,
        Some(_) => return Err(AppError::bad_request("state must be active or all")),
    };
    let rows =
        storage::alerts::list(&state.db, active_only, q.limit.unwrap_or(50).clamp(1, 500)).await?;
    Ok(Json(
        rows.into_iter()
            .map(|a| AlertView {
                id: a.id,
                rule: a.rule,
                unit: a.rule.unit(),
                active: a.cleared_at.is_none(),
                raised_at: ts(a.raised_at),
                cleared_at: a.cleared_at.map(ts),
                value: a.value,
                peak_value: a.peak_value,
                threshold: a.threshold,
                clear_level: a.clear_level,
                acknowledged_at: a.acknowledged_at.map(ts),
            })
            .collect(),
    ))
}

/// `POST /alerts/{id}/ack`. Also pushes an `acknowledged` event on the
/// alert channel, so every signed-in client clears its badge, not only the
/// one that pressed the button.
pub async fn acknowledge(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    if !storage::alerts::acknowledge(&state.db, id, user.id).await? {
        return Err(AppError::not_found("No alert with that id"));
    }
    if let Some(a) = storage::alerts::get(&state.db, id).await? {
        // No subscribers is fine.
        let _ = state.alerts.events.send(AlertEvent {
            kind: "alert",
            event: AlertEventKind::Acknowledged,
            id: a.id,
            rule: a.rule,
            value: a.value,
            threshold: a.threshold,
            ts: Utc::now(),
            clear_level: a.clear_level,
            peak: a.peak_value,
        });
    }
    tracing::info!(id, by = %user.username, "alert acknowledged");
    Ok(Json(serde_json::json!({ "ok": true })))
}

/// `DELETE /alerts/history` (admin): empties the history list. Alerts that
/// have cleared are deleted; acknowledged alerts that are still active are
/// hidden. Unacknowledged active alerts stay, because nobody has seen them.
pub async fn clear_history(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
) -> AppResult<Json<serde_json::Value>> {
    let deleted = storage::alerts::delete_cleared(&state.db).await?;
    let hidden = storage::alerts::dismiss_acknowledged(&state.db).await?;
    tracing::info!(deleted, hidden, by = %admin.username, "alert history cleared");
    Ok(Json(
        serde_json::json!({ "ok": true, "deleted": deleted, "hidden": hidden }),
    ))
}

#[derive(Serialize)]
pub struct RuleView {
    pub rule: RuleKind,
    pub enabled: bool,
    pub threshold: f64,
    pub duration_s: u32,
    pub clear_level: f64,
    pub unit: &'static str,
    pub min_threshold: f64,
    pub max_threshold: f64,
}

fn views(rules: Vec<RuleConfig>) -> Vec<RuleView> {
    rules
        .into_iter()
        .map(|r| {
            let (min_threshold, max_threshold) = r.kind.threshold_range();
            RuleView {
                rule: r.kind,
                enabled: r.enabled,
                threshold: r.threshold,
                duration_s: r.duration_s,
                clear_level: (r.clear_level() * 100.0).round() / 100.0,
                unit: r.kind.unit(),
                min_threshold,
                max_threshold,
            }
        })
        .collect()
}

/// `GET /settings/alerts`
pub async fn get_settings(State(state): State<AppState>) -> AppResult<Json<Vec<RuleView>>> {
    Ok(Json(views(storage::alerts::load_rules(&state.db).await?)))
}

#[derive(Deserialize)]
pub struct RuleUpdate {
    pub rule: RuleKind,
    pub enabled: bool,
    pub threshold: f64,
    pub duration_s: u32,
}

/// `PUT /settings/alerts` (admin): one entry per rule to change.
pub async fn put_settings(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    Json(updates): Json<Vec<RuleUpdate>>,
) -> AppResult<Json<Vec<RuleView>>> {
    let mut rules = storage::alerts::load_rules(&state.db).await?;
    for u in updates {
        let config = RuleConfig {
            kind: u.rule,
            enabled: u.enabled,
            threshold: u.threshold,
            duration_s: u.duration_s,
        };
        config.validate().map_err(AppError::bad_request)?;
        if let Some(r) = rules.iter_mut().find(|r| r.kind == u.rule) {
            *r = config;
        }
    }
    storage::alerts::save_rules(&state.db, &rules).await?;
    state.alerts.reconfigure(rules.clone()).await;
    tracing::info!(by = %admin.username, "alert rules changed");
    Ok(Json(views(rules)))
}
