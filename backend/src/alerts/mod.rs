// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Alerts (section 5 of the plan): three threshold rules with a minimum
//! duration and hysteresis, evaluated on every reading.

pub mod engine;
pub mod rules;

pub use engine::{AlertEngine, AlertEvent, AlertEventKind};
pub use rules::{RuleConfig, RuleKind, RuleMachine, RuleState, Transition};
