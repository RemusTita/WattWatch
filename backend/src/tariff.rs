// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! The active tariff: Octopus rates (refreshed every 6 hours and cached in
//! SQLite) or manual rates from the settings. Startup never waits for the
//! network: it loads the cache, and a background task refreshes it. When the
//! API is unreachable the cached rates are used and marked stale; with no
//! cache at all the manual rates are used (`source: "manual"`).

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::config::TariffConfig;
use crate::external::ExternalError;
use crate::external::octopus::{OctopusClient, ProductSummary, RatePeriod, rate_at};
use crate::storage::tariff_cache::{self, Kind};
use crate::storage::{Db, kv};

const SETTINGS_KEY: &str = "settings.tariff";
const META_KEY: &str = "tariff.meta";
/// Rates are fetched from at least this far back, and from the first stored
/// reading when that is older (up to `MAX_HISTORY_DAYS`).
const HISTORY_DAYS: i64 = 35;
const MAX_HISTORY_DAYS: i64 = 400;
/// Cached Octopus rates older than this are reported as stale.
const STALE_AFTER_H: i64 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TariffMode {
    Octopus,
    Manual,
}

/// Admin-editable tariff settings (`GET/PUT /settings/tariff`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TariffSettings {
    pub mode: TariffMode,
    pub product_code: String,
    pub region: String,
    pub manual_unit_rate_p: f64,
    pub manual_standing_charge_p: f64,
}

