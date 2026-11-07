// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Hourly and daily rollups of the 10-second readings, so long ranges (week,
//! month, year) stay fast after raw readings are deleted. Days follow
//! Europe/London: London's offsets are whole hours, so UTC hours fit exactly
//! inside local days, which have 23, 24 or 25 hours around clock changes.

use chrono::{DateTime, Days, NaiveDate, Utc};
use sqlx::FromRow;

use super::Db;
use crate::energy::{london_date, london_midnight_utc};

pub const HOUR_S: i64 = 3600;

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct HourRollup {
    pub ts: i64,
    pub samples: i64,
    pub energy_wh: f64,
    pub avg_active_w: f64,
    pub max_active_w: f64,
    pub max_active_ts: i64,
    pub min_active_w: f64,
    pub avg_voltage_v: f64,
    pub min_voltage_v: f64,
    pub max_voltage_v: f64,
    pub avg_current_a: f64,
    pub max_current_a: f64,
    pub avg_temperature_c: f64,
    pub min_temperature_c: f64,
    pub max_temperature_c: f64,
    pub avg_humidity_pct: f64,
    pub min_humidity_pct: f64,
    pub max_humidity_pct: f64,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct DayRollup {
    pub date: String,
    pub start_ts: i64,
    pub end_ts: i64,
    pub hours: i64,
    pub energy_wh: f64,
    pub max_active_w: f64,
    pub max_active_ts: i64,
    pub base_load_w: f64,
    pub avg_temperature_c: f64,
    pub min_temperature_c: f64,
    pub max_temperature_c: f64,
    pub avg_humidity_pct: f64,
    pub min_humidity_pct: f64,
    pub max_humidity_pct: f64,
    pub usage_cost_p: Option<f64>,
    pub standing_charge_p: Option<f64>,
    pub co2_g: Option<f64>,
}

/// `[start, end)` of a local day in Unix seconds.
pub fn day_bounds(date: NaiveDate) -> (i64, i64) {
    let next = date.checked_add_days(Days::new(1)).expect("date in range");
    (
        london_midnight_utc(date).timestamp(),
        london_midnight_utc(next).timestamp(),
    )
}

/// Recomputes the hourly rollups for every hour in `[from, to)`.
pub async fn refresh_hours(db: &Db, from: i64, to: i64) -> Result<(), sqlx::Error> {
    let from = from.div_euclid(HOUR_S) * HOUR_S;
    sqlx::query(
        "INSERT OR REPLACE INTO rollup_hourly
         SELECT (r.ts / 3600) * 3600 AS hour,
                SUM(r.samples), SUM(r.energy_wh),
                AVG(r.active_w), MAX(r.max_active_w),
                (SELECT p.ts FROM readings p
                  WHERE p.ts >= (r.ts / 3600) * 3600 AND p.ts < (r.ts / 3600) * 3600 + 3600
                  ORDER BY p.max_active_w DESC, p.ts LIMIT 1),
                MIN(r.active_w),
                AVG(r.voltage_v), MIN(r.voltage_v), MAX(r.voltage_v),
                AVG(r.current_a), MAX(r.current_a),
                AVG(r.temperature_c), MIN(r.temperature_c), MAX(r.temperature_c),
                AVG(r.humidity_pct), MIN(r.humidity_pct), MAX(r.humidity_pct)
         FROM readings r
         WHERE r.ts >= ? AND r.ts < ?
         GROUP BY hour",
    )
    .bind(from)
    .bind(to)
    .execute(db)
    .await?;
    Ok(())
}

/// Recomputes one local day from its hourly rollups.
pub async fn refresh_day(db: &Db, date: NaiveDate) -> Result<(), sqlx::Error> {
    let (start, end) = day_bounds(date);
    // Upsert so the cost columns (filled in by the cost engine) survive.
    sqlx::query(
        "INSERT INTO rollup_daily (date, start_ts, end_ts, hours, energy_wh, max_active_w, max_active_ts,
             base_load_w, avg_temperature_c, min_temperature_c, max_temperature_c,
             avg_humidity_pct, min_humidity_pct, max_humidity_pct)
         SELECT ?, ?, ?, COUNT(*), SUM(h.energy_wh),
                MAX(h.max_active_w),
                (SELECT p.max_active_ts FROM rollup_hourly p WHERE p.ts >= ? AND p.ts < ?
                  ORDER BY p.max_active_w DESC, p.ts LIMIT 1),
                MIN(h.avg_active_w),
                AVG(h.avg_temperature_c), MIN(h.min_temperature_c), MAX(h.max_temperature_c),
                AVG(h.avg_humidity_pct), MIN(h.min_humidity_pct), MAX(h.max_humidity_pct)
         FROM rollup_hourly h
         WHERE h.ts >= ? AND h.ts < ?
         HAVING COUNT(*) > 0
         ON CONFLICT (date) DO UPDATE SET
             hours = excluded.hours, energy_wh = excluded.energy_wh,
             max_active_w = excluded.max_active_w, max_active_ts = excluded.max_active_ts,
             base_load_w = excluded.base_load_w,
             avg_temperature_c = excluded.avg_temperature_c,
             min_temperature_c = excluded.min_temperature_c,
             max_temperature_c = excluded.max_temperature_c,
             avg_humidity_pct = excluded.avg_humidity_pct,
             min_humidity_pct = excluded.min_humidity_pct,
             max_humidity_pct = excluded.max_humidity_pct",
    )
    .bind(date.to_string())
    .bind(start)
    .bind(end)
    .bind(start)
    .bind(end)
    .bind(start)
    .bind(end)
    .execute(db)
    .await?;
    Ok(())
}

