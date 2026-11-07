// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Energy integration. Power is integrated over the *real* elapsed time
//! between readings (not an assumed tick), and the daily total resets at
//! midnight Europe/London.

use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Europe::London;
use tokio::sync::{broadcast, watch};

use crate::carbon::CarbonService;
use crate::models::Reading;
use crate::tariff::TariffService;

/// Gaps longer than this (source stopped, server suspended) are not
/// integrated, so a stale reading is not stretched over hours.
pub const MAX_GAP_S: f64 = 60.0;

/// Watt-hours used between two readings, holding the earlier power (left
/// Riemann sum), or zero across a long gap.
pub fn wh_between(prev_ts: DateTime<Utc>, prev_w: f64, ts: DateTime<Utc>) -> f64 {
    let dt = (ts - prev_ts).num_milliseconds() as f64 / 1000.0;
    if dt <= 0.0 || dt > MAX_GAP_S {
        0.0
    } else {
        prev_w * dt / 3600.0
    }
}

/// The local calendar day a timestamp belongs to.
pub fn london_date(ts: DateTime<Utc>) -> NaiveDate {
    ts.with_timezone(&London).date_naive()
}

/// The UTC instant of local midnight at the start of `date` (handles BST).
pub fn london_midnight_utc(date: NaiveDate) -> DateTime<Utc> {
    date.and_hms_opt(0, 0, 0)
        .and_then(|m| m.and_local_timezone(London).earliest())
        .map(|m| m.with_timezone(&Utc))
        .expect("midnight exists in Europe/London")
}

/// Running energy total for the current local day.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TodayEnergy {
    pub date: NaiveDate,
    pub wh: f64,
    /// Usage cost so far today in pence (energy times the unit rate valid
    /// when it was used; the standing charge is separate).
    pub usage_cost_p: f64,
    /// Estimated CO2 so far today in grams; `None` until intensity data exists.
    pub co2_g: Option<f64>,
    last: Option<(DateTime<Utc>, f64)>,
}

impl TodayEnergy {
    pub fn new(date: NaiveDate, wh: f64, usage_cost_p: f64) -> Self {
        Self {
            date,
            wh,
            usage_cost_p,
            co2_g: None,
            last: None,
        }
    }

    pub fn with_co2(mut self, co2_g: Option<f64>) -> Self {
        self.co2_g = co2_g;
        self
    }

    pub fn kwh(&self) -> f64 {
        self.wh / 1000.0
    }

    /// Adds a reading, costing each increment at `unit_rate_p(start of the
    /// increment)`. Energy that straddles midnight is split so the new day
    /// only gets its own share.
    #[cfg(test)]
    pub fn add(&mut self, reading: &Reading, unit_rate_p: &dyn Fn(DateTime<Utc>) -> f64) {
        self.add_with_co2(reading, unit_rate_p, &|_| None);
    }

    /// Like [`add`](Self::add), also estimating CO2 with the grid intensity
    /// (gCO2/kWh) valid at the start of each increment.
    pub fn add_with_co2(
        &mut self,
        reading: &Reading,
        unit_rate_p: &dyn Fn(DateTime<Utc>) -> f64,
        intensity: &dyn Fn(DateTime<Utc>) -> Option<f64>,
    ) {
        let date = london_date(reading.ts);
        if let Some((prev_ts, prev_w)) = self.last {
            let start = if date != self.date {
                // Start the new day with the part after midnight.
                let midnight = london_midnight_utc(date).max(prev_ts);
                *self = Self::new(date, 0.0, 0.0);
                midnight
            } else {
                prev_ts
            };
            let wh = wh_between(start, prev_w, reading.ts);
            self.wh += wh;
            self.usage_cost_p += wh / 1000.0 * unit_rate_p(start);
            if let Some(g) = intensity(start) {
                self.co2_g = Some(self.co2_g.unwrap_or(0.0) + wh / 1000.0 * g);
            }
        } else if date != self.date {
            *self = Self::new(date, 0.0, 0.0);
        }
        self.last = Some((reading.ts, reading.power.active_w));
    }
}

/// Consumes the reading stream and keeps today's total in a watch channel.
/// CO2 so far today from the stored half-hour slots, so intensity data that
/// arrives after start-up (or is corrected later) is applied to the whole day.
async fn stored_co2_today(
    db: &crate::storage::Db,
    carbon: &CarbonService,
    date: NaiveDate,
) -> Option<f64> {
    let slots = crate::cost::slots(db, london_midnight_utc(date).timestamp(), i64::MAX)
        .await
        .ok()?;
    crate::carbon::co2_for_slots(&slots, &carbon.data())
}

