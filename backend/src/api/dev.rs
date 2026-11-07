// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Development endpoints, only active when `server.dev_mode = true`.

use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};

use crate::auth::RequireAdmin;
use crate::error::{AppError, AppResult};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ScenarioRequest {
    pub scenario: String,
}

#[derive(Serialize)]
pub struct ScenarioResponse {
    pub scenario: String,
}

/// `POST /api/v1/dev/scenario` (admin) switches the replay scenario, for
/// example to trigger the alert demo on demand.
pub async fn switch_scenario(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<ScenarioRequest>,
) -> AppResult<Json<ScenarioResponse>> {
    if !state.config.server.dev_mode {
        return Err(AppError::not_found("development endpoints are disabled"));
    }
    state
        .acquisition
        .switch_scenario(&req.scenario)
        .await
        .map_err(AppError::bad_request)?;
    tracing::info!(scenario = %req.scenario, by = %admin.username, "scenario switched");
    Ok(Json(ScenarioResponse {
        scenario: req.scenario,
    }))
}
