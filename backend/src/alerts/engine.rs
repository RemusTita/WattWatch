// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! The alert engine: a consumer of the reading broadcast that runs one state
//! machine per rule and publishes [`AlertEvent`]s on its own broadcast
//! channel. It does no I/O itself; its consumers do:
//!
//! - the database writer (this module) stores raised and cleared alerts,
//!   (acknowledgements come from the API and are stored there),
//! - the WebSocket fan-out pushes each event to every signed-in client,
//! - later, push notifications.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, watch};

use super::{RuleConfig, RuleKind, RuleMachine, RuleState, Transition};
use crate::models::Reading;
use crate::storage::{self, Db};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AlertEventKind {
    Raised,
    Cleared,
    /// Someone has seen the alert (sent by the acknowledge route, not the
    /// engine), so every client can drop it from its badge.
    Acknowledged,
}

/// Pushed to clients exactly as serialised (section 4.3).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AlertEvent {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub event: AlertEventKind,
    pub id: i64,
    pub rule: RuleKind,
    pub value: f64,
    pub threshold: f64,
    pub ts: DateTime<Utc>,
    #[serde(skip)]
    pub clear_level: f64,
    #[serde(skip)]
    pub peak: f64,
}

enum Command {
    Reconfigure(Vec<RuleConfig>),
}

/// Handles to the running engine.
#[derive(Clone)]
pub struct AlertEngine {
    pub events: broadcast::Sender<AlertEvent>,
    /// Number of active alerts.
    pub active: watch::Receiver<u32>,
    commands: mpsc::Sender<Command>,
}

impl AlertEngine {
    /// Loads rules and still-open alerts (so an alert raised before a
    /// restart is cleared properly), starts the engine and its database
    /// writer.
    pub async fn spawn(
        db: Db,
        readings: broadcast::Receiver<Reading>,
    ) -> Result<Self, sqlx::Error> {
        let rules = storage::alerts::load_rules(&db).await?;
        let open = storage::alerts::open_alerts(&db).await?;
        let next_id = storage::alerts::max_id(&db).await? + 1;

        let mut machines: Vec<RuleMachine> = rules.into_iter().map(RuleMachine::new).collect();
        let mut open_ids = HashMap::new();
        for a in open {
            if let Some(m) = machines.iter_mut().find(|m| m.config.kind == a.rule) {
                m.state = RuleState::Active {
                    raised_at: DateTime::from_timestamp(a.raised_at, 0).unwrap_or_default(),
                    peak: a.peak_value,
                };
                open_ids.insert(a.rule, a.id);
            }
        }

        let (events, _) = broadcast::channel(64);
        let (active_tx, active) = watch::channel(open_ids.len() as u32);
        let (commands, cmd_rx) = mpsc::channel(8);
        spawn_db_writer(db, events.subscribe());
        tokio::spawn(run(
            Engine {
                machines,
                open_ids,
                next_id,
                events: events.clone(),
                active: active_tx,
                last: None,
            },
            readings,
            cmd_rx,
        ));
        Ok(Self {
            events,
            active,
            commands,
        })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AlertEvent> {
        self.events.subscribe()
    }

    pub fn active_count(&self) -> u32 {
        *self.active.borrow()
    }

    /// Applies new rule settings (a disabled rule clears its alert at once).
    pub async fn reconfigure(&self, rules: Vec<RuleConfig>) {
        let _ = self.commands.send(Command::Reconfigure(rules)).await;
    }
}

struct Engine {
    machines: Vec<RuleMachine>,
    open_ids: HashMap<RuleKind, i64>,
    next_id: i64,
    events: broadcast::Sender<AlertEvent>,
    active: watch::Sender<u32>,
    last: Option<Reading>,
}

impl Engine {
    fn handle(&mut self, kind: RuleKind, config: RuleConfig, t: Transition) {
        let event = match t {
            Transition::Raised {
                at,
                value,
                threshold,
            } => {
                let id = self.next_id;
                self.next_id += 1;
                self.open_ids.insert(kind, id);
                AlertEvent {
                    kind: "alert",
                    event: AlertEventKind::Raised,
                    id,
                    rule: kind,
                    value,
                    threshold,
                    ts: at,
                    clear_level: config.clear_level(),
                    peak: value,
                }
            }
            Transition::Cleared {
                at, value, peak, ..
            } => AlertEvent {
                kind: "alert",
                event: AlertEventKind::Cleared,
                id: self.open_ids.remove(&kind).unwrap_or(0),
                rule: kind,
                value,
                threshold: config.threshold,
                ts: at,
                clear_level: config.clear_level(),
                peak,
            },
        };
        tracing::info!(rule = ?kind, event = ?event.event, value = event.value, "alert");
        self.active.send_replace(self.open_ids.len() as u32);
        let _ = self.events.send(event);
    }

    fn on_reading(&mut self, r: &Reading) {
        self.last = Some(*r);
        let mut fired = Vec::new();
        for m in &mut self.machines {
            if let Some(t) = m.update(r.ts, m.config.kind.metric(r)) {
                fired.push((m.config.kind, m.config, t));
            }
        }
        for (kind, config, t) in fired {
            self.handle(kind, config, t);
        }
    }

