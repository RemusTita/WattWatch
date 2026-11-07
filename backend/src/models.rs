// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Core data types shared by the data sources, the API and the storage layer.
//! Every value carries its unit in the field name (section 4 of the plan).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The device does not measure mains voltage, so every reading uses this
/// nominal value instead.
pub const NOMINAL_VOLTAGE_V: f64 = 220.0;

/// One electrical sample from the metering chip (or a fixture).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PowerSample {
    pub voltage_v: f64,
    pub current_a: f64,
    pub active_w: f64,
    pub apparent_va: f64,
    pub reactive_var: f64,
    pub power_factor: f64,
    pub frequency_hz: f64,
}

impl PowerSample {
    /// The sample with the voltage set to [`NOMINAL_VOLTAGE_V`]. Active and
    /// apparent power are kept, and the current is derived from them
    /// (I = S / V), so voltage x current still equals apparent power.
    pub fn at_nominal_voltage(self) -> Self {
        Self {
            voltage_v: NOMINAL_VOLTAGE_V,
            current_a: (self.apparent_va / NOMINAL_VOLTAGE_V * 100.0).round() / 100.0,
            ..self
        }
    }
}

/// One temperature and humidity sample from the SHT45 (or a fixture).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvSample {
    pub temperature_c: f64,
    pub humidity_pct: f64,
}

/// Evenly spaced samples: sample `n` is valid from `n * interval_s` seconds
/// after the scenario starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Series<T> {
    pub interval_s: u32,
    pub samples: Vec<T>,
}

impl<T> Series<T> {
    pub fn duration_s(&self) -> u64 {
        u64::from(self.interval_s) * self.samples.len() as u64
    }
}

/// A fake-data scenario file (`fixtures/*.json`), section 4.1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fixture {
    pub scenario: String,
    #[serde(rename = "loop")]
    pub looping: bool,
    pub readings: Series<PowerSample>,
    pub environment: Series<EnvSample>,
}

impl Fixture {
    /// Length of the scenario: the longer of the two series.
    pub fn duration_s(&self) -> u64 {
        self.readings
            .duration_s()
            .max(self.environment.duration_s())
    }
}

/// A timestamped reading as published by the acquisition task.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub ts: DateTime<Utc>,
    pub power: PowerSample,
    pub env: EnvSample,
}

/// Data freshness reported to clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LiveStatus {
    Live,
    Stale,
    Unavailable,
}

/// Power fields of a snapshot (reactive power is kept out of the live view).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapshotPower {
    pub voltage_v: f64,
    pub current_a: f64,
    pub active_w: f64,
    pub apparent_va: f64,
    pub power_factor: f64,
    pub frequency_hz: f64,
}

