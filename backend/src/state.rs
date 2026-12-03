//! Shared application state handed to every request handler.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tokio::sync::watch;

use crate::acquisition::Acquisition;
use crate::alerts::AlertEngine;
use crate::auth::rate_limit::{ConnectionLimiter, RateLimiter};
use crate::carbon::CarbonService;
use crate::config::Config;
use crate::energy::{self, TodayEnergy};
use crate::external::{self, carbon::CarbonClient, octopus::OctopusClient};
use crate::storage::{self, Db};
use crate::tariff::{TariffService, TariffSettings};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub acquisition: Acquisition,
    pub today: watch::Receiver<TodayEnergy>,
    pub db: Db,
    /// Sign-in attempts: 5 per minute per IP and username. Also used for
    /// password changes and account deletion (keyed by user id).
    pub login_limiter: Arc<RateLimiter>,
    /// Sign-in attempts per IP whatever the username, so one address cannot
    /// try many usernames: 20 per minute.
    pub login_ip_limiter: Arc<RateLimiter>,
    /// Sign-in attempts per username from all addresses together, so
    /// guesses spread over many IPs are capped too: 10 per minute.
    pub login_account_limiter: Arc<RateLimiter>,
    /// Registration and code checks: 5 per minute per IP.
    pub register_limiter: Arc<RateLimiter>,
    /// Manual "Refresh" of external data: twice a minute in total.
    pub refresh_limiter: Arc<RateLimiter>,
    pub tariff: Arc<TariffService>,
    pub carbon: Arc<CarbonService>,
    pub alerts: AlertEngine,
    /// Caps open WebSocket connections, in total and per IP.
    pub ws_slots: Arc<ConnectionLimiter>,
}

impl AppState {
    /// Loads the tariff (cache only, no network) and wires the consumers of
    /// the reading stream to the acquisition task: today's energy and cost
    /// tracker and the history recorder. Today's totals start from what is
    /// already stored, so a restart keeps them.
    pub async fn new(config: Config, acquisition: Acquisition, db: Db) -> Self {
        let http = external::http_client(Duration::from_secs(config.tariff.timeout_s.max(1)));
        let tariff = TariffService::load(
            db.clone(),
            OctopusClient::new(http, config.tariff.octopus_base_url.clone()),
            TariffSettings::from_config(&config.tariff),
        )
        .await;

        let carbon = CarbonService::load(
            db.clone(),
            CarbonClient::new(
                external::http_client(Duration::from_secs(config.carbon.timeout_s.max(1))),
                config.carbon.base_url.clone(),
            ),
            &config.carbon.postcode,
        )
        .await;

        let date = energy::london_date(Utc::now());
        let midnight = energy::london_midnight_utc(date).timestamp();
        let stored_wh = storage::readings::energy_wh_between(&db, midnight, i64::MAX)
            .await
            .unwrap_or(0.0);
        let stored_cost = crate::cost::slots(&db, midnight, i64::MAX)
            .await
            .map(|s| crate::cost::usage_cost_p(&s, &tariff.active()))
            .unwrap_or(0.0);
        let stored_co2 = match crate::cost::slots(&db, midnight, i64::MAX).await {
            Ok(s) if !s.is_empty() => crate::carbon::co2_for_slots(&s, &carbon.data()),
            _ => None,
        };
        let today = energy::spawn_today_tracker(
            acquisition.subscribe(),
            TodayEnergy::new(date, stored_wh, stored_cost).with_co2(stored_co2),
            tariff.clone(),
            carbon.clone(),
            db.clone(),
        );
        let alerts = AlertEngine::spawn(db.clone(), acquisition.subscribe())
            .await
            .expect("alert rules load from the database");
        storage::readings::spawn_recorder(
            db.clone(),
            acquisition.subscribe(),
            Duration::from_secs(config.database.flush_every_s.max(1)),
        );
        Self {
            config: Arc::new(config),
            acquisition,
            today,
            db,
            login_limiter: Arc::new(RateLimiter::new(5, Duration::from_secs(60))),
            login_ip_limiter: Arc::new(RateLimiter::new(20, Duration::from_secs(60))),
            login_account_limiter: Arc::new(RateLimiter::new(10, Duration::from_secs(60))),
            register_limiter: Arc::new(RateLimiter::new(5, Duration::from_secs(60))),
            refresh_limiter: Arc::new(RateLimiter::new(2, Duration::from_secs(60))),
            tariff,
            carbon,
            alerts,
            ws_slots: Arc::new(ConnectionLimiter::new(
                crate::api::ws::MAX_CONNECTIONS,
                crate::api::ws::MAX_CONNECTIONS_PER_IP,
            )),
        }
    }
}

impl AppState {
    /// Background work for the real server (tests do not start it): external
    /// data refreshes, and deleting expired sessions and old readings.
    pub fn spawn_maintenance(&self) {
        self.tariff.clone().spawn_refresh_loop(Duration::from_secs(
            self.config.tariff.refresh_hours.max(1) * 3600,
        ));
        self.carbon.clone().spawn_refresh_loop();
        storage::readings::spawn_retention(self.db.clone(), self.config.database.retention_days);
        crate::cost::spawn_rollup_job(
            self.db.clone(),
            self.tariff.clone(),
            self.carbon.clone(),
            self.config.database.retention_days,
        );
        let db = self.db.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(3600));
            loop {
                every.tick().await;
                match crate::storage::sessions::delete_expired(&db).await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(removed = n, "expired sessions removed"),
                    Err(e) => tracing::warn!(error = %e, "session cleanup failed"),
                }
            }
        });
    }
}
