// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! The alert rules and their state machine.
//!
//! ```text
//!            value > threshold                for >= duration
//!   Normal ───────────────────▶ Pending ──────────────────────▶ Active   (emit "raised")
//!     ▲                           │ value <= threshold            │ value < clear level
//!     └───────────────────────────┘                               ▼
//!     ▲                                                        Clearing
//!     │            for >= duration (emit "cleared")             │ value >= clear level
//!     └─────────────────────────────────────────────────────────┤──────▶ back to Active
//! ```
//!
//! Time comes from the reading timestamps, never the system clock, so tests
//! can feed synthetic readings and check exact raise and clear times. A spike
//! shorter than the duration never raises, an active alert is never raised
//! again, and the gap between the threshold and the clear level (hysteresis)
//! stops an alert from flapping.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::models::Reading;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum RuleKind {
    HighPower,
    HighTemperature,
    HighHumidity,
}

impl RuleKind {
    pub const ALL: [RuleKind; 3] = [
        RuleKind::HighPower,
        RuleKind::HighTemperature,
        RuleKind::HighHumidity,
    ];

    /// The value this rule watches.
    pub fn metric(self, r: &Reading) -> f64 {
        match self {
            RuleKind::HighPower => r.power.active_w,
            RuleKind::HighTemperature => r.env.temperature_c,
            RuleKind::HighHumidity => r.env.humidity_pct,
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            RuleKind::HighPower => "W",
            RuleKind::HighTemperature => "°C",
            RuleKind::HighHumidity => "%RH",
        }
    }

    /// Hysteresis: the alert clears below `threshold - margin`.
    pub fn clear_margin(self, threshold: f64) -> f64 {
        match self {
            RuleKind::HighPower => threshold * 0.05,
            RuleKind::HighTemperature => 0.5,
            RuleKind::HighHumidity => 3.0,
        }
    }

    /// Defaults from section 5: 3000 W for 10 s, 26 C for 60 s, 70 %RH for 60 s.
    pub fn default_config(self) -> RuleConfig {
        let (threshold, duration_s) = match self {
            RuleKind::HighPower => (3000.0, 10),
            RuleKind::HighTemperature => (26.0, 60),
            RuleKind::HighHumidity => (70.0, 60),
        };
        RuleConfig {
            kind: self,
            enabled: true,
            threshold,
            duration_s,
        }
    }