impl From<PowerSample> for SnapshotPower {
    fn from(p: PowerSample) -> Self {
        Self {
            voltage_v: p.voltage_v,
            current_a: p.current_a,
            active_w: p.active_w,
            apparent_va: p.apparent_va,
            power_factor: p.power_factor,
            frequency_hz: p.frequency_hz,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SnapshotEnv {
    pub temperature_c: f64,
    pub humidity_pct: f64,
    pub dew_point_c: f64,
}

/// Running totals since local midnight. Cost and CO2 are `None` until tariff
/// and carbon data exist.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Today {
    pub energy_kwh: f64,
    /// Usage cost plus today's standing charge.
    pub cost_gbp: Option<f64>,
    pub co2_kg: Option<f64>,
    /// Usage cost only (energy times unit rate).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_cost_gbp: Option<f64>,
    /// Unit rate now, pence per kWh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_rate_p: Option<f64>,
}

/// The live snapshot, section 4.2. Sent by `GET /live` and over the WebSocket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    #[serde(rename = "type")]
    pub kind: SnapshotType,
    pub ts: DateTime<Utc>,
    pub status: LiveStatus,
    pub power: Option<SnapshotPower>,
    pub env: Option<SnapshotEnv>,
    pub today: Today,
    pub active_alerts: u32,
}

/// Always `"snapshot"`; a type so the tag cannot be misspelt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SnapshotType {
    #[default]
    Snapshot,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// The example from section 4.1 of the plan.
    const FIXTURE_EXAMPLE: &str = r#"{
      "scenario": "typical-day",
      "loop": true,
      "readings": {
        "interval_s": 10,
        "samples": [
          { "voltage_v": 238.4, "current_a": 3.12, "active_w": 684.0, "apparent_va": 743.8,
            "reactive_var": 291.0, "power_factor": 0.92, "frequency_hz": 50.01 }
        ]
      },
      "environment": {
        "interval_s": 60,
        "samples": [ { "temperature_c": 21.4, "humidity_pct": 46.2 } ]
      }
    }"#;

    /// The example from section 4.2 of the plan.
    const SNAPSHOT_EXAMPLE: &str = r#"{
      "type": "snapshot",
      "ts": "2026-11-07T18:42:07Z",
      "status": "live",
      "power": { "voltage_v": 238.4, "current_a": 3.12, "active_w": 684.0, "apparent_va": 743.8,
                 "power_factor": 0.92, "frequency_hz": 50.01 },
      "env": { "temperature_c": 21.4, "humidity_pct": 46.2, "dew_point_c": 9.4 },
      "today": { "energy_kwh": 5.82, "cost_gbp": 1.91, "co2_kg": 0.74 },
      "active_alerts": 0
    }"#;

    #[test]
    fn fixture_round_trips() {
        let fixture: Fixture = serde_json::from_str(FIXTURE_EXAMPLE).unwrap();
        assert_eq!(fixture.scenario, "typical-day");
        assert!(fixture.looping);
        assert_eq!(fixture.readings.interval_s, 10);
        assert_eq!(fixture.readings.samples[0].active_w, 684.0);
        assert_eq!(fixture.environment.samples[0].humidity_pct, 46.2);

        let back: Value = serde_json::to_value(&fixture).unwrap();
        let original: Value = serde_json::from_str(FIXTURE_EXAMPLE).unwrap();
        assert_eq!(back, original);
    }

    #[test]
    fn fixture_duration_uses_longest_series() {
        let fixture: Fixture = serde_json::from_str(FIXTURE_EXAMPLE).unwrap();
        assert_eq!(fixture.readings.duration_s(), 10);
        assert_eq!(fixture.duration_s(), 60);
    }

    #[test]
    fn snapshot_round_trips() {
        let snap: Snapshot = serde_json::from_str(SNAPSHOT_EXAMPLE).unwrap();
        assert_eq!(snap.status, LiveStatus::Live);
        assert_eq!(snap.today.cost_gbp, Some(1.91));

        let back: Value = serde_json::to_value(&snap).unwrap();
        let original: Value = serde_json::from_str(SNAPSHOT_EXAMPLE).unwrap();
        assert_eq!(back, original);
    }

    #[test]
    fn missing_cost_and_co2_serialise_as_null() {
        let snap = Snapshot {
            kind: SnapshotType::Snapshot,
            ts: "2026-11-07T18:42:07Z".parse().unwrap(),
            status: LiveStatus::Unavailable,
            power: None,
            env: None,
            today: Today::default(),
            active_alerts: 0,
        };
        let v = serde_json::to_value(&snap).unwrap();
        assert_eq!(v["type"], "snapshot");
        assert_eq!(v["status"], "unavailable");
        assert_eq!(
            v["today"],
            json!({ "energy_kwh": 0.0, "cost_gbp": null, "co2_kg": null })
        );
    }

    #[test]
    fn nominal_voltage_keeps_power_and_derives_current() {
        let fixture: Fixture = serde_json::from_str(FIXTURE_EXAMPLE).unwrap();
        let p = fixture.readings.samples[0].at_nominal_voltage();
        assert_eq!(p.voltage_v, 220.0);
        assert_eq!(p.active_w, 684.0);
        assert_eq!(p.apparent_va, 743.8);
        assert_eq!(p.current_a, 3.38, "743.8 VA / 220 V");
    }

    #[test]
    fn unknown_status_is_rejected() {
        let bad = SNAPSHOT_EXAMPLE.replace("\"live\"", "\"sleeping\"");
        assert!(serde_json::from_str::<Snapshot>(&bad).is_err());
    }
}
