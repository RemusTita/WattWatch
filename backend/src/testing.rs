// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Helpers for the unit tests (compiled only for tests).

use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::acquisition::SourceFactory;
use crate::models::{EnvSample, PowerSample, Reading};
use crate::source::{DataSource, SourceError};

pub fn power(active_w: f64) -> PowerSample {
    PowerSample {
        voltage_v: 240.0,
        current_a: active_w / 240.0,
        active_w,
        apparent_va: active_w,
        reactive_var: 0.0,
        power_factor: 1.0,
        frequency_hz: 50.0,
    }
}

pub fn env(temperature_c: f64, humidity_pct: f64) -> EnvSample {
    EnvSample {
        temperature_c,
        humidity_pct,
    }
}

pub fn reading(ts: DateTime<Utc>, active_w: f64, temperature_c: f64, humidity_pct: f64) -> Reading {
    Reading {
        ts,
        power: power(active_w),
        env: env(temperature_c, humidity_pct),
    }
}

/// A data source that returns the same reading until it is told to fail.
pub struct FakeSource {
    active_w: f64,
    name: String,
    reads_left: Option<u32>,
}

impl FakeSource {
    pub fn constant(active_w: f64) -> Self {
        Self {
            active_w,
            name: "fake".into(),
            reads_left: None,
        }
    }

    pub fn named(mut self, name: &str) -> Self {
        self.name = name.into();
        self
    }

    /// Succeeds `n` times, then returns a device error on every read.
    pub fn failing_after(mut self, n: u32) -> Self {
        self.reads_left = Some(n);
        self
    }
}

impl DataSource for FakeSource {
    fn read(&mut self, now: DateTime<Utc>) -> Result<Reading, SourceError> {
        if let Some(left) = self.reads_left.as_mut() {
            if *left == 0 {
                return Err(SourceError::Device("fake source stopped".into()));
            }
            *left -= 1;
        }
        Ok(reading(now, self.active_w, 21.0, 45.0))
    }

    fn kind(&self) -> &'static str {
        "json"
    }

    fn scenario(&self) -> Option<&str> {
        Some(&self.name)
    }
}

/// Factory that knows `"fake"` (500 W) and `"high"` (3500 W).
pub fn fake_factory() -> SourceFactory {
    Arc::new(|name: &str| match name {
        "fake" => Ok(Box::new(FakeSource::constant(500.0)) as Box<dyn DataSource>),
        "high" => Ok(Box::new(FakeSource::constant(3500.0).named("high")) as Box<dyn DataSource>),
        other => Err(format!("unknown scenario {other}")),
    })
}