    /// Allowed threshold range for the settings screen.
    pub fn threshold_range(self) -> (f64, f64) {
        match self {
            RuleKind::HighPower => (100.0, 23_000.0),
            RuleKind::HighTemperature => (10.0, 50.0),
            RuleKind::HighHumidity => (20.0, 99.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RuleConfig {
    pub kind: RuleKind,
    pub enabled: bool,
    /// Alert when the value is above this.
    pub threshold: f64,
    /// Must stay above the threshold this long to raise, and below the
    /// clear level this long to clear.
    pub duration_s: u32,
}

impl RuleConfig {
    pub fn clear_level(&self) -> f64 {
        self.threshold - self.kind.clear_margin(self.threshold)
    }

    pub fn duration(&self) -> Duration {
        Duration::seconds(i64::from(self.duration_s))
    }

    pub fn validate(&self) -> Result<(), String> {
        let (lo, hi) = self.kind.threshold_range();
        if !(lo..=hi).contains(&self.threshold) {
            return Err(format!(
                "{:?} threshold must be between {lo} and {hi}",
                self.kind
            ));
        }
        if !(1..=3600).contains(&self.duration_s) {
            return Err("Duration must be between 1 second and 1 hour".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RuleState {
    Normal,
    /// Above the threshold since `since`, not yet long enough.
    Pending {
        since: DateTime<Utc>,
        peak: f64,
    },
    /// Raised at `raised_at`.
    Active {
        raised_at: DateTime<Utc>,
        peak: f64,
    },
    /// Below the clear level since `since`, not yet long enough.
    Clearing {
        since: DateTime<Utc>,
        raised_at: DateTime<Utc>,
        peak: f64,
    },
}

/// What the engine publishes when the state machine changes the alert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Transition {
    Raised {
        at: DateTime<Utc>,
        value: f64,
        threshold: f64,
    },
    Cleared {
        at: DateTime<Utc>,
        raised_at: DateTime<Utc>,
        value: f64,
        peak: f64,
    },
}

#[derive(Debug, Clone)]
pub struct RuleMachine {
    pub config: RuleConfig,
    pub state: RuleState,
}

impl RuleMachine {
    pub fn new(config: RuleConfig) -> Self {
        Self {
            config,
            state: RuleState::Normal,
        }
    }

    /// Feeds one value at time `ts`; returns a transition when the alert is
    /// raised or cleared.
    pub fn update(&mut self, ts: DateTime<Utc>, value: f64) -> Option<Transition> {
        let c = self.config;
        if !c.enabled {
            return self.disable(ts, value);
        }
        let (next, event) = match self.state {
            RuleState::Normal if value > c.threshold => {
                if c.duration_s == 0 {
                    (
                        RuleState::Active {
                            raised_at: ts,
                            peak: value,
                        },
                        Some(Transition::Raised {
                            at: ts,
                            value,
                            threshold: c.threshold,
                        }),
                    )
                } else {
                    (
                        RuleState::Pending {
                            since: ts,
                            peak: value,
                        },
                        None,
                    )
                }
            }
            RuleState::Normal => (RuleState::Normal, None),
            RuleState::Pending { .. } if value <= c.threshold => (RuleState::Normal, None),
            RuleState::Pending { since, peak } => {
                let peak = peak.max(value);
                if ts - since >= c.duration() {
                    (
                        RuleState::Active {
                            raised_at: ts,
                            peak,
                        },
                        Some(Transition::Raised {
                            at: ts,
                            value,
                            threshold: c.threshold,
                        }),
                    )
                } else {
                    (RuleState::Pending { since, peak }, None)
                }
            }
            RuleState::Active { raised_at, peak } if value < c.clear_level() => (
                RuleState::Clearing {
                    since: ts,
                    raised_at,
                    peak,
                },
                None,
            ),
            RuleState::Active { raised_at, peak } => (
                RuleState::Active {
                    raised_at,
                    peak: peak.max(value),
                },
                None,
            ),
            RuleState::Clearing {
                raised_at, peak, ..
            } if value >= c.clear_level() => (
                RuleState::Active {
                    raised_at,
                    peak: peak.max(value),
                },
                None,
            ),
            RuleState::Clearing {
                since,
                raised_at,
                peak,
            } => {
                if ts - since >= c.duration() {
                    (
                        RuleState::Normal,
                        Some(Transition::Cleared {
                            at: ts,
                            raised_at,
                            value,
                            peak,
                        }),
                    )
                } else {
                    (
                        RuleState::Clearing {
                            since,
                            raised_at,
                            peak,
                        },
                        None,
                    )
                }
            }
        };
        self.state = next;
        event
    }

    /// A disabled rule clears any active alert at once and stays quiet.
    fn disable(&mut self, ts: DateTime<Utc>, value: f64) -> Option<Transition> {
        let event = match self.state {
            RuleState::Active { raised_at, peak }
            | RuleState::Clearing {
                raised_at, peak, ..
            } => Some(Transition::Cleared {
                at: ts,
                raised_at,
                value,
                peak,
            }),
            _ => None,
        };
        self.state = RuleState::Normal;
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, 18, 0, 0).unwrap()
    }

    /// Feeds one value per second; returns `(second, "raised"|"cleared")`.
    fn run(config: RuleConfig, values: &[f64]) -> Vec<(i64, &'static str)> {
        let mut m = RuleMachine::new(config);
        values
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                let at = t0() + Duration::seconds(i as i64);
                m.update(at, *v).map(|e| match e {
                    Transition::Raised { at, .. } => ((at - t0()).num_seconds(), "raised"),
                    Transition::Cleared { at, .. } => ((at - t0()).num_seconds(), "cleared"),
                })
            })
            .collect()
    }

    /// `n` copies of `v`.
    fn hold(v: f64, n: usize) -> Vec<f64> {
        vec![v; n]
    }

    fn seq(parts: &[(f64, usize)]) -> Vec<f64> {
        parts.iter().flat_map(|&(v, n)| hold(v, n)).collect()
    }

    /// (name, one value per second, expected events)
    type Case = (&'static str, Vec<f64>, Vec<(i64, &'static str)>);

    #[test]
    fn table_of_power_cases() {
        let power = RuleKind::HighPower.default_config(); // 3000 W, 10 s, clears below 2850 W
        let cases: Vec<Case> = vec![
            ("normal load never alerts", hold(700.0, 60), vec![]),
            (
                "raise after exactly 10 s above",
                seq(&[(700.0, 5), (3400.0, 20)]),
                vec![(15, "raised")],
            ),
            (
                "a 9 s spike does not raise",
                seq(&[(700.0, 5), (3400.0, 10), (700.0, 30)]),
                vec![],
            ),
            (
                "exactly at the threshold is not above it",
                hold(3000.0, 60),
                vec![],
            ),
            (
                "clears after 10 s below the clear level",
                seq(&[(3400.0, 15), (700.0, 20)]),
                vec![(10, "raised"), (25, "cleared")],
            ),
            (
                "between threshold and clear level stays active (hysteresis)",
                seq(&[(3400.0, 15), (2900.0, 60)]),
                vec![(10, "raised")],
            ),
            (
                "no re-raise while active, even after a dip",
                seq(&[(3400.0, 15), (700.0, 5), (3400.0, 30)]),
                vec![(10, "raised")],
            ),
            (
                "a new alert after a full clear",
                seq(&[(3400.0, 15), (700.0, 15), (3400.0, 15)]),
                vec![(10, "raised"), (25, "cleared"), (40, "raised")],
            ),
            (
                "a dip resets the pending timer",
                seq(&[(3400.0, 8), (2900.0, 1), (3400.0, 12)]),
                vec![(19, "raised")],
            ),
        ];
        for (name, values, expected) in cases {
            assert_eq!(run(power, &values), expected, "{name}");
        }
    }

    #[test]
    fn temperature_and_humidity_use_their_own_margins() {
        let temp = RuleKind::HighTemperature.default_config();
        assert_eq!(temp.clear_level(), 25.5);
        let values = seq(&[(26.5, 70), (25.8, 100), (25.4, 70)]);
        assert_eq!(run(temp, &values), vec![(60, "raised"), (230, "cleared")]);

        let hum = RuleKind::HighHumidity.default_config();
        assert_eq!(hum.clear_level(), 67.0);
        let values = seq(&[(72.0, 61), (68.0, 120), (66.0, 61)]);
        assert_eq!(run(hum, &values), vec![(60, "raised"), (241, "cleared")]);

        assert_eq!(RuleKind::HighPower.default_config().clear_level(), 2850.0);
    }

    #[test]
    fn disabling_clears_an_active_alert() {
        let mut m = RuleMachine::new(RuleKind::HighPower.default_config());
        for i in 0..=10 {
            m.update(t0() + Duration::seconds(i), 3500.0);
        }
        assert!(matches!(m.state, RuleState::Active { .. }));
        m.config.enabled = false;
        let e = m.update(t0() + Duration::seconds(11), 3500.0);
        assert!(matches!(e, Some(Transition::Cleared { .. })));
        assert_eq!(m.update(t0() + Duration::seconds(30), 9000.0), None);
    }

    #[test]
    fn raised_and_cleared_carry_values() {
        let mut m = RuleMachine::new(RuleKind::HighPower.default_config());
        let mut events = Vec::new();
        for (i, w) in seq(&[(3100.0, 5), (3600.0, 6), (500.0, 11)])
            .into_iter()
            .enumerate()
        {
            events.extend(m.update(t0() + Duration::seconds(i as i64), w));
        }
        assert_eq!(
            events,
            vec![
                Transition::Raised {
                    at: t0() + Duration::seconds(10),
                    value: 3600.0,
                    threshold: 3000.0
                },
                Transition::Cleared {
                    at: t0() + Duration::seconds(21),
                    raised_at: t0() + Duration::seconds(10),
                    value: 500.0,
                    peak: 3600.0
                },
            ]
        );
    }

    #[test]
    fn validation() {
        let mut c = RuleKind::HighTemperature.default_config();
        assert!(c.validate().is_ok());
        c.threshold = 80.0;
        assert!(c.validate().is_err());
        c.threshold = 26.0;
        c.duration_s = 0;
        assert!(c.validate().is_err());
    }
}
