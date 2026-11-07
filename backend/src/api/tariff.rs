// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `/tariff` and `/settings/tariff`.

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::auth::RequireAdmin;
use crate::energy::{london_date, london_midnight_utc};
use crate::error::{AppError, AppResult};
use crate::external::octopus::{ProductSummary, REGIONS, RatePeriod, region_name};
use crate::state::AppState;
use crate::tariff::{ActiveTariff, TariffSettings, TariffSource};

#[derive(Serialize)]
pub struct TariffView {
    pub source: TariffSource,
    pub product_code: Option<String>,
    pub product_name: Option<String>,
    pub region: Option<String>,
    pub region_name: Option<&'static str>,
    pub tariff_code: Option<String>,
    /// Pence per kWh now, including VAT.
    pub unit_rate_p: f64,
    /// Pence per day now, including VAT.
    pub standing_charge_p: f64,
    pub rates_valid_from: Option<DateTime<Utc>>,
    /// Unit-rate periods overlapping today (one for flat tariffs, 48 for Agile).
    pub unit_rates_today: Vec<RatePeriod>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub last_error: Option<String>,
}

pub fn view(t: &ActiveTariff, now: DateTime<Utc>) -> TariffView {
    let start = london_midnight_utc(london_date(now));
    let end = start + chrono::Duration::days(1);
    let unit_rates_today = t
        .unit_rates
        .iter()
        .filter(|p| p.valid_from < end && p.valid_to.is_none_or(|e| e > start))
        .map(|p| RatePeriod {
            valid_from: p.valid_from.max(start),
            valid_to: Some(p.valid_to.map_or(end, |e| e.min(end))),
            pence: p.pence,
        })
        .collect();
    let rates_valid_from = t
        .unit_rates
        .iter()
        .filter(|p| p.contains(now))
        .map(|p| p.valid_from)
        .max()
        .filter(|from| *from > DateTime::<Utc>::MIN_UTC);
    TariffView {
        source: t.source,
        product_code: t.product_code.clone(),
        product_name: t.product_name.clone(),
        region_name: t.region.as_deref().and_then(region_name),
        region: t.region.clone(),
        tariff_code: t.tariff_code.clone(),
        unit_rate_p: t.unit_rate_at(now),
        standing_charge_p: t.standing_charge_at(now),
        rates_valid_from,
        unit_rates_today,
        fetched_at: t.fetched_at,
        stale: t.stale,
        last_error: t.last_error.clone(),
    }
}

/// `GET /tariff`
pub async fn get_tariff(State(state): State<AppState>) -> Json<TariffView> {
    Json(view(&state.tariff.active(), Utc::now()))
}

/// `POST /tariff/refresh`: fetch from Octopus now (at most twice a minute).
pub async fn refresh(State(state): State<AppState>) -> AppResult<Json<TariffView>> {
    state
        .refresh_limiter
        .check("tariff")
        .map_err(AppError::rate_limited)?;
    // A failure is reported through `stale` and `last_error`, not as an error.
    let _ = state.tariff.refresh().await;
    Ok(Json(view(&state.tariff.active(), Utc::now())))
}

/// `GET /tariff/products`: Octopus products for the settings picker.
pub async fn products(State(state): State<AppState>) -> AppResult<Json<Vec<ProductSummary>>> {
    state.tariff.products().await.map(Json).map_err(|e| {
        AppError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "upstream_unavailable",
            format!("Octopus Energy could not be reached: {e}"),
        )
    })
}

#[derive(Serialize)]
pub struct Region {
    pub letter: &'static str,
    pub name: &'static str,
}

#[derive(Serialize)]
pub struct SettingsView {
    #[serde(flatten)]
    pub settings: TariffSettings,
    pub regions: Vec<Region>,
}

/// `GET /settings/tariff`
pub async fn get_settings(State(state): State<AppState>) -> Json<SettingsView> {
    Json(SettingsView {
        settings: state.tariff.settings(),
        regions: REGIONS
            .iter()
            .map(|&(letter, name)| Region { letter, name })
            .collect(),
    })
}

/// `PUT /settings/tariff` (admin). Applies the cached rates for the new
/// choice at once and refreshes from Octopus in the background.
pub async fn put_settings(
    State(state): State<AppState>,
    RequireAdmin(admin): RequireAdmin,
    Json(settings): Json<TariffSettings>,
) -> AppResult<Json<SettingsView>> {
    settings.validate().map_err(AppError::bad_request)?;
    state.tariff.update_settings(settings.clone()).await?;
    tracing::info!(by = %admin.username, ?settings, "tariff settings changed");
    let tariff = state.tariff.clone();
    tokio::spawn(async move {
        let _ = tariff.refresh().await;
    });
    Ok(get_settings(State(state)).await)
}
