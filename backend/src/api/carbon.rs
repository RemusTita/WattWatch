// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Grid carbon intensity routes: `/carbon/current`, `/carbon/today` and
//! `/settings/carbon` (the region used).

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use crate::auth::RequireAdmin;
use crate::carbon::{CarbonSettings, cleanest_window};
use crate::energy::{london_date, london_midnight_utc};
use crate::error::{AppError, AppResult};
use crate::external::carbon::IntensityPeriod;
use crate::state::AppState;

/// `GET /settings/carbon`
pub async fn get_settings(State(state): State<AppState>) -> Json<CarbonSettings> {
    Json(state.carbon.settings())
}

/// `PUT /settings/carbon` (admin). An empty postcode means national data.
pub async fn put_settings(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    Json(req): Json<CarbonSettings>,
) -> AppResult<Json<CarbonSettings>> {
    let settings = req.normalised().map_err(AppError::bad_request)?;
    state.carbon.update_settings(settings.clone()).await?;
    tracing::info!(by = %admin.username, postcode = %settings.postcode, "carbon region changed");
    let carbon = state.carbon.clone();
    tokio::spawn(async move {
        let _ = carbon.refresh().await;
    });
    Ok(Json(settings))
}

// ---- Current and today (F21) ----

/// Attribution required by the CC BY 4.0 licence.
pub const ATTRIBUTION: &str = "Carbon intensity data from the UK Carbon Intensity API (National Energy System Operator), licensed CC BY 4.0";

#[derive(Serialize)]
pub struct CurrentView {
    pub region_name: Option<String>,
    pub postcode: Option<String>,
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    /// gCO2 per kWh: `actual` when measured, otherwise `forecast`.
    pub intensity_g_per_kwh: f64,
    pub forecast: f64,
    pub actual: Option<f64>,
    pub index: String,
    pub fetched_at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub attribution: &'static str,
}

fn no_data() -> AppError {
    AppError::new(
        axum::http::StatusCode::BAD_GATEWAY,
        "upstream_unavailable",
        "No carbon intensity data yet: the Carbon Intensity API has not been reached",
    )
}

/// `GET /carbon/current`
pub async fn current(State(state): State<AppState>) -> AppResult<Json<CurrentView>> {
    let data = state.carbon.data();
    let now = Utc::now();
    // The current half hour, or the latest cached one before it.
    let p = data
        .at(now)
        .or_else(|| {
            data.periods
                .iter()
                .filter(|p| p.from <= now)
                .max_by_key(|p| p.from)
        })
        .ok_or_else(no_data)?;
    Ok(Json(CurrentView {
        region_name: data.region_name.clone(),
        postcode: data.postcode.clone(),
        from: p.from,
        to: p.to,
        intensity_g_per_kwh: p.value(),
        forecast: p.forecast,
        actual: p.actual,
        index: p.index.clone(),
        fetched_at: data.fetched_at,
        stale: data.stale,
        attribution: ATTRIBUTION,
    }))
}

#[derive(Serialize)]
pub struct Window {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub avg_g_per_kwh: f64,
}

#[derive(Serialize)]
pub struct Footprint {
    pub energy_kwh: f64,
    pub co2_kg: Option<f64>,
    pub avg_intensity_g_per_kwh: Option<f64>,
}

#[derive(Serialize)]
pub struct TodayView {
    pub region_name: Option<String>,
    /// Half hours of the last 24 hours (for the chart).
    pub last_24h: Vec<IntensityPeriod>,
    /// Today's half hours including forecasts for the rest of the day.
    pub today: Vec<IntensityPeriod>,
    /// The lowest two-hour window in today's data (past and forecast).
    pub cleanest: Option<Window>,
    /// Estimated: kWh x intensity.
    pub footprint_today: Footprint,
    pub footprint_7_days: Footprint,
    pub fetched_at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub attribution: &'static str,
}

fn footprint(kwh: f64, co2_g: Option<f64>) -> Footprint {
    let round = |v: f64, d: i32| (v * 10f64.powi(d)).round() / 10f64.powi(d);
    Footprint {
        energy_kwh: round(kwh, 3),
        co2_kg: co2_g.map(|g| round(g / 1000.0, 2)),
        avg_intensity_g_per_kwh: co2_g.filter(|_| kwh > 0.0).map(|g| round(g / kwh, 0)),
    }
}

/// `GET /carbon/today`
pub async fn today(State(state): State<AppState>) -> AppResult<Json<TodayView>> {
    let data = state.carbon.data();
    if data.periods.is_empty() {
        return Err(no_data());
    }
    let now = Utc::now();
    let date = london_date(now);
    let (start, end) = (
        london_midnight_utc(date),
        london_midnight_utc(date) + Duration::days(1),
    );
    let today: Vec<&IntensityPeriod> = data.between(start, end);
    let cleanest = cleanest_window(&today, 4).map(|(from, to, avg)| Window {
        from,
        to,
        avg_g_per_kwh: avg.round(),
    });

    let tariff = state.tariff.active();
    let week_from = date.checked_sub_days(chrono::Days::new(6)).unwrap_or(date);
    let today_kwh = super::energy::totals(&state.db, &tariff, date, date, now.timestamp())
        .await?
        .energy_kwh;
    let week_kwh = super::energy::totals(&state.db, &tariff, week_from, date, now.timestamp())
        .await?
        .energy_kwh;
    let today_co2 = super::energy::co2_g(&state.db, &data, date, date, now.timestamp()).await?;
    let week_co2 = super::energy::co2_g(&state.db, &data, week_from, date, now.timestamp()).await?;

    Ok(Json(TodayView {
        region_name: data.region_name.clone(),
        last_24h: data
            .between(now - Duration::hours(24), now)
            .into_iter()
            .cloned()
            .collect(),
        today: today.into_iter().cloned().collect(),
        cleanest,
        footprint_today: footprint(today_kwh, today_co2),
        footprint_7_days: footprint(week_kwh, week_co2),
        fetched_at: data.fetched_at,
        stale: data.stale,
        attribution: ATTRIBUTION,
    }))
}
