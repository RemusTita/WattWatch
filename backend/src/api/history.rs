// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `GET /history`: time series at 10 s, 1 min, 15 min, 1 h or 1 day.
//! Energy per bucket is the sum of the stored 10-second energies, which were
//! integrated over the real time between readings.

use axum::Json;
use axum::extract::{Query, State};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::energy::london_date;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage::{Db, rollups};

const MAX_POINTS: i64 = 5000;

pub const METRICS: &[&str] = &[
    "active_w",
    "max_active_w",
    "voltage_v",
    "min_voltage_v",
    "max_voltage_v",
    "current_a",
    "max_current_a",
    "temperature_c",
    "humidity_pct",
    "energy_kwh",
];

#[derive(Deserialize)]
pub struct HistoryQuery {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    pub resolution: Option<String>,
    /// Comma-separated list from [`METRICS`]; all when absent.
    pub metrics: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct HistoryPoint {
    #[serde(skip)]
    pub bucket: i64,
    pub active_w: f64,
    pub max_active_w: f64,
    pub voltage_v: f64,
    pub min_voltage_v: f64,
    pub max_voltage_v: f64,
    pub current_a: f64,
    pub max_current_a: f64,
    pub temperature_c: f64,
    pub humidity_pct: f64,
    pub energy_kwh: f64,
}

#[derive(Serialize)]
pub struct HistoryResponse {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub resolution: String,
    pub points: Vec<Map<String, Value>>,
}

/// Resolution name to bucket seconds.
pub fn resolution_s(name: &str) -> Option<i64> {
    Some(match name {
        "10s" => 10,
        "1m" => 60,
        "15m" => 900,
        "1h" => 3600,
        "1d" => 86_400,
        _ => return None,
    })
}

/// A sensible resolution for a range: at most a few hundred points.
pub fn auto_resolution(span: Duration) -> &'static str {
    match span.num_seconds() {
        s if s <= 15 * 60 => "10s",
        s if s <= 6 * 3600 => "1m",
        s if s <= 3 * 86_400 => "15m",
        s if s <= 45 * 86_400 => "1h",
        _ => "1d",
    }
}

/// Groups the 10-second readings into `step`-second buckets.
pub async fn grouped(
    db: &Db,
    from: i64,
    to: i64,
    step: i64,
) -> Result<Vec<HistoryPoint>, sqlx::Error> {
    sqlx::query_as(
        "SELECT (ts / ?1) * ?1 AS bucket,
                AVG(active_w) AS active_w, MAX(max_active_w) AS max_active_w,
                AVG(voltage_v) AS voltage_v, MIN(voltage_v) AS min_voltage_v, MAX(voltage_v) AS max_voltage_v,
                AVG(current_a) AS current_a, MAX(current_a) AS max_current_a,
                AVG(temperature_c) AS temperature_c, AVG(humidity_pct) AS humidity_pct,
                SUM(energy_wh) / 1000.0 AS energy_kwh
         FROM readings WHERE ts >= ?2 AND ts < ?3
         GROUP BY bucket ORDER BY bucket",
    )
    .bind(step)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await
}

/// Hourly points from the rollup table (for ranges older than raw retention).
async fn from_hourly(db: &Db, from: i64, to: i64) -> Result<Vec<HistoryPoint>, sqlx::Error> {
    Ok(rollups::hours(db, from, to)
        .await?
        .into_iter()
        .map(|h| HistoryPoint {
            bucket: h.ts,
            active_w: h.avg_active_w,
            max_active_w: h.max_active_w,
            voltage_v: h.avg_voltage_v,
            min_voltage_v: h.min_voltage_v,
            max_voltage_v: h.max_voltage_v,
            current_a: h.avg_current_a,
            max_current_a: h.max_current_a,
            temperature_c: h.avg_temperature_c,
            humidity_pct: h.avg_humidity_pct,
            energy_kwh: h.energy_wh / 1000.0,
        })
        .collect())
}

