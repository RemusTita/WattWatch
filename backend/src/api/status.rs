// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Liveness and system status.

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::state::AppState;
use crate::tariff::TariffSource;

#[derive(Serialize)]
pub struct Health {
    pub status: &'static str,
    pub version: &'static str,
}

/// `GET /api/v1/health`, no authentication.
pub async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

// ---- System status (F26) ----

#[derive(Serialize)]
pub struct SourceStatus {
    pub last_error: Option<String>,
    /// `false` until the ATM90E36 driver exists (section 11 of the plan).
    pub metering_chip_connected: bool,
}

#[derive(Serialize)]
pub struct CacheStatus {
    pub fetched_at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub last_error: Option<String>,
}

#[derive(Serialize)]
pub struct TariffStatus {
    pub source: TariffSource,
    #[serde(flatten)]
    pub cache: CacheStatus,
}

#[derive(Serialize)]
pub struct AlertStatus {
    pub rules_on: usize,
    pub active: u32,
}

#[derive(Serialize)]
pub struct SystemStatus {
    pub version: &'static str,
    /// `true` when everything below is healthy.
    pub ok: bool,
    pub source: SourceStatus,
    /// Seconds since the newest reading; `null` before the first one.
    pub last_reading_age_s: Option<f64>,
    pub database_ok: bool,
    pub tariff: TariffStatus,
    pub carbon: CacheStatus,
    pub alerts: AlertStatus,
}

/// `GET /api/v1/status`
pub async fn status(State(state): State<AppState>) -> Json<SystemStatus> {
    let info = state.acquisition.info.borrow().clone();
    let now = Utc::now();
    let last_reading_age_s = state
        .acquisition
        .latest()
        .map(|r| ((now - r.ts).num_milliseconds() as f64 / 1000.0).max(0.0));
    let database_ok = sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.db)
        .await
        .is_ok();
    let tariff = state.tariff.active();
    let carbon = state.carbon.data();
    let rules_on = crate::storage::alerts::load_rules(&state.db)
        .await
        .map(|r| r.iter().filter(|r| r.enabled).count())
        .unwrap_or(0);
    let stale_after = state.config.source.stale_after_ms as f64 / 1000.0;
    let ok = database_ok
        && info.last_error.is_none()
        && last_reading_age_s.is_some_and(|age| age <= stale_after)
        && !tariff.stale
        && !carbon.stale;
    Json(SystemStatus {
        version: env!("CARGO_PKG_VERSION"),
        ok,
        source: SourceStatus {
            last_error: info.last_error,
            metering_chip_connected: false,
        },
        last_reading_age_s,
        database_ok,
        tariff: TariffStatus {
            source: tariff.source,
            cache: CacheStatus {
                fetched_at: tariff.fetched_at,
                stale: tariff.stale,
                last_error: tariff.last_error,
            },
        },
        carbon: CacheStatus {
            fetched_at: carbon.fetched_at,
            stale: carbon.stale,
            last_error: carbon.last_error,
        },
        alerts: AlertStatus {
            rules_on,
            active: state.alerts.active_count(),
        },
    })
}
