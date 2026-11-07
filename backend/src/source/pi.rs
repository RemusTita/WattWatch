// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Raspberry Pi hardware source (ATM90E36 metering chip over SPI, SHT45 over
//! I2C). Out of scope for the assignment: this is a documented stub so the
//! `hw` feature compiles. See section 11 of the plan for the steps.
//! The device does not measure voltage: the real source must report
//! `models::NOMINAL_VOLTAGE_V` (see `PowerSample::at_nominal_voltage`).

use chrono::{DateTime, Utc};

use super::{DataSource, SourceError};
use crate::models::Reading;

#[derive(Default)]
pub struct PiSource;

impl DataSource for PiSource {
    fn read(&mut self, _now: DateTime<Utc>) -> Result<Reading, SourceError> {
        Err(SourceError::Device(
            "Pi hardware drivers are not implemented yet".into(),
        ))
    }

    fn kind(&self) -> &'static str {
        "pi"
    }
}
