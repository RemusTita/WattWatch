// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! WattWatch backend library. The binary in `main.rs` is a thin CLI over it.

pub mod acquisition;
pub mod alerts;
pub mod api;
pub mod auth;
pub mod carbon;
pub mod config;
pub mod cost;
pub mod energy;
pub mod env;
pub mod error;
pub mod external;
pub mod fixtures;
pub mod models;
pub mod seed;
pub mod source;
pub mod state;
pub mod storage;
pub mod tariff;
#[cfg(test)]
mod testing;