pub fn spawn_today_tracker(
    mut readings: broadcast::Receiver<Reading>,
    initial: TodayEnergy,
    tariff: Arc<TariffService>,
    carbon: Arc<CarbonService>,
    db: crate::storage::Db,
) -> watch::Receiver<TodayEnergy> {
    let (tx, rx) = watch::channel(initial);
    tokio::spawn(async move {
        let mut today = initial;
        let mut rebase = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            let msg = tokio::select! {
                msg = readings.recv() => msg,
                _ = rebase.tick() => {
                    if let Some(g) = stored_co2_today(&db, &carbon, today.date).await {
                        today.co2_g = Some(g);
                        tx.send_replace(today);
                    }
                    continue;
                }
            };
            match msg {
                Ok(reading) => {
                    let active = tariff.active();
                    let grid = carbon.data();
                    today.add_with_co2(&reading, &|ts| active.unit_rate_at(ts), &|ts| {
                        grid.at(ts).map(|p| p.value())
                    });
                    tx.send_replace(today);
                }
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!(skipped = n, "energy tracker lagged behind readings");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::reading;
    use chrono::{Duration, TimeZone};

    fn t(h: u32, m: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, h, m, s).unwrap()
    }

    #[test]
    fn integrates_over_real_elapsed_time() {
        // 1000 W for 3.6 s is exactly 1 Wh, whatever the tick.
        assert!(
            (wh_between(
                t(12, 0, 0),
                1000.0,
                t(12, 0, 0) + Duration::milliseconds(3600)
            ) - 1.0)
                .abs()
                < 1e-9
        );
        assert_eq!(
            wh_between(t(12, 0, 0), 1000.0, t(12, 5, 0)),
            0.0,
            "long gaps are skipped"
        );
        assert_eq!(
            wh_between(t(12, 0, 1), 1000.0, t(12, 0, 0)),
            0.0,
            "clock going backwards"
        );
    }

    #[test]
    fn one_hour_at_one_kilowatt_is_one_kwh() {
        let mut today = TodayEnergy::new(london_date(t(10, 0, 0)), 0.0, 0.0);
        let start = t(10, 0, 0);
        for i in 0..=3600 {
            today.add(
                &reading(start + Duration::seconds(i), 1000.0, 20.0, 50.0),
                &|_| 25.0,
            );
        }
        assert!((today.kwh() - 1.0).abs() < 1e-9);
        assert!((today.usage_cost_p - 25.0).abs() < 1e-9, "1 kWh at 25p");
    }

    #[test]
    fn irregular_ticks_give_the_same_total() {
        let mut today = TodayEnergy::new(london_date(t(10, 0, 0)), 0.0, 0.0);
        let mut ts = t(10, 0, 0);
        today.add(&reading(ts, 600.0, 20.0, 50.0), &|_| 0.0);
        for step_ms in [500, 1500, 900, 2100, 1000, 4000] {
            ts += Duration::milliseconds(step_ms);
            today.add(&reading(ts, 600.0, 20.0, 50.0), &|_| 0.0);
        }
        // 600 W for 10 s = 1.6667 Wh
        assert!((today.wh - 600.0 * 10.0 / 3600.0).abs() < 1e-9);
    }

    #[test]
    fn resets_at_london_midnight() {
        // 7 Nov is GMT, so London midnight is 00:00 UTC on 8 Nov.
        let before = Utc.with_ymd_and_hms(2026, 11, 7, 23, 59, 50).unwrap();
        let after = Utc.with_ymd_and_hms(2026, 11, 8, 0, 0, 10).unwrap();
        let mut today = TodayEnergy::new(london_date(before), 5000.0, 150.0);
        today.add(&reading(before, 3600.0, 20.0, 50.0), &|_| 30.0);
        today.add(&reading(after, 3600.0, 20.0, 50.0), &|_| 30.0);
        assert_eq!(today.date, NaiveDate::from_ymd_opt(2026, 11, 8).unwrap());
        // 10 s at 3600 W after midnight = 10 Wh, costing 0.3p.
        assert!((today.wh - 10.0).abs() < 1e-9);
        assert!((today.usage_cost_p - 0.3).abs() < 1e-9);
    }

    #[test]
    fn rate_changes_apply_from_the_moment_they_start() {
        let mut today = TodayEnergy::new(london_date(t(10, 0, 0)), 0.0, 0.0);
        let change = t(10, 30, 0);
        let rate = |ts: DateTime<Utc>| if ts < change { 20.0 } else { 40.0 };
        for i in 0..=3600 {
            today.add(
                &reading(t(10, 0, 0) + Duration::seconds(i), 1000.0, 20.0, 50.0),
                &rate,
            );
        }
        // Half a kWh at 20p and half at 40p.
        assert!((today.usage_cost_p - 30.0).abs() < 1e-9);
    }

    #[test]
    fn co2_uses_the_intensity_when_known() {
        let mut today = TodayEnergy::new(london_date(t(10, 0, 0)), 0.0, 0.0);
        assert_eq!(today.co2_g, None);
        let half = t(10, 30, 0);
        // Unknown intensity for the first half hour, 200 g/kWh after.
        let intensity = |ts: DateTime<Utc>| (ts >= half).then_some(200.0);
        for i in 0..=3600 {
            today.add_with_co2(
                &reading(t(10, 0, 0) + Duration::seconds(i), 1000.0, 20.0, 50.0),
                &|_| 0.0,
                &intensity,
            );
        }
        assert!(
            (today.co2_g.unwrap() - 100.0).abs() < 1e-6,
            "0.5 kWh x 200 g"
        );
    }

    #[test]
    fn london_midnight_in_winter_and_summer() {
        let winter = NaiveDate::from_ymd_opt(2026, 11, 8).unwrap();
        assert_eq!(
            london_midnight_utc(winter),
            Utc.with_ymd_and_hms(2026, 11, 8, 0, 0, 0).unwrap()
        );
        let summer = NaiveDate::from_ymd_opt(2026, 7, 2).unwrap();
        assert_eq!(
            london_midnight_utc(summer),
            Utc.with_ymd_and_hms(2026, 7, 1, 23, 0, 0).unwrap()
        );
    }

    #[test]
    fn summer_midnight_is_23_00_utc() {
        let ts = Utc.with_ymd_and_hms(2026, 7, 1, 23, 30, 0).unwrap();
        assert_eq!(
            london_date(ts),
            NaiveDate::from_ymd_opt(2026, 7, 2).unwrap()
        );
    }
}
