// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Replays a fixture file. Wall-clock time is mapped onto the scenario (looping
//! at the end) and every reading is stamped with the *current* time, so the
//! stored history is consistent with real time.

use chrono::{DateTime, NaiveTime, Utc};
use chrono_tz::Europe::London;

use super::{DataSource, SourceError};
use crate::models::{Fixture, Reading, Series};

/// Where scenario time zero sits on the wall clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Anchor {
    /// Scenario offset is the time of day in Europe/London, so a 24 h scenario's
    /// evening peak happens in the real evening.
    LocalMidnight,
    /// Scenario starts at this instant (used for short demo scenarios).
    Start(DateTime<Utc>),
}

pub struct JsonReplaySource {
    fixture: Fixture,
    anchor: Anchor,
    /// Replay speed, 1.0 is real time. Only applies to [`Anchor::Start`].
    speed: f64,
}

impl JsonReplaySource {
    pub fn new(fixture: Fixture, anchor: Anchor, speed: f64) -> Self {
        Self {
            fixture,
            anchor,
            speed,
        }
    }

    /// Picks the natural anchor: 24 h scenarios follow the local clock,
    /// shorter ones start now.
    pub fn starting_at(fixture: Fixture, now: DateTime<Utc>, speed: f64) -> Self {
        let anchor = if fixture.duration_s() == 86_400 && speed == 1.0 {
            Anchor::LocalMidnight
        } else {
            Anchor::Start(now)
        };
        Self::new(fixture, anchor, speed)
    }

    pub fn fixture(&self) -> &Fixture {
        &self.fixture
    }

    /// Seconds into the scenario at `now`, or `None` once a non-looping
    /// scenario has finished.
    pub fn offset_s(&self, now: DateTime<Utc>) -> Option<f64> {
        let duration = self.fixture.duration_s() as f64;
        let elapsed = match self.anchor {
            Anchor::LocalMidnight => {
                let local = now.with_timezone(&London);
                let since_midnight = local.time() - NaiveTime::MIN;
                since_midnight.num_milliseconds() as f64 / 1000.0
            }
            Anchor::Start(start) => (now - start).num_milliseconds() as f64 / 1000.0 * self.speed,
        };
        if self.fixture.looping {
            Some(elapsed.rem_euclid(duration))
        } else if elapsed >= duration {
            None
        } else {
            Some(elapsed.max(0.0))
        }
    }
}

/// The sample valid at `offset_s`: sample `n` covers `[n, n + 1) * interval_s`.
fn sample_at<T: Copy>(series: &Series<T>, offset_s: f64) -> T {
    let index = (offset_s / f64::from(series.interval_s)).floor() as usize;
    series.samples[index.min(series.samples.len() - 1)]
}

impl DataSource for JsonReplaySource {
    fn read(&mut self, now: DateTime<Utc>) -> Result<Reading, SourceError> {
        let offset = self.offset_s(now).ok_or(SourceError::EndOfData)?;
        Ok(Reading {
            ts: now,
            // The real device has no voltage measurement; use the nominal value.
            power: sample_at(&self.fixture.readings, offset).at_nominal_voltage(),
            env: sample_at(&self.fixture.environment, offset),
        })
    }

