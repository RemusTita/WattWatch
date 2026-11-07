// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! SQLite storage through `sqlx`. Queries are plain runtime queries, so the
//! project builds without a database present.

pub mod alerts;
pub mod db;
pub mod invites;
pub mod kv;
pub mod readings;
pub mod rollups;
pub mod sessions;
pub mod tariff_cache;
pub mod users;

#[cfg(test)]
pub use db::connect_memory;
pub use db::{Db, connect};

/// Current time as Unix seconds, the format every table uses.
pub fn now_s() -> i64 {
    chrono::Utc::now().timestamp()
}
