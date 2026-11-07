// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Grid carbon intensity: refreshed every 30 minutes from the Carbon
//! Intensity API and cached in SQLite. Startup never waits for the network.
//! Failures keep the cached data, marked stale, and retry with backoff.

use std::sync::{Arc, RwLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::energy::{london_date, london_midnight_utc};
use crate::external::ExternalError;
use crate::external::carbon::{CarbonClient, IntensityPeriod, outward_postcode};
use crate::storage::{Db, kv};

const SETTINGS_KEY: &str = "settings.carbon";
const META_KEY: &str = "carbon.meta";
/// Data older than this is reported as stale.
pub const FRESH_FOR_MIN: i64 = 30;
/// How far back each refresh fetches (for the 7-day CO2 estimate).
const HISTORY_DAYS: i64 = 8;

/// `GET/PUT /settings/carbon`. An empty postcode means national data.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CarbonSettings {
    pub postcode: String,
}

impl CarbonSettings {
    /// Normalises the postcode to its outward part, or rejects it.
    pub fn normalised(&self) -> Result<Self, String> {
        if self.postcode.trim().is_empty() {
            return Ok(Self::default());
        }
        outward_postcode(&self.postcode)
            .map(|postcode| Self { postcode })
            .ok_or_else(|| "Enter the first part of a UK postcode, for example MK40".into())
    }

