// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Admin invite codes: create (plaintext shown once), list open, revoke.

use axum::Json;
use axum::extract::{Path, State};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::auth::{RequireAdmin, Role, invites, tokens};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage::{self, now_s};

#[derive(Deserialize)]
pub struct NewInvite {
    #[serde(default = "default_role")]
    pub role: Role,
    #[serde(default = "default_hours")]
    pub expires_in_hours: i64,
}

fn default_role() -> Role {
    Role::Viewer
}

fn default_hours() -> i64 {
    24
}

#[derive(Serialize)]
pub struct CreatedInvite {
    pub id: i64,
    /// The only time the plaintext code is ever sent.
    pub code: String,
    pub role: Role,
    pub expires_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct InviteView {
    pub id: i64,
    pub hint: String,
    pub role: Role,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

fn ts(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(secs, 0).unwrap_or_default()
}

/// `POST /invites` (admin)
pub async fn create(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<NewInvite>,
) -> AppResult<Json<CreatedInvite>> {
    // Invite codes only ever create viewers: the one admin is the person who
    // used the setup code, so people who join with a code cannot invite others.
    if req.role != Role::Viewer {
        return Err(AppError::bad_request(
            "Invite codes create viewers only; there is a single admin",
        ));
    }
    if !(1..=24 * 7).contains(&req.expires_in_hours) {
        return Err(AppError::bad_request(
            "Expiry must be between 1 hour and 7 days",
        ));
    }
    let (shown, normalised) = invites::generate_code();
    let expires_at = now_s() + req.expires_in_hours * 3600;
    let id = storage::invites::create(
        &state.db,
        &tokens::hash_token(&normalised),
        &invites::hint(&normalised),
        req.role,
        Some(admin.id),
        expires_at,
    )
    .await?;
    tracing::info!(id, role = ?req.role, by = %admin.username, "invite created");
    Ok(Json(CreatedInvite {
        id,
        code: shown,
        role: req.role,
        expires_at: ts(expires_at),
    }))
}

/// `GET /invites` (admin): open invites, without their codes.
pub async fn list(
    State(state): State<AppState>,
    RequireAdmin(_): RequireAdmin,
) -> AppResult<Json<Vec<InviteView>>> {
    let open = storage::invites::list_open(&state.db).await?;
    Ok(Json(
        open.into_iter()
            .map(|i| InviteView {
                id: i.id,
                hint: i.code_hint,
                role: i.role,
                created_at: ts(i.created_at),
                expires_at: ts(i.expires_at),
            })
            .collect(),
    ))
}

/// `DELETE /invites/{id}` (admin)
pub async fn revoke(
    State(state): State<AppState>,
    RequireAdmin(_): RequireAdmin,
    Path(id): Path<i64>,
) -> AppResult<Json<serde_json::Value>> {
    if storage::invites::delete(&state.db, id).await? {
        Ok(Json(serde_json::json!({ "ok": true })))
    } else {
        Err(AppError::not_found("No open invite with that id"))
    }
}
