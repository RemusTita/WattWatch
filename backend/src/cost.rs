// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Cost engine. Cost = sum over half-hour slots of (kWh in the slot x unit
//! rate valid at the start of the slot) + the standing charge for each local
//! day. Flat tariffs, mid-day price changes and half-hourly Agile prices are
//! all handled the same way, through rate periods.

use std::time::Duration;

use chrono::{DateTime, Days, NaiveDate, Utc};

use crate::energy::{london_date, london_midnight_utc};
use crate::storage::{Db, rollups};
use crate::tariff::{ActiveTariff, TariffService};

/// Energy used in one half-hour slot starting at `start` (Unix seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slot {
    pub start: i64,
    pub kwh: f64,
}

/// Usage cost in pence.
pub fn usage_cost_p(slots: &[Slot], tariff: &ActiveTariff) -> f64 {
    slots
        .iter()
        .map(|s| {
            s.kwh * tariff.unit_rate_at(DateTime::from_timestamp(s.start, 0).unwrap_or_default())
        })
        .sum()
}

/// Standing charge for one local day, in pence (the rate valid at the start of the day).
pub fn standing_p(date: NaiveDate, tariff: &ActiveTariff) -> f64 {
    tariff.standing_charge_at(london_midnight_utc(date))
}

/// Half-hour energy slots from the stored readings in `[from, to)`.
pub async fn slots(db: &Db, from: i64, to: i64) -> Result<Vec<Slot>, sqlx::Error> {
    let rows: Vec<(i64, f64)> = sqlx::query_as(
        "SELECT (ts / 1800) * 1800 AS slot, SUM(energy_wh) / 1000.0
         FROM readings WHERE ts >= ? AND ts < ? GROUP BY slot ORDER BY slot",
    )
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(start, kwh)| Slot { start, kwh })
        .collect())
}

/// Stores the usage cost and standing charge on a day's rollup. Days whose
/// raw readings have been deleted keep the cost computed earlier.
pub async fn refresh_day_cost(
    db: &Db,
    date: NaiveDate,
    tariff: &ActiveTariff,
) -> Result<(), sqlx::Error> {
    let (start, end) = rollups::day_bounds(date);
    let day_slots = slots(db, start, end).await?;
    if day_slots.is_empty() {
        return Ok(());
    }
    sqlx::query("UPDATE rollup_daily SET usage_cost_p = ?, standing_charge_p = ? WHERE date = ?")
        .bind(usage_cost_p(&day_slots, tariff))
        .bind(standing_p(date, tariff))
        .bind(date.to_string())
        .execute(db)
        .await?;
    Ok(())
}

/// Rollups plus costs for every day from `since` until now.
pub async fn refresh_since(
    db: &Db,
    since: i64,
    now: DateTime<Utc>,
    tariff: &ActiveTariff,
) -> Result<(), sqlx::Error> {
    rollups::refresh_since(db, since, now).await?;
    let mut date = london_date(DateTime::from_timestamp(since, 0).unwrap_or(now));
    while date <= london_date(now) {
        refresh_day_cost(db, date, tariff).await?;
        date = date.checked_add_days(Days::new(1)).expect("date in range");
    }
    Ok(())
}

/// Rollups, costs and CO2 for every day from `since` until now.
pub async fn refresh_all_since(
    db: &Db,
    since: i64,
    now: DateTime<Utc>,
    tariff: &ActiveTariff,
    carbon: &crate::carbon::CarbonData,
) -> Result<(), sqlx::Error> {
    refresh_since(db, since, now, tariff).await?;
    let mut date = london_date(DateTime::from_timestamp(since, 0).unwrap_or(now));
    while date <= london_date(now) {
        crate::carbon::refresh_day_co2(db, date, carbon).await?;
        date = date.checked_add_days(Days::new(1)).expect("date in range");
    }
    Ok(())
}

/// Recomputes the stored usage cost and standing charge of every day from
/// `since` until now (days that still have raw readings), for example after
/// the tariff changed.
pub async fn recost_since(
    db: &Db,
    since: i64,
    now: DateTime<Utc>,
    tariff: &ActiveTariff,
) -> Result<(), sqlx::Error> {
    let mut date = london_date(DateTime::from_timestamp(since, 0).unwrap_or(now));
    while date <= london_date(now) {
        refresh_day_cost(db, date, tariff).await?;
        date = date.checked_add_days(Days::new(1)).expect("date in range");
    }
    Ok(())
}

/// Identifies the rates in use, so a change can be noticed.
fn tariff_key(t: &ActiveTariff, now: DateTime<Utc>) -> String {
    format!(
        "{:?}|{:?}|{:?}|{}|{}|{}",
        t.source,
        t.tariff_code,
        t.fetched_at,
        t.unit_rates.len(),
        t.unit_rate_at(now),
        t.standing_charge_at(now)
    )
}

