// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Data sources. Everything downstream of the acquisition task only sees
//! [`DataSource`], so the fake JSON replay and the real Raspberry Pi hardware
//! are interchangeable (section 11 of the plan).

use std::path::PathBuf;
use std::sync::Arc;

use chrono::{DateTime, Utc};

use crate::acquisition::SourceFactory;
use crate::models::Reading;

pub mod json_replay;
#[cfg(feature = "hw")]
pub mod pi;

pub use json_replay::JsonReplaySource;

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    /// A non-looping scenario has played to the end.
    #[error("end of scenario")]
    EndOfData,
    /// The sensor or metering chip did not answer.
    #[error("device error: {0}")]
    Device(String),
}

/// Something that produces readings. `read` is called by the acquisition
/// task once per tick with the current time; the source stamps the reading
/// with that time.
pub trait DataSource: Send {
    fn read(&mut self, now: DateTime<Utc>) -> Result<Reading, SourceError>;

    /// `"json"` for the replay, `"pi"` for the hardware.
    fn kind(&self) -> &'static str;

    /// Scenario name for replay sources.
    fn scenario(&self) -> Option<&str> {
        None
    }
}

/// Scenario names are file names in the fixtures folder, so only allow a safe
/// alphabet (no path separators or dots).
pub fn valid_scenario_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Factory that loads `<fixtures_dir>/<scenario>.json` and replays it from now.
pub fn json_factory(fixtures_dir: PathBuf, speed: f64) -> SourceFactory {
    Arc::new(move |name: &str| {
        if !valid_scenario_name(name) {
            return Err(format!("invalid scenario name {name:?}"));
        }
        let fixture = crate::fixtures::load(&fixtures_dir, name)
            .map_err(|e| format!("cannot load scenario {name:?}: {e}"))?;
        Ok(
            Box::new(JsonReplaySource::starting_at(fixture, Utc::now(), speed))
                as Box<dyn DataSource>,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_names_cannot_escape_the_fixtures_folder() {
        assert!(valid_scenario_name("alert-demo"));
        assert!(!valid_scenario_name("../secrets"));
        assert!(!valid_scenario_name("a/b"));
        assert!(!valid_scenario_name(""));
        assert!(!valid_scenario_name("Typical.Day"));
    }

    #[test]
    fn factory_loads_committed_fixtures() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
        let factory = json_factory(dir, 1.0);
        let source = factory("alert-demo").unwrap();
        assert_eq!(source.scenario(), Some("alert-demo"));
        assert!(factory("no-such-scenario").is_err());
        assert!(factory("../fixtures/alert-demo").is_err());
    }
}