impl TariffSettings {
    pub fn from_config(c: &TariffConfig) -> Self {
        Self {
            mode: if c.mode == "manual" {
                TariffMode::Manual
            } else {
                TariffMode::Octopus
            },
            product_code: c.product_code.clone(),
            region: c.region.clone(),
            manual_unit_rate_p: c.manual_unit_rate_p,
            manual_standing_charge_p: c.manual_standing_charge_p,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let code_ok = (3..=40).contains(&self.product_code.len())
            && self
                .product_code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
        if !code_ok {
            return Err("Product code must look like VAR-22-11-01".into());
        }
        if crate::external::octopus::region_name(&self.region).is_none() {
            return Err("Region must be one of the Octopus region letters A to P".into());
        }
        if !(0.0..=200.0).contains(&self.manual_unit_rate_p)
            || !(0.0..=200.0).contains(&self.manual_standing_charge_p)
        {
            return Err("Manual rates must be between 0 and 200 pence".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TariffSource {
    Octopus,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Meta {
    product_code: String,
    product_name: String,
    region: String,
    tariff_code: String,
    fetched_at: DateTime<Utc>,
}

/// The rates in use right now.
#[derive(Debug, Clone, Serialize)]
pub struct ActiveTariff {
    pub source: TariffSource,
    pub product_code: Option<String>,
    pub product_name: Option<String>,
    pub region: Option<String>,
    pub tariff_code: Option<String>,
    pub unit_rates: Vec<RatePeriod>,
    pub standing_charges: Vec<RatePeriod>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub last_error: Option<String>,
    #[serde(skip)]
    manual_unit_p: f64,
    #[serde(skip)]
    manual_standing_p: f64,
}

impl ActiveTariff {
    pub fn manual(settings: &TariffSettings) -> Self {
        let open = |pence| {
            vec![RatePeriod {
                valid_from: DateTime::<Utc>::MIN_UTC,
                valid_to: None,
                pence,
            }]
        };
        Self {
            source: TariffSource::Manual,
            product_code: None,
            product_name: None,
            region: None,
            tariff_code: None,
            unit_rates: open(settings.manual_unit_rate_p),
            standing_charges: open(settings.manual_standing_charge_p),
            fetched_at: None,
            stale: false,
            last_error: None,
            manual_unit_p: settings.manual_unit_rate_p,
            manual_standing_p: settings.manual_standing_charge_p,
        }
    }

    /// Pence per kWh at `ts`. Gaps in the Octopus data (for example Agile
    /// prices not yet published) fall back to the manual rate.
    pub fn unit_rate_at(&self, ts: DateTime<Utc>) -> f64 {
        rate_at(&self.unit_rates, ts)
            .or_else(|| earliest_before_coverage(&self.unit_rates, ts))
            .unwrap_or(self.manual_unit_p)
    }

    /// Pence per day at `ts`.
    pub fn standing_charge_at(&self, ts: DateTime<Utc>) -> f64 {
        rate_at(&self.standing_charges, ts)
            .or_else(|| earliest_before_coverage(&self.standing_charges, ts))
            .unwrap_or(self.manual_standing_p)
    }
}

/// Before the oldest fetched price, the oldest price is the best estimate
/// (closer to the truth than the manual rate).
fn earliest_before_coverage(periods: &[RatePeriod], ts: DateTime<Utc>) -> Option<f64> {
    let oldest = periods.iter().min_by_key(|p| p.valid_from)?;
    (ts < oldest.valid_from).then_some(oldest.pence)
}

struct Inner {
    settings: TariffSettings,
    active: ActiveTariff,
    products: Option<(Instant, Vec<ProductSummary>)>,
}

pub struct TariffService {
    db: Db,
    client: OctopusClient,
    inner: RwLock<Inner>,
}

impl TariffService {
    /// Loads settings and cached rates. Never touches the network.
    pub async fn load(db: Db, client: OctopusClient, defaults: TariffSettings) -> Arc<Self> {
        let settings: TariffSettings = kv::get(&db, SETTINGS_KEY)
            .await
            .ok()
            .flatten()
            .unwrap_or(defaults);
        let active = Self::from_cache(&db, &settings)
            .await
            .unwrap_or_else(|| ActiveTariff::manual(&settings));
        Arc::new(Self {
            db,
            client,
            inner: RwLock::new(Inner {
                settings,
                active,
                products: None,
            }),
        })
    }

    async fn from_cache(db: &Db, settings: &TariffSettings) -> Option<ActiveTariff> {
        if settings.mode == TariffMode::Manual {
            return None;
        }
        let meta: Meta = kv::get(db, META_KEY).await.ok().flatten()?;
        if meta.product_code != settings.product_code || meta.region != settings.region {
            return None;
        }
        let unit_rates = tariff_cache::load(db, &meta.tariff_code, Kind::Unit)
            .await
            .ok()?;
        if unit_rates.is_empty() {
            return None;
        }
        let standing_charges = tariff_cache::load(db, &meta.tariff_code, Kind::Standing)
            .await
            .ok()?;
        let stale = (Utc::now() - meta.fetched_at).num_hours() >= STALE_AFTER_H;
        Some(ActiveTariff {
            source: TariffSource::Octopus,
            product_code: Some(meta.product_code),
            product_name: Some(meta.product_name),
            region: Some(meta.region),
            tariff_code: Some(meta.tariff_code),
            unit_rates,
            standing_charges,
            fetched_at: Some(meta.fetched_at),
            stale,
            last_error: None,
            manual_unit_p: settings.manual_unit_rate_p,
            manual_standing_p: settings.manual_standing_charge_p,
        })
    }

    pub fn active(&self) -> ActiveTariff {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .active
            .clone()
    }

    pub fn settings(&self) -> TariffSettings {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .settings
            .clone()
    }

    /// Fetches fresh rates. On failure the current (cached or manual) rates
    /// stay in use, marked stale, and the error is returned.
    pub async fn refresh(&self) -> Result<(), ExternalError> {
        let settings = self.settings();
        if settings.mode == TariffMode::Manual {
            self.inner.write().unwrap_or_else(|e| e.into_inner()).active =
                ActiveTariff::manual(&settings);
            return Ok(());
        }
        match self.fetch(&settings).await {
            Ok(active) => {
                tracing::info!(tariff = ?active.tariff_code, "tariff rates refreshed");
                self.inner.write().unwrap_or_else(|e| e.into_inner()).active = active;
                Ok(())
            }
            Err(e) => {
                tracing::warn!(error = %e, "tariff refresh failed, keeping cached rates");
                let mut inner = self.inner.write().unwrap_or_else(|e| e.into_inner());
                inner.active.stale = inner.active.source == TariffSource::Octopus;
                inner.active.last_error = Some(e.to_string());
                Err(e)
            }
        }
    }

    async fn fetch(&self, settings: &TariffSettings) -> Result<ActiveTariff, ExternalError> {
        let info = self
            .client
            .tariff(&settings.product_code, &settings.region)
            .await?;
        let now = Utc::now();
        let (from, to) = (
            self.history_start(now).await,
            now + chrono::Duration::days(2),
        );
        let unit_rates = self.client.rates(&info.unit_rates_url, from, to).await?;
        let standing_charges = self
            .client
            .rates(&info.standing_charges_url, from, to)
            .await?;
        if unit_rates.is_empty() {
            return Err(ExternalError::Decode("the tariff has no unit rates".into()));
        }
        let db_err = |e: sqlx::Error| ExternalError::Decode(format!("cache write failed: {e}"));
        tariff_cache::replace(&self.db, &info.tariff_code, Kind::Unit, &unit_rates)
            .await
            .map_err(db_err)?;
        tariff_cache::replace(
            &self.db,
            &info.tariff_code,
            Kind::Standing,
            &standing_charges,
        )
        .await
        .map_err(db_err)?;
        let meta = Meta {
            product_code: info.product_code.clone(),
            product_name: info.product_name.clone(),
            region: info.region.clone(),
            tariff_code: info.tariff_code.clone(),
            fetched_at: now,
        };
        kv::set(&self.db, META_KEY, &meta).await.map_err(db_err)?;
        Ok(ActiveTariff {
            source: TariffSource::Octopus,
            product_code: Some(info.product_code),
            product_name: Some(info.product_name),
            region: Some(info.region),
            tariff_code: Some(info.tariff_code),
            unit_rates,
            standing_charges,
            fetched_at: Some(now),
            stale: false,
            last_error: None,
            manual_unit_p: settings.manual_unit_rate_p,
            manual_standing_p: settings.manual_standing_charge_p,
        })
    }

    /// Where to start fetching rates: 35 days back, or the first stored
    /// reading when older, but never more than 400 days.
    async fn history_start(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        let first: Option<i64> = sqlx::query_scalar(
            "SELECT MIN(t) FROM (SELECT MIN(start_ts) AS t FROM rollup_daily UNION ALL SELECT MIN(ts) FROM readings)",
        )
        .fetch_one(&self.db)
        .await
        .ok()
        .flatten();
        let floor = now - chrono::Duration::days(MAX_HISTORY_DAYS);
        let default = now - chrono::Duration::days(HISTORY_DAYS);
        first
            .and_then(|ts| DateTime::from_timestamp(ts - 86_400, 0))
            .map_or(default, |f| f.min(default))
            .max(floor)
    }

    /// Saves new settings and switches to them (cache first, then a refresh).
    pub async fn update_settings(&self, settings: TariffSettings) -> Result<(), sqlx::Error> {
        kv::set(&self.db, SETTINGS_KEY, &settings).await?;
        let active = Self::from_cache(&self.db, &settings)
            .await
            .unwrap_or_else(|| ActiveTariff::manual(&settings));
        let mut inner = self.inner.write().unwrap_or_else(|e| e.into_inner());
        inner.settings = settings;
        inner.active = active;
        Ok(())
    }

    /// Octopus products for the settings picker, cached for 6 hours.
    pub async fn products(&self) -> Result<Vec<ProductSummary>, ExternalError> {
        if let Some((at, list)) = &self
            .inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .products
            && at.elapsed() < Duration::from_secs(6 * 3600)
        {
            return Ok(list.clone());
        }
        let list = self.client.products().await?;
        self.inner
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .products = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// Refreshes now and then every `every`.
    pub fn spawn_refresh_loop(self: Arc<Self>, every: Duration) {
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(every);
            loop {
                tick.tick().await;
                let _ = self.refresh().await;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn before_the_oldest_price_the_oldest_price_is_used() {
        let settings = TariffSettings::from_config(&TariffConfig::default());
        let mut t = ActiveTariff::manual(&settings);
        let start = Utc.with_ymd_and_hms(2026, 10, 1, 0, 0, 0).unwrap();
        t.source = TariffSource::Octopus;
        t.standing_charges = vec![RatePeriod {
            valid_from: start,
            valid_to: None,
            pence: 50.5,
        }];
        t.unit_rates = vec![RatePeriod {
            valid_from: start,
            valid_to: None,
            pence: 26.6,
        }];
        let before = Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap();
        assert_eq!(t.standing_charge_at(before), 50.5, "not the manual 46p");
        assert_eq!(t.unit_rate_at(before), 26.6);
        assert_eq!(t.unit_rate_at(start), 26.6);
    }
}
