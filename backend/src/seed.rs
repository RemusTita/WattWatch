// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `wattwatch seed-history --days N`: fills the past N days (and today up to
//! now) with demo history from the typical-day fixture, so charts and the
//! energy screens have something to show. Each day gets a seeded scale factor
//! so the week does not look identical. Existing readings are never
//! overwritten.

use chrono::{DateTime, Days, Utc};

use crate::energy::{london_date, london_midnight_utc};
use crate::fixtures::SplitMix64;
use crate::models::Fixture;
use crate::storage::Db;
use crate::storage::readings::{BUCKET_S, Bucket};

/// The buckets for `days` full days before today plus today until `now`.
pub fn demo_buckets(fixture: &Fixture, days: u32, now: DateTime<Utc>) -> Vec<Bucket> {
    let mut rng = SplitMix64::new(0x5345_4544_4849_5354); // "SEEDHIST"
    let today = london_date(now);
    let mut out = Vec::new();
    for back in (0..=days).rev() {
        let date = today
            .checked_sub_days(Days::new(u64::from(back)))
            .expect("date in range");
        let next = date.checked_add_days(Days::new(1)).expect("date in range");
        let (start, end) = (
            london_midnight_utc(date).timestamp(),
            london_midnight_utc(next).timestamp().min(now.timestamp()),
        );
        // Weekends and colder days use more; 0.75 to 1.35 of the fixture.
        let scale = 0.75 + 0.6 * rng.next_f64();
        let mut ts = start;
        while ts + BUCKET_S <= end {
            let offset = ((ts - start) % 86_400) as u32;
            let p = fixture.readings.samples[((offset / fixture.readings.interval_s) as usize)
                .min(fixture.readings.samples.len() - 1)]
            .at_nominal_voltage();
            let e = fixture.environment.samples[((offset / fixture.environment.interval_s)
                as usize)
                .min(fixture.environment.samples.len() - 1)];
            let w = p.active_w * scale;
            out.push(Bucket {
                ts,
                samples: 10,
                voltage_v: p.voltage_v,
                current_a: p.current_a * scale,
                active_w: w,
                max_active_w: w,
                apparent_va: p.apparent_va * scale,
                power_factor: p.power_factor,
                frequency_hz: p.frequency_hz,
                temperature_c: e.temperature_c,
                humidity_pct: e.humidity_pct,
                energy_wh: w * BUCKET_S as f64 / 3600.0,
            });
            ts += BUCKET_S;
        }
    }
    out
}

/// Inserts the demo history (skipping buckets that already exist) and
/// rebuilds the rollups and costs. Returns the number of buckets inserted.
pub async fn seed_history(
    db: &Db,
    fixture: &Fixture,
    days: u32,
    now: DateTime<Utc>,
    tariff: &crate::tariff::ActiveTariff,
) -> Result<u64, sqlx::Error> {
    let buckets = demo_buckets(fixture, days, now);
    let mut inserted = 0;
    for chunk in buckets.chunks(2000) {
        let mut tx = db.begin().await?;
        for b in chunk {
            inserted += sqlx::query(
                "INSERT OR IGNORE INTO readings (ts, samples, voltage_v, current_a, active_w, max_active_w,
                     apparent_va, power_factor, frequency_hz, temperature_c, humidity_pct, energy_wh)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(b.ts)
            .bind(b.samples)
            .bind(b.voltage_v)
            .bind(b.current_a)
            .bind(b.active_w)
            .bind(b.max_active_w)
            .bind(b.apparent_va)
            .bind(b.power_factor)
            .bind(b.frequency_hz)
            .bind(b.temperature_c)
            .bind(b.humidity_pct)
            .bind(b.energy_wh)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        }
        tx.commit().await?;
    }
    if let Some(first) = buckets.first() {
        crate::cost::refresh_since(db, first.ts, now, tariff).await?;
    }
    Ok(inserted)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::connect_memory;
    use chrono::{NaiveDate, TimeZone};

    #[tokio::test]
    async fn seeds_whole_days_and_rollups_without_overwriting() {
        let db = connect_memory().await.unwrap();
        let now = Utc.with_ymd_and_hms(2026, 11, 7, 12, 0, 0).unwrap();
        let fixture = crate::fixtures::typical_day();
        let tariff = crate::tariff::ActiveTariff::manual(
            &crate::tariff::TariffSettings::from_config(&crate::config::TariffConfig::default()),
        );
        let n = seed_history(&db, &fixture, 7, now, &tariff).await.unwrap();
        assert_eq!(n, 7 * 8640 + 12 * 360);

        let days = crate::storage::rollups::days(
            &db,
            NaiveDate::from_ymd_opt(2026, 10, 31).unwrap(),
            NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(days.len(), 8);
        for d in &days[..7] {
            assert_eq!(d.hours, 24);
            let kwh = d.energy_wh / 1000.0;
            assert!((5.0..11.0).contains(&kwh), "{} used {kwh} kWh", d.date);
        }
        assert_eq!(days[7].hours, 12, "today stops at now");
        let d = &days[0];
        let expected = d.energy_wh / 1000.0 * 24.5;
        assert!(
            (d.usage_cost_p.unwrap() - expected).abs() < 1e-6,
            "costed at the manual rate"
        );

        // Seeding again inserts nothing and is reproducible.
        assert_eq!(
            seed_history(&db, &fixture, 7, now, &tariff).await.unwrap(),
            0
        );
        assert_eq!(
            demo_buckets(&fixture, 2, now),
            demo_buckets(&fixture, 2, now)
        );
    }
}