    fn kind(&self) -> &'static str {
        "json"
    }

    fn scenario(&self) -> Option<&str> {
        Some(&self.fixture.scenario)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{EnvSample, PowerSample};
    use chrono::{Duration, TimeZone};

    fn power(w: f64) -> PowerSample {
        PowerSample {
            voltage_v: 240.0,
            current_a: w / 240.0,
            active_w: w,
            apparent_va: w,
            reactive_var: 0.0,
            power_factor: 1.0,
            frequency_hz: 50.0,
        }
    }

    /// Four power samples 10 s apart (40 s) and two env samples 20 s apart.
    fn fixture(looping: bool) -> Fixture {
        Fixture {
            scenario: "test".into(),
            looping,
            readings: Series {
                interval_s: 10,
                samples: vec![power(100.0), power(200.0), power(300.0), power(400.0)],
            },
            environment: Series {
                interval_s: 20,
                samples: vec![
                    EnvSample {
                        temperature_c: 20.0,
                        humidity_pct: 40.0,
                    },
                    EnvSample {
                        temperature_c: 21.0,
                        humidity_pct: 41.0,
                    },
                ],
            },
        }
    }

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, 12, 0, 0).unwrap()
    }

    fn watts_at(src: &mut JsonReplaySource, secs: i64) -> f64 {
        src.read(t0() + Duration::seconds(secs))
            .unwrap()
            .power
            .active_w
    }

    #[test]
    fn sample_n_is_valid_from_n_times_interval() {
        let mut src = JsonReplaySource::new(fixture(true), Anchor::Start(t0()), 1.0);
        assert_eq!(watts_at(&mut src, 0), 100.0);
        assert_eq!(watts_at(&mut src, 9), 100.0);
        assert_eq!(watts_at(&mut src, 10), 200.0);
        assert_eq!(watts_at(&mut src, 39), 400.0);
        let r = src.read(t0() + Duration::seconds(25)).unwrap();
        assert_eq!(r.env.temperature_c, 21.0);
    }

    #[test]
    fn replayed_readings_use_the_nominal_voltage() {
        let mut src = JsonReplaySource::new(fixture(true), Anchor::Start(t0()), 1.0);
        let r = src.read(t0()).unwrap();
        assert_eq!(r.power.voltage_v, crate::models::NOMINAL_VOLTAGE_V);
        assert_eq!(r.power.active_w, 100.0);
    }

    #[test]
    fn readings_are_stamped_with_the_current_time() {
        let mut src = JsonReplaySource::new(fixture(true), Anchor::Start(t0()), 1.0);
        let now = t0() + Duration::milliseconds(12_345);
        assert_eq!(src.read(now).unwrap().ts, now);
    }

    #[test]
    fn looping_wraps_at_end_of_file() {
        let mut src = JsonReplaySource::new(fixture(true), Anchor::Start(t0()), 1.0);
        assert_eq!(watts_at(&mut src, 40), 100.0);
        assert_eq!(watts_at(&mut src, 51), 200.0);
        assert_eq!(watts_at(&mut src, 40 * 1000 + 35), 400.0);
        // Before the anchor (clock went backwards) still maps inside the scenario.
        assert_eq!(watts_at(&mut src, -5), 400.0);
    }

    #[test]
    fn non_looping_scenario_ends() {
        let mut src = JsonReplaySource::new(fixture(false), Anchor::Start(t0()), 1.0);
        assert_eq!(watts_at(&mut src, 39), 400.0);
        assert!(matches!(
            src.read(t0() + Duration::seconds(40)),
            Err(SourceError::EndOfData)
        ));
    }

    #[test]
    fn speed_scales_scenario_time() {
        let mut src = JsonReplaySource::new(fixture(true), Anchor::Start(t0()), 10.0);
        assert_eq!(watts_at(&mut src, 1), 200.0);
        assert_eq!(watts_at(&mut src, 3), 400.0);
    }

    #[test]
    fn day_scenario_follows_london_time() {
        let mut day = fixture(true);
        day.readings.interval_s = 21_600; // four samples of 6 h each
        day.environment.interval_s = 43_200;
        assert_eq!(day.duration_s(), 86_400);
        let mut src = JsonReplaySource::starting_at(day, t0(), 1.0);
        // 18:30 UTC on 7 Nov is 18:30 GMT: the fourth quarter of the day.
        let evening = Utc.with_ymd_and_hms(2026, 11, 7, 18, 30, 0).unwrap();
        assert_eq!(src.read(evening).unwrap().power.active_w, 400.0);
        // 23:30 UTC on 1 Jul is 00:30 BST the next day: the first quarter.
        let summer = Utc.with_ymd_and_hms(2026, 7, 1, 23, 30, 0).unwrap();
        assert_eq!(src.read(summer).unwrap().power.active_w, 100.0);
    }

    #[test]
    fn replays_the_generated_alert_demo() {
        let mut src = JsonReplaySource::starting_at(crate::fixtures::alert_demo(), t0(), 1.0);
        assert_eq!(src.kind(), "json");
        assert_eq!(src.scenario(), Some("alert-demo"));
        assert!(watts_at(&mut src, 125) > 3000.0);
        assert!(watts_at(&mut src, 600 + 125) > 3000.0);
    }
}