/// Daily points (one per London day) from the daily rollups.
async fn from_daily(
    db: &Db,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<Vec<HistoryPoint>, sqlx::Error> {
    Ok(rollups::days(db, from, to)
        .await?
        .into_iter()
        .map(|d| HistoryPoint {
            bucket: d.start_ts,
            active_w: d.energy_wh / ((d.end_ts - d.start_ts) as f64 / 3600.0),
            max_active_w: d.max_active_w,
            voltage_v: f64::NAN,
            min_voltage_v: f64::NAN,
            max_voltage_v: f64::NAN,
            current_a: f64::NAN,
            max_current_a: f64::NAN,
            temperature_c: d.avg_temperature_c,
            humidity_pct: d.avg_humidity_pct,
            energy_kwh: d.energy_wh / 1000.0,
        })
        .collect())
}

fn round(v: f64, decimals: i32) -> Value {
    if v.is_finite() {
        let f = 10f64.powi(decimals);
        Value::from((v * f).round() / f)
    } else {
        Value::Null
    }
}

/// Serialises a point with only the requested metrics.
fn select(p: &HistoryPoint, metrics: &[&str]) -> Map<String, Value> {
    let mut m = Map::new();
    let ts = DateTime::from_timestamp(p.bucket, 0).unwrap_or_default();
    m.insert(
        "ts".into(),
        Value::from(ts.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
    );
    for &name in metrics {
        let v = match name {
            "active_w" => round(p.active_w, 1),
            "max_active_w" => round(p.max_active_w, 1),
            "voltage_v" => round(p.voltage_v, 2),
            "min_voltage_v" => round(p.min_voltage_v, 2),
            "max_voltage_v" => round(p.max_voltage_v, 2),
            "current_a" => round(p.current_a, 3),
            "max_current_a" => round(p.max_current_a, 3),
            "temperature_c" => round(p.temperature_c, 2),
            "humidity_pct" => round(p.humidity_pct, 2),
            "energy_kwh" => round(p.energy_kwh, 5),
            _ => continue,
        };
        m.insert(name.into(), v);
    }
    m
}

/// `GET /api/v1/history?from&to&resolution&metrics`
pub async fn history(
    State(state): State<AppState>,
    Query(q): Query<HistoryQuery>,
) -> AppResult<Json<HistoryResponse>> {
    let to = q.to.unwrap_or_else(Utc::now);
    let from = q.from.unwrap_or(to - Duration::hours(1));
    if from >= to {
        return Err(AppError::bad_request("`from` must be before `to`"));
    }
    let resolution = q
        .resolution
        .as_deref()
        .unwrap_or_else(|| auto_resolution(to - from))
        .to_owned();
    let step = resolution_s(&resolution)
        .ok_or_else(|| AppError::bad_request("resolution must be one of 10s, 1m, 15m, 1h, 1d"))?;
    if (to - from).num_seconds() / step > MAX_POINTS {
        return Err(AppError::bad_request(format!(
            "Too many points; use a coarser resolution (limit {MAX_POINTS})"
        )));
    }
    let metrics: Vec<&str> = match q.metrics.as_deref() {
        None | Some("") => METRICS.to_vec(),
        Some(list) => {
            let wanted: Vec<&str> = list.split(',').map(str::trim).collect();
            if let Some(bad) = wanted.iter().find(|m| !METRICS.contains(m)) {
                return Err(AppError::bad_request(format!("unknown metric {bad:?}")));
            }
            wanted
        }
    };

    let raw_kept_from = Utc::now().timestamp() - state.config.database.retention_days * 86_400;
    let (f, t) = (from.timestamp(), to.timestamp());
    let points = match resolution.as_str() {
        "1d" => {
            rollups::refresh_since(&state.db, Utc::now().timestamp() - 2 * 3600, Utc::now())
                .await?;
            from_daily(
                &state.db,
                london_date(from),
                london_date(to - Duration::seconds(1)),
            )
            .await?
        }
        "1h" if f < raw_kept_from => from_hourly(&state.db, f, t).await?,
        _ => grouped(&state.db, f, t, step).await?,
    };
    Ok(Json(HistoryResponse {
        from,
        to,
        resolution,
        points: points.iter().map(|p| select(p, &metrics)).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_names() {
        assert_eq!(resolution_s("1m"), Some(60));
        assert_eq!(resolution_s("5m"), None);
        assert_eq!(auto_resolution(Duration::minutes(5)), "10s");
        assert_eq!(auto_resolution(Duration::hours(1)), "1m");
        assert_eq!(auto_resolution(Duration::hours(24)), "15m");
        assert_eq!(auto_resolution(Duration::days(7)), "1h");
        assert_eq!(auto_resolution(Duration::days(365)), "1d");
    }
}
