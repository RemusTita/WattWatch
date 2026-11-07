// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! The acquisition task: the event-driven core. It reads the data source on a
//! fixed tick, independently of any HTTP request, and publishes each reading
//! to two channels:
//!
//! - a `watch` channel holding the latest reading (for `GET /live`), and
//! - a `broadcast` channel carrying every reading as an event (for storage,
//!   the alert engine and the WebSocket fan-out).
//!
//! Commands (switching the scenario) arrive on an `mpsc` channel, so the
//! source is only ever touched by this task.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::MissedTickBehavior;

use crate::models::Reading;
use crate::source::DataSource;

/// Builds a data source for a scenario name.
pub type SourceFactory = Arc<dyn Fn(&str) -> Result<Box<dyn DataSource>, String> + Send + Sync>;

/// What the status endpoint reports about the source.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SourceInfo {
    pub kind: String,
    pub scenario: Option<String>,
    pub last_error: Option<String>,
}

pub enum Command {
    SwitchScenario {
        name: String,
        reply: oneshot::Sender<Result<(), String>>,
    },
}

/// Cloneable handles to the running acquisition task.
#[derive(Clone)]
pub struct Acquisition {
    pub latest: watch::Receiver<Option<Reading>>,
    pub readings: broadcast::Sender<Reading>,
    pub info: watch::Receiver<SourceInfo>,
    commands: mpsc::Sender<Command>,
}

impl Acquisition {
    /// Starts the task. It runs until the runtime shuts down.
    pub fn spawn(source: Box<dyn DataSource>, tick: Duration, factory: SourceFactory) -> Self {
        let (latest_tx, latest) = watch::channel(None);
        let (readings, _) = broadcast::channel(256);
        let (info_tx, info) = watch::channel(info_for(source.as_ref(), None));
        let (commands, cmd_rx) = mpsc::channel(8);

        tokio::spawn(run(
            source,
            tick,
            factory,
            latest_tx,
            readings.clone(),
            info_tx,
            cmd_rx,
        ));

        Self {
            latest,
            readings,
            info,
            commands,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Reading> {
        self.readings.subscribe()
    }

    pub fn latest(&self) -> Option<Reading> {
        *self.latest.borrow()
    }

    /// Asks the task to replace its source with the named scenario.
    pub async fn switch_scenario(&self, name: &str) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.commands
            .send(Command::SwitchScenario {
                name: name.to_owned(),
                reply,
            })
            .await
            .map_err(|_| "acquisition task stopped".to_owned())?;
        rx.await
            .map_err(|_| "acquisition task stopped".to_owned())?
    }
}

fn info_for(source: &dyn DataSource, last_error: Option<String>) -> SourceInfo {
    SourceInfo {
        kind: source.kind().to_owned(),
        scenario: source.scenario().map(str::to_owned),
        last_error,
    }
}

async fn run(
    mut source: Box<dyn DataSource>,
    tick: Duration,
    factory: SourceFactory,
    latest_tx: watch::Sender<Option<Reading>>,
    readings: broadcast::Sender<Reading>,
    info_tx: watch::Sender<SourceInfo>,
    mut cmd_rx: mpsc::Receiver<Command>,
) {
    let mut interval = tokio::time::interval(tick);
    interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = interval.tick() => match source.read(Utc::now()) {
                Ok(reading) => {
                    latest_tx.send_replace(Some(reading));
                    // No subscribers is fine: the send just has no receivers.
                    let _ = readings.send(reading);
                    if info_tx.borrow().last_error.is_some() {
                        info_tx.send_replace(info_for(source.as_ref(), None));
                    }
                }
                Err(err) => {
                    let message = err.to_string();
                    if info_tx.borrow().last_error.as_deref() != Some(message.as_str()) {
                        tracing::warn!(error = %message, "data source read failed");
                        info_tx.send_replace(info_for(source.as_ref(), Some(message)));
                    }
                }
            },
            Some(cmd) = cmd_rx.recv() => match cmd {
                Command::SwitchScenario { name, reply } => {
                    let result = factory(&name).map(|new_source| {
                        tracing::info!(scenario = %name, "switched data source scenario");
                        source = new_source;
                        info_tx.send_replace(info_for(source.as_ref(), None));
                    });
                    let _ = reply.send(result);
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeSource, fake_factory as factory};

    #[tokio::test]
    async fn publishes_readings_without_any_http() {
        let acq = Acquisition::spawn(
            Box::new(FakeSource::constant(500.0)),
            Duration::from_millis(10),
            factory(),
        );
        let mut rx = acq.subscribe();
        let first = rx.recv().await.unwrap();
        let second = rx.recv().await.unwrap();
        assert_eq!(first.power.active_w, 500.0);
        assert!(second.ts >= first.ts);
        assert_eq!(acq.latest().unwrap().power.active_w, 500.0);
    }

    #[tokio::test]
    async fn several_consumers_each_get_every_event() {
        let acq = Acquisition::spawn(
            Box::new(FakeSource::constant(100.0)),
            Duration::from_millis(5),
            factory(),
        );
        let mut a = acq.subscribe();
        let mut b = acq.subscribe();
        let ra = a.recv().await.unwrap();
        let rb = b.recv().await.unwrap();
        assert_eq!(ra, rb);
    }

    #[tokio::test]
    async fn switching_scenario_replaces_the_source() {
        let acq = Acquisition::spawn(
            Box::new(FakeSource::constant(100.0)),
            Duration::from_millis(5),
            factory(),
        );
        acq.switch_scenario("high").await.unwrap();
        assert_eq!(acq.info.borrow().scenario.as_deref(), Some("high"));
        let mut rx = acq.subscribe();
        // Skip a reading that may have been read before the switch.
        let _ = rx.recv().await.unwrap();
        assert_eq!(rx.recv().await.unwrap().power.active_w, 3500.0);

        let err = acq.switch_scenario("missing").await.unwrap_err();
        assert!(err.contains("unknown scenario"));
        assert_eq!(acq.info.borrow().scenario.as_deref(), Some("high"));
    }

    #[tokio::test]
    async fn source_errors_are_reported_and_publishing_stops() {
        let acq = Acquisition::spawn(
            Box::new(FakeSource::constant(100.0).failing_after(2)),
            Duration::from_millis(5),
            factory(),
        );
        let mut info = acq.info.clone();
        info.wait_for(|i| i.last_error.is_some()).await.unwrap();
        let last = acq.latest().unwrap();
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert_eq!(acq.latest().unwrap(), last);
    }
}
