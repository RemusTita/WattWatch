// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Configuration from `config.toml` plus `WATTWATCH__*` environment variables.
//! Uses the `config` crate: <https://docs.rs/config>.

use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub server: ServerConfig,
    pub source: SourceConfig,
    pub database: DatabaseConfig,
    pub tariff: TariffConfig,
    pub carbon: CarbonConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct CarbonConfig {
    pub base_url: String,
    /// Outward postcode for regional data (for example `MK40`); empty for national.
    pub postcode: String,
    pub timeout_s: u64,
}

impl Default for CarbonConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.carbonintensity.org.uk".into(),
            postcode: String::new(),
            timeout_s: 5,
        }
    }
}

/// Defaults for the tariff settings (admins change them in the app; the
/// saved settings then win over this file).
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct TariffConfig {
    /// `"octopus"` or `"manual"`.
    pub mode: String,
    pub product_code: String,
    /// Octopus region letter, A to P.
    pub region: String,
    /// Used when Octopus has never been reached, in pence including VAT.
    pub manual_unit_rate_p: f64,
    pub manual_standing_charge_p: f64,
    pub octopus_base_url: String,
    pub refresh_hours: u64,
    pub timeout_s: u64,
}

impl Default for TariffConfig {
    fn default() -> Self {
        Self {
            mode: "octopus".into(),
            product_code: "VAR-22-11-01".into(),
            region: "A".into(),
            manual_unit_rate_p: 24.5,
            manual_standing_charge_p: 46.0,
            octopus_base_url: "https://api.octopus.energy/v1".into(),
            refresh_hours: 6,
            timeout_s: 5,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct DatabaseConfig {
    /// SQLite file, created on first start.
    pub path: PathBuf,
    /// Readings are buffered and written in one batch this often.
    pub flush_every_s: u64,
    /// Raw 10-second readings older than this are deleted (rollups stay).
    pub retention_days: i64,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            path: "data/wattwatch.db".into(),
            flush_every_s: 10,
            retention_days: 35,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    /// Address and port the HTTP server listens on.
    pub bind: String,
    /// Enables development endpoints such as `POST /dev/scenario`.
    pub dev_mode: bool,
    /// How often the WebSocket pushes a snapshot.
    pub ws_snapshot_ms: u64,
    /// The first WebSocket message (auth) must arrive within this time.
    pub ws_auth_timeout_ms: u64,
    /// Browser origins allowed to call the API (the Expo web dev server).
    /// `"*"` allows any origin, which is safe here because authentication
    /// uses bearer tokens, not cookies.
    pub cors_origins: Vec<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: "0.0.0.0:8080".into(),
            dev_mode: false,
            ws_snapshot_ms: 1000,
            ws_auth_timeout_ms: 5000,
            cors_origins: vec![
                "http://localhost:8081".into(),
                "http://127.0.0.1:8081".into(),
            ],
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct SourceConfig {
    /// `"json"` (fixture replay) or `"pi"` (hardware, needs the `hw` feature).
    pub kind: String,
    /// Scenario replayed at start-up.
    pub scenario: String,
    pub fixtures_dir: PathBuf,
    /// How often the acquisition task reads the source.
    pub tick_ms: u64,
    /// Replay speed for short scenarios, 1.0 is real time.
    pub speed: f64,
    /// The live status turns `stale` when no reading arrives for this long.
    pub stale_after_ms: u64,
}

impl Default for SourceConfig {
    fn default() -> Self {
        Self {
            kind: "json".into(),
            scenario: "typical-day".into(),
            fixtures_dir: "../fixtures".into(),
            tick_ms: 1000,
            speed: 1.0,
            stale_after_ms: 5000,
        }
    }
}

impl Config {
    /// Loads the file (if it exists) and then applies environment overrides,
    /// so `WATTWATCH__SERVER__BIND=127.0.0.1:9000` wins over the file.
    pub fn load(path: &Path) -> Result<Self, config::ConfigError> {
        config::Config::builder()
            .add_source(config::File::from(path).required(false))
            .add_source(
                config::Environment::with_prefix("WATTWATCH")
                    .prefix_separator("__")
                    .separator("__"),
            )
            .build()?
            .try_deserialize()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let cfg = Config::load(Path::new("does-not-exist.toml")).unwrap();
        assert_eq!(cfg.server.bind, "0.0.0.0:8080");
    }

    #[test]
    fn file_values_are_read() {
        let dir = std::env::temp_dir().join(format!("ww-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, "[server]\nbind = \"127.0.0.1:9999\"\n").unwrap();
        let cfg = Config::load(&file).unwrap();
        assert_eq!(cfg.server.bind, "127.0.0.1:9999");
    }
}