/// Brings rollups up to date for everything from `since` until now.
pub async fn refresh_since(db: &Db, since: i64, now: DateTime<Utc>) -> Result<(), sqlx::Error> {
    refresh_hours(db, since, now.timestamp() + HOUR_S).await?;
    let first = london_date(DateTime::from_timestamp(since, 0).unwrap_or(now));
    let last = london_date(now);
    let mut date = first;
    while date <= last {
        refresh_day(db, date).await?;
        date = date.checked_add_days(Days::new(1)).expect("date in range");
    }
    Ok(())
}

pub async fn hours(db: &Db, from: i64, to: i64) -> Result<Vec<HourRollup>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM rollup_hourly WHERE ts >= ? AND ts < ? ORDER BY ts")
        .bind(from)
        .bind(to)
        .fetch_all(db)
        .await
}

pub async fn days(db: &Db, from: NaiveDate, to: NaiveDate) -> Result<Vec<DayRollup>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM rollup_daily WHERE date >= ? AND date <= ? ORDER BY date")
        .bind(from.to_string())
        .bind(to.to_string())
        .fetch_all(db)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::connect_memory;
    use crate::storage::readings::{Bucket, insert_batch};
    use chrono::TimeZone;

    fn bucket(ts: i64, w: f64) -> Bucket {
        Bucket {
            ts,
            samples: 10,
            voltage_v: 240.0,
            current_a: w / 240.0,
            active_w: w,
            max_active_w: w + 50.0,
            apparent_va: w,
            power_factor: 1.0,
            frequency_hz: 50.0,
            temperature_c: 20.0,
            humidity_pct: 50.0,
            energy_wh: w * 10.0 / 3600.0,
        }
    }

    /// One bucket per minute at `w` watts for every minute of `[from, to)`.
    async fn fill(db: &Db, from: i64, to: i64, w: impl Fn(i64) -> f64) {
        let rows: Vec<Bucket> = (from..to).step_by(60).map(|ts| bucket(ts, w(ts))).collect();
        insert_batch(db, &rows).await.unwrap();
    }

    #[test]
    fn days_have_23_24_or_25_hours() {
        let len = |y, m, d| {
            let (s, e) = day_bounds(NaiveDate::from_ymd_opt(y, m, d).unwrap());
            (e - s) / 3600
        };
        assert_eq!(len(2026, 3, 29), 23, "clocks go forward");
        assert_eq!(len(2026, 10, 25), 25, "clocks go back");
        assert_eq!(len(2026, 11, 7), 24);
    }

    #[tokio::test]
    async fn hourly_rollup_sums_energy_and_finds_the_peak() {
        let db = connect_memory().await.unwrap();
        let h = Utc
            .with_ymd_and_hms(2026, 11, 7, 18, 0, 0)
            .unwrap()
            .timestamp();
        fill(
            &db,
            h,
            h + 3600,
            |ts| if ts == h + 360 { 2000.0 } else { 300.0 },
        )
        .await;
        refresh_hours(&db, h, h + 3600).await.unwrap();
        let r = &hours(&db, h, h + 3600).await.unwrap()[0];
        assert_eq!(r.max_active_w, 2050.0);
        assert_eq!(r.max_active_ts, h + 360);
        assert_eq!(r.min_active_w, 300.0);
        let expected: f64 = 59.0 * 300.0 * 10.0 / 3600.0 + 2000.0 * 10.0 / 3600.0;
        assert!((r.energy_wh - expected).abs() < 1e-9);
    }

    #[tokio::test]
    async fn daily_rollup_follows_london_days_across_the_clock_change() {
        let db = connect_memory().await.unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 10, 25).unwrap();
        let (start, end) = day_bounds(date);
        // A little before and after the day too, which must not be counted.
        fill(&db, start - 3600, end + 3600, |ts| {
            if (start..end).contains(&ts) {
                360.0
            } else {
                9999.0
            }
        })
        .await;
        refresh_since(
            &db,
            start - 3600,
            DateTime::from_timestamp(end + 3600, 0).unwrap(),
        )
        .await
        .unwrap();
        let d = &days(&db, date, date).await.unwrap()[0];
        assert_eq!(d.hours, 25);
        // 25 h of one 10-second bucket per minute at 360 W.
        let expected = 25.0 * 60.0 * 360.0 * 10.0 / 3600.0;
        assert!((d.energy_wh - expected).abs() < 1e-6);
        assert_eq!(d.base_load_w, 360.0);
        assert_eq!(d.date, "2026-10-25");
    }

    #[tokio::test]
    async fn base_load_is_the_quietest_hour() {
        let db = connect_memory().await.unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 11, 7).unwrap();
        let (start, end) = day_bounds(date);
        fill(&db, start, end, |ts| {
            if (ts - start) / 3600 == 3 {
                118.0
            } else {
                500.0
            }
        })
        .await;
        refresh_since(&db, start, DateTime::from_timestamp(end, 0).unwrap())
            .await
            .unwrap();
        assert_eq!(days(&db, date, date).await.unwrap()[0].base_load_w, 118.0);
    }
}
