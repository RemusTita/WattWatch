// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Clients for the external web services. Both are called only by the
//! backend, never by the app; results are normalised, cached in SQLite and
//! served through WattWatch's own API, so the app works offline.

pub mod carbon;
pub mod octopus;

use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum ExternalError {
    #[error("request timed out")]
    Timeout,
    #[error("could not connect: {0}")]
    Network(String),
    #[error("HTTP {0}")]
    Status(u16),
    #[error("unexpected response: {0}")]
    Decode(String),
    #[error("{0}")]
    NotFound(String),
}

impl From<reqwest::Error> for ExternalError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_timeout() {
            Self::Timeout
        } else if e.is_decode() {
            Self::Decode(e.to_string())
        } else if let Some(status) = e.status() {
            Self::Status(status.as_u16())
        } else {
            Self::Network(e.to_string())
        }
    }
}

/// A shared HTTP client with a request timeout and a descriptive user agent.
pub fn http_client(timeout: Duration) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(timeout)
        .user_agent(concat!(
            "WattWatch/",
            env!("CARGO_PKG_VERSION"),
            " (home energy monitor)"
        ))
        .build()
        .expect("HTTP client builds")
}