/// Keeps rollups, costs and CO2 up to date:
/// - on start, everything back to `retention_days` (raw readings older than
///   that are gone, so their stored costs stay as they are);
/// - every five minutes, the last two hours (and so yesterday just after
///   midnight);
/// - within a minute of the tariff changing (new Octopus rates, another plan
///   or new manual rates), the costs of every day still in raw readings, so
///   week, month and year totals use one consistent set of rates.
pub fn spawn_rollup_job(
    db: Db,
    tariff: std::sync::Arc<TariffService>,
    carbon: std::sync::Arc<crate::carbon::CarbonService>,
    retention_days: i64,
) {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(Duration::from_secs(60));
        let full = retention_days.max(1) * 86_400;
        let mut tick: u64 = 0;
        let mut last_key = String::new();
        loop {
            every.tick().await;
            let now = Utc::now();
            let active = tariff.active();
            let key = tariff_key(&active, now);
            let result = if tick == 0 {
                refresh_all_since(&db, now.timestamp() - full, now, &active, &carbon.data()).await
            } else if key != last_key {
                tracing::info!("tariff changed, recosting stored days");
                recost_since(&db, now.timestamp() - full, now, &active).await
            } else if tick.is_multiple_of(5) {
                refresh_all_since(
                    &db,
                    now.timestamp() - 2 * 3600,
                    now,
                    &active,
                    &carbon.data(),
                )
                .await
            } else {
                Ok(())
            };
            if let Err(e) = result {
                tracing::warn!(error = %e, "rollup refresh failed");
            }
            last_key = key;
            tick += 1;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::external::octopus::RatePeriod;
    use crate::tariff::{TariffMode, TariffSettings};
    use chrono::TimeZone;

    fn settings() -> TariffSettings {
        TariffSettings {
            mode: TariffMode::Manual,
            product_code: "VAR-22-11-01".into(),
            region: "A".into(),
            manual_unit_rate_p: 24.5,
            manual_standing_charge_p: 46.0,
        }
    }

    fn t(h: u32, m: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, h, m, 0).unwrap()
    }

    fn slot(h: u32, m: u32, kwh: f64) -> Slot {
        Slot {
            start: t(h, m).timestamp(),
            kwh,
        }
    }

    #[test]
    fn flat_rate_is_kwh_times_rate() {
        let tariff = ActiveTariff::manual(&settings());
        let s = [slot(8, 0, 1.0), slot(18, 30, 2.0)];
        assert!((usage_cost_p(&s, &tariff) - 73.5).abs() < 1e-9);
        assert_eq!(
            standing_p(NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(), &tariff),
            46.0
        );
    }

    #[test]
    fn a_price_change_mid_day_applies_from_its_start() {
        let mut tariff = ActiveTariff::manual(&settings());
        tariff.unit_rates = vec![
            RatePeriod {
                valid_from: t(0, 0),
                valid_to: Some(t(12, 0)),
                pence: 20.0,
            },
            RatePeriod {
                valid_from: t(12, 0),
                valid_to: None,
                pence: 30.0,
            },
        ];
        let s = [slot(11, 30, 1.0), slot(12, 0, 1.0)];
        assert!((usage_cost_p(&s, &tariff) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn half_hourly_agile_prices_cost_each_slot() {
        let mut tariff = ActiveTariff::manual(&settings());
        tariff.unit_rates = (0..48)
            .map(|i| RatePeriod {
                valid_from: t(0, 0) + chrono::Duration::minutes(30 * i),
                valid_to: Some(t(0, 0) + chrono::Duration::minutes(30 * (i + 1))),
                pence: if (32..38).contains(&i) { 40.0 } else { 15.0 }, // 16:00 to 19:00 peak
            })
            .collect();
        let s = [slot(3, 0, 0.5), slot(17, 0, 0.5), slot(17, 30, 1.0)];
        assert!((usage_cost_p(&s, &tariff) - (7.5 + 20.0 + 40.0)).abs() < 1e-9);
    }

    #[test]
    fn gaps_use_the_earliest_price_before_and_the_manual_rate_after() {
        let mut tariff = ActiveTariff::manual(&settings());
        tariff.unit_rates = vec![RatePeriod {
            valid_from: t(12, 0),
            valid_to: Some(t(13, 0)),
            pence: 30.0,
        }];
        // Before the oldest price: that price is the best estimate.
        assert!((usage_cost_p(&[slot(6, 0, 1.0)], &tariff) - 30.0).abs() < 1e-9);
        // After the newest (for example Agile prices not published yet): manual.
        assert!((usage_cost_p(&[slot(14, 0, 1.0)], &tariff) - 24.5).abs() < 1e-9);
    }

    #[tokio::test]
    async fn day_costs_are_stored_on_the_rollup() {
        use crate::storage::readings::{Bucket, insert_batch};
        let db = crate::storage::connect_memory().await.unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let (start, _) = rollups::day_bounds(date);
        // 1 kWh in the first hour: 360 buckets at 1000 W.
        let rows: Vec<Bucket> = (0..360)
            .map(|i| Bucket {
                ts: start + i * 10,
                samples: 10,
                voltage_v: 240.0,
                current_a: 4.0,
                active_w: 1000.0,
                max_active_w: 1000.0,
                apparent_va: 1000.0,
                power_factor: 1.0,
                frequency_hz: 50.0,
                temperature_c: 20.0,
                humidity_pct: 50.0,
                energy_wh: 1000.0 * 10.0 / 3600.0,
            })
            .collect();
        insert_batch(&db, &rows).await.unwrap();
        let tariff = ActiveTariff::manual(&settings());
        refresh_since(
            &db,
            start,
            DateTime::from_timestamp(start + 7200, 0).unwrap(),
            &tariff,
        )
        .await
        .unwrap();
        let (usage, standing): (f64, f64) = sqlx::query_as(
            "SELECT usage_cost_p, standing_charge_p FROM rollup_daily WHERE date = '2026-11-07'",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert!((usage - 24.5).abs() < 1e-6);
        assert_eq!(standing, 46.0);
    }
}