    fn reconfigure(&mut self, rules: Vec<RuleConfig>) {
        let mut fired = Vec::new();
        for config in rules {
            if let Some(m) = self
                .machines
                .iter_mut()
                .find(|m| m.config.kind == config.kind)
            {
                m.config = config;
                // A disabled rule clears now rather than at the next reading.
                if !config.enabled
                    && let Some(r) = self.last
                    && let Some(t) = m.update(r.ts, config.kind.metric(&r))
                {
                    fired.push((config.kind, config, t));
                }
            }
        }
        for (kind, config, t) in fired {
            self.handle(kind, config, t);
        }
    }
}

async fn run(
    mut engine: Engine,
    mut readings: broadcast::Receiver<Reading>,
    mut commands: mpsc::Receiver<Command>,
) {
    loop {
        tokio::select! {
            msg = readings.recv() => match msg {
                Ok(r) => engine.on_reading(&r),
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!(skipped = n, "alert engine lagged behind readings");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            },
            Some(cmd) = commands.recv() => match cmd {
                Command::Reconfigure(rules) => engine.reconfigure(rules),
            },
        }
    }
}

/// Consumer that stores every alert event.
fn spawn_db_writer(db: Db, mut events: broadcast::Receiver<AlertEvent>) {
    tokio::spawn(async move {
        loop {
            let e = match events.recv().await {
                Ok(e) => e,
                Err(broadcast::error::RecvError::Lagged(n)) => {
                    tracing::error!(
                        skipped = n,
                        "alert writer lagged; some alerts were not stored"
                    );
                    continue;
                }
                Err(broadcast::error::RecvError::Closed) => break,
            };
            let result = match e.event {
                AlertEventKind::Raised => {
                    storage::alerts::insert_raised(
                        &db,
                        e.id,
                        e.rule,
                        e.ts.timestamp(),
                        e.value,
                        e.threshold,
                        e.clear_level,
                    )
                    .await
                }
                AlertEventKind::Cleared => {
                    storage::alerts::mark_cleared(&db, e.id, e.ts.timestamp(), e.peak).await
                }
                // Already stored by the acknowledge route.
                AlertEventKind::Acknowledged => Ok(()),
            };
            if let Err(err) = result {
                tracing::error!(error = %err, id = e.id, "storing alert failed");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::reading;
    use chrono::{Duration, TimeZone};

    #[tokio::test]
    async fn events_are_broadcast_stored_and_counted() {
        let db = storage::connect_memory().await.unwrap();
        let (tx, rx) = broadcast::channel(256);
        let engine = AlertEngine::spawn(db.clone(), rx).await.unwrap();
        let mut events = engine.subscribe();
        let t0 = Utc.with_ymd_and_hms(2026, 11, 7, 18, 0, 0).unwrap();
        for i in 0..=10 {
            tx.send(reading(t0 + Duration::seconds(i), 3500.0, 21.0, 45.0))
                .unwrap();
        }
        let raised = events.recv().await.unwrap();
        assert_eq!(raised.event, AlertEventKind::Raised);
        assert_eq!(raised.rule, RuleKind::HighPower);
        assert_eq!(raised.ts, t0 + Duration::seconds(10));
        assert_eq!(engine.active_count(), 1);
        let json = serde_json::to_value(&raised).unwrap();
        assert_eq!(json["type"], "alert");
        assert_eq!(json["event"], "raised");
        assert_eq!(json["rule"], "high_power");

        // Disabling the rule clears it straight away.
        let mut rules = storage::alerts::load_rules(&db).await.unwrap();
        rules[0].enabled = false;
        engine.reconfigure(rules).await;
        let cleared = events.recv().await.unwrap();
        assert_eq!(cleared.event, AlertEventKind::Cleared);
        assert_eq!(cleared.id, raised.id);
        assert_eq!(engine.active_count(), 0);

        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let rows = storage::alerts::list(&db, false, 10).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].cleared_at.is_some());
        assert_eq!(rows[0].peak_value, 3500.0);
    }

    #[tokio::test]
    async fn open_alerts_survive_a_restart() {
        let db = storage::connect_memory().await.unwrap();
        storage::alerts::insert_raised(&db, 7, RuleKind::HighTemperature, 1000, 27.0, 26.0, 25.5)
            .await
            .unwrap();
        let (tx, rx) = broadcast::channel(256);
        let engine = AlertEngine::spawn(db.clone(), rx).await.unwrap();
        assert_eq!(engine.active_count(), 1, "re-adopted, not raised again");
        let mut events = engine.subscribe();
        let t0 = Utc.with_ymd_and_hms(2026, 11, 7, 18, 0, 0).unwrap();
        for i in 0..=60 {
            tx.send(reading(t0 + Duration::seconds(i), 500.0, 21.0, 45.0))
                .unwrap();
        }
        let cleared = events.recv().await.unwrap();
        assert_eq!(cleared.event, AlertEventKind::Cleared);
        assert_eq!(cleared.id, 7);
    }
}