    fn region_key(&self) -> String {
        if self.postcode.is_empty() {
            "national".into()
        } else {
            self.postcode.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Meta {
    region: String,
    region_name: Option<String>,
    fetched_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default)]
struct Inner {
    settings: CarbonSettings,
    periods: Vec<IntensityPeriod>,
    region_name: Option<String>,
    fetched_at: Option<DateTime<Utc>>,
    last_error: Option<String>,
}

/// A read-only view of the cached data.
#[derive(Debug, Clone)]
pub struct CarbonData {
    pub postcode: Option<String>,
    pub region_name: Option<String>,
    pub periods: Vec<IntensityPeriod>,
    pub fetched_at: Option<DateTime<Utc>>,
    pub stale: bool,
    pub last_error: Option<String>,
}

impl CarbonData {
    /// The period containing `ts`.
    pub fn at(&self, ts: DateTime<Utc>) -> Option<&IntensityPeriod> {
        self.periods.iter().find(|p| p.from <= ts && ts < p.to)
    }

    /// Periods overlapping `[from, to)`.
    pub fn between(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<&IntensityPeriod> {
        self.periods
            .iter()
            .filter(|p| p.to > from && p.from < to)
            .collect()
    }
}

/// Estimated grams of CO2 for half-hour energy slots: kWh x intensity
/// (actual when measured, otherwise forecast). Slots without data use the
/// average of the known slots; `None` when there is no intensity data at all.
pub fn co2_for_slots(slots: &[crate::cost::Slot], data: &CarbonData) -> Option<f64> {
    let with: Vec<(f64, Option<f64>)> = slots
        .iter()
        .map(|s| {
            let ts = DateTime::from_timestamp(s.start, 0).unwrap_or_default();
            (s.kwh, data.at(ts).map(IntensityPeriod::value))
        })
        .collect();
    let known: Vec<f64> = with.iter().filter_map(|(_, g)| *g).collect();
    if known.is_empty() {
        return None;
    }
    let avg = known.iter().sum::<f64>() / known.len() as f64;
    Some(with.iter().map(|(kwh, g)| kwh * g.unwrap_or(avg)).sum())
}

/// Stores the CO2 estimate on a day's rollup (when there are raw readings
/// and intensity data for it).
pub async fn refresh_day_co2(
    db: &Db,
    date: chrono::NaiveDate,
    data: &CarbonData,
) -> Result<Option<f64>, sqlx::Error> {
    let (start, end) = crate::storage::rollups::day_bounds(date);
    let slots = crate::cost::slots(db, start, end).await?;
    let co2 = if slots.is_empty() {
        None
    } else {
        co2_for_slots(&slots, data)
    };
    if let Some(g) = co2 {
        sqlx::query("UPDATE rollup_daily SET co2_g = ? WHERE date = ?")
            .bind(g)
            .bind(date.to_string())
            .execute(db)
            .await?;
    }
    Ok(co2)
}

/// The two-hour window (four half hours) with the lowest average intensity
/// among `periods`, as `(from, to, average)`.
pub fn cleanest_window(
    periods: &[&IntensityPeriod],
    slots: usize,
) -> Option<(DateTime<Utc>, DateTime<Utc>, f64)> {
    periods
        .windows(slots)
        .filter(|w| w.windows(2).all(|p| p[0].to == p[1].from))
        .map(|w| {
            (
                w[0].from,
                w[slots - 1].to,
                w.iter().map(|p| p.value()).sum::<f64>() / slots as f64,
            )
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

pub struct CarbonService {
    db: Db,
    client: CarbonClient,
    inner: RwLock<Inner>,
}

async fn load_cached(
    db: &Db,
    region: &str,
    since: i64,
) -> Result<Vec<IntensityPeriod>, sqlx::Error> {
    let rows: Vec<(i64, i64, f64, Option<f64>, String)> = sqlx::query_as(
        "SELECT from_ts, to_ts, forecast, actual, idx FROM carbon_intensity
         WHERE region = ? AND to_ts > ? ORDER BY from_ts",
    )
    .bind(region)
    .bind(since)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(f, t, forecast, actual, index)| {
            Some(IntensityPeriod {
                from: DateTime::from_timestamp(f, 0)?,
                to: DateTime::from_timestamp(t, 0)?,
                forecast,
                actual,
                index,
            })
        })
        .collect())
}

async fn store(db: &Db, region: &str, periods: &[IntensityPeriod]) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    for p in periods {
        sqlx::query(
            "INSERT INTO carbon_intensity (region, from_ts, to_ts, forecast, actual, idx) VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (region, from_ts) DO UPDATE SET
                 to_ts = excluded.to_ts, forecast = excluded.forecast,
                 actual = COALESCE(excluded.actual, actual), idx = excluded.idx",
        )
        .bind(region)
        .bind(p.from.timestamp())
        .bind(p.to.timestamp())
        .bind(p.forecast)
        .bind(p.actual)
        .bind(&p.index)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

fn history_start(now: DateTime<Utc>) -> DateTime<Utc> {
    london_midnight_utc(london_date(now)) - chrono::Duration::days(HISTORY_DAYS - 1)
}

impl CarbonService {
    /// Loads settings and cached periods. Never touches the network.
    pub async fn load(db: Db, client: CarbonClient, default_postcode: &str) -> Arc<Self> {
        let settings = match kv::get::<CarbonSettings>(&db, SETTINGS_KEY)
            .await
            .ok()
            .flatten()
        {
            Some(s) => s,
            None => CarbonSettings {
                postcode: default_postcode.into(),
            }
            .normalised()
            .unwrap_or_default(),
        };
        let mut inner = Inner {
            settings,
            ..Default::default()
        };
        Self::reload_cache(&db, &mut inner).await;
        Arc::new(Self {
            db,
            client,
            inner: RwLock::new(inner),
        })
    }

    async fn reload_cache(db: &Db, inner: &mut Inner) {
        let region = inner.settings.region_key();
        inner.periods = load_cached(db, &region, history_start(Utc::now()).timestamp())
            .await
            .unwrap_or_default();
        let meta: Option<Meta> = kv::get(db, META_KEY).await.ok().flatten();
        match meta.filter(|m| m.region == region) {
            Some(m) => {
                inner.region_name = m.region_name;
                inner.fetched_at = Some(m.fetched_at);
            }
            None => {
                inner.region_name = None;
                inner.fetched_at = None;
            }
        }
    }

    pub fn settings(&self) -> CarbonSettings {
        self.inner
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .settings
            .clone()
    }

    pub fn data(&self) -> CarbonData {
        let inner = self.inner.read().unwrap_or_else(|e| e.into_inner());
        let fresh = inner
            .fetched_at
            .is_some_and(|t| (Utc::now() - t).num_minutes() < FRESH_FOR_MIN);
        CarbonData {
            postcode: (!inner.settings.postcode.is_empty())
                .then(|| inner.settings.postcode.clone()),
            region_name: inner.region_name.clone(),
            periods: inner.periods.clone(),
            fetched_at: inner.fetched_at,
            stale: !fresh || inner.last_error.is_some(),
            last_error: inner.last_error.clone(),
        }
    }

    /// Fetches from the start of the 7-day window until 24 hours ahead
    /// (forecasts give today's cleanest hours).
    pub async fn refresh(&self) -> Result<(), ExternalError> {
        let settings = self.settings();
        let postcode = (!settings.postcode.is_empty()).then_some(settings.postcode.as_str());
        let now = Utc::now();
        let result = self
            .client
            .range(
                history_start(now),
                now + chrono::Duration::hours(24),
                postcode,
            )
            .await;
        let (periods, mut region_name) = match result {
            Ok(r) => r,
            Err(e) => {
                tracing::warn!(error = %e, "carbon intensity refresh failed, keeping cached data");
                self.inner
                    .write()
                    .unwrap_or_else(|e| e.into_inner())
                    .last_error = Some(e.to_string());
                return Err(e);
            }
        };
        if periods.is_empty() {
            let e = ExternalError::Decode("no intensity data".into());
            self.inner
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .last_error = Some(e.to_string());
            return Err(e);
        }
        if postcode.is_none() {
            region_name = Some("Great Britain".into());
        }
        let region = settings.region_key();
        let db_err = |e: sqlx::Error| ExternalError::Decode(format!("cache write failed: {e}"));
        store(&self.db, &region, &periods).await.map_err(db_err)?;
        let meta = Meta {
            region: region.clone(),
            region_name: region_name.clone(),
            fetched_at: now,
        };
        kv::set(&self.db, META_KEY, &meta).await.map_err(db_err)?;
        let cached = load_cached(&self.db, &region, history_start(now).timestamp())
            .await
            .map_err(db_err)?;
        let mut inner = self.inner.write().unwrap_or_else(|e| e.into_inner());
        inner.periods = cached;
        inner.region_name = region_name;
        inner.fetched_at = Some(now);
        inner.last_error = None;
        tracing::info!(%region, "carbon intensity refreshed");
        Ok(())
    }

    pub async fn update_settings(&self, settings: CarbonSettings) -> Result<(), sqlx::Error> {
        kv::set(&self.db, SETTINGS_KEY, &settings).await?;
        let mut fresh = Inner {
            settings,
            ..Default::default()
        };
        Self::reload_cache(&self.db, &mut fresh).await;
        *self.inner.write().unwrap_or_else(|e| e.into_inner()) = fresh;
        Ok(())
    }

    /// Refreshes every 30 minutes; after a failure retries after 1, 2, 4 ...
    /// minutes (up to 30).
    pub fn spawn_refresh_loop(self: Arc<Self>) {
        tokio::spawn(async move {
            let mut failures = 0u32;
            loop {
                let wait = match self.refresh().await {
                    Ok(()) => {
                        failures = 0;
                        Duration::from_secs(FRESH_FOR_MIN as u64 * 60)
                    }
                    Err(_) => {
                        failures += 1;
                        backoff(failures)
                    }
                };
                tokio::time::sleep(wait).await;
            }
        });
    }
}

/// 1, 2, 4, 8, 16, then 30 minutes.
pub fn backoff(failures: u32) -> Duration {
    let minutes = 1u64 << failures.saturating_sub(1).min(5);
    Duration::from_secs(minutes.min(FRESH_FOR_MIN as u64) * 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::Slot;
    use chrono::TimeZone;

    fn period(h: u32, m: u32, g: f64) -> IntensityPeriod {
        let from = Utc.with_ymd_and_hms(2026, 11, 7, h, m, 0).unwrap();
        IntensityPeriod {
            from,
            to: from + chrono::Duration::minutes(30),
            forecast: g,
            actual: None,
            index: "moderate".into(),
        }
    }

    fn data(periods: Vec<IntensityPeriod>) -> CarbonData {
        CarbonData {
            postcode: None,
            region_name: None,
            periods,
            fetched_at: None,
            stale: false,
            last_error: None,
        }
    }

    #[test]
    fn co2_is_kwh_times_intensity_with_gaps_averaged() {
        let d = data(vec![period(10, 0, 100.0), period(11, 0, 300.0)]);
        let slot = |h: u32, m: u32, kwh: f64| Slot {
            start: Utc
                .with_ymd_and_hms(2026, 11, 7, h, m, 0)
                .unwrap()
                .timestamp(),
            kwh,
        };
        // 1 kWh at 100 g, 1 kWh at 300 g, 1 kWh with no data at the 200 g average.
        let g =
            co2_for_slots(&[slot(10, 0, 1.0), slot(11, 0, 1.0), slot(10, 30, 1.0)], &d).unwrap();
        assert!((g - 600.0).abs() < 1e-9);
        assert_eq!(co2_for_slots(&[slot(10, 0, 1.0)], &data(vec![])), None);
    }

    #[test]
    fn cleanest_two_hours() {
        let values = [200.0, 150.0, 90.0, 80.0, 85.0, 95.0, 160.0, 210.0];
        let ps: Vec<IntensityPeriod> = values
            .iter()
            .enumerate()
            .map(|(i, g)| period(1 + (i as u32) / 2, 30 * (i as u32 % 2), *g))
            .collect();
        let refs: Vec<&IntensityPeriod> = ps.iter().collect();
        let (from, to, avg) = cleanest_window(&refs, 4).unwrap();
        assert_eq!(from, ps[2].from);
        assert_eq!(to, ps[5].to);
        assert!((avg - 87.5).abs() < 1e-9);
    }

    #[test]
    fn backoff_doubles_to_thirty_minutes() {
        let mins: Vec<u64> = (1..=7).map(|n| backoff(n).as_secs() / 60).collect();
        assert_eq!(mins, vec![1, 2, 4, 8, 16, 30, 30]);
    }

    #[test]
    fn settings_normalise_postcodes() {
        let s = CarbonSettings {
            postcode: "mk40 3ab".into(),
        }
        .normalised()
        .unwrap();
        assert_eq!(s.postcode, "MK40");
        assert_eq!(
            CarbonSettings {
                postcode: " ".into()
            }
            .normalised()
            .unwrap()
            .postcode,
            ""
        );
        assert!(
            CarbonSettings {
                postcode: "nowhere".into()
            }
            .normalised()
            .is_err()
        );
    }
}
