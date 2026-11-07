// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! The live snapshot (section 4.2), shared by `GET /live` and the WebSocket.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use chrono::{DateTime, Utc};

use crate::env::dew_point_c;
use crate::models::{LiveStatus, Reading, Snapshot, SnapshotEnv, SnapshotType, Today};
use crate::state::AppState;

/// Builds a snapshot from the latest reading. `status` is `stale` when the
/// newest reading is older than `stale_after`, `unavailable` when there has
/// never been one.
pub fn build_snapshot(
    latest: Option<Reading>,
    now: DateTime<Utc>,
    stale_after: Duration,
    today: Today,
    active_alerts: u32,
) -> Snapshot {
    let status = match latest {
        None => LiveStatus::Unavailable,
        Some(r) if (now - r.ts).to_std().unwrap_or_default() > stale_after => LiveStatus::Stale,
        Some(_) => LiveStatus::Live,
    };
    Snapshot {
        kind: SnapshotType::Snapshot,
        ts: latest.map_or(now, |r| r.ts),
        status,
        power: latest.map(|r| r.power.into()),
        env: latest.map(|r| SnapshotEnv {
            temperature_c: r.env.temperature_c,
            humidity_pct: r.env.humidity_pct,
            dew_point_c: (dew_point_c(r.env.temperature_c, r.env.humidity_pct) * 10.0).round()
                / 10.0,
        }),
        today,
        active_alerts,
    }
}

/// Current snapshot from the shared state.
pub fn current_snapshot(state: &AppState) -> Snapshot {
    let today = *state.today.borrow();
    let now = Utc::now();
    let tariff = state.tariff.active();
    let standing_p = crate::cost::standing_p(today.date, &tariff);
    let round2 = |v: f64| (v * 100.0).round() / 100.0;
    build_snapshot(
        state.acquisition.latest(),
        now,
        Duration::from_millis(state.config.source.stale_after_ms),
        Today {
            energy_kwh: (today.kwh() * 1000.0).round() / 1000.0,
            cost_gbp: Some(round2((today.usage_cost_p + standing_p) / 100.0)),
            co2_kg: today.co2_g.map(|g| (g / 10.0).round() / 100.0),
            usage_cost_gbp: Some(round2(today.usage_cost_p / 100.0)),
            unit_rate_p: Some((tariff.unit_rate_at(now) * 100.0).round() / 100.0),
        },
        state.alerts.active_count(),
    )
}

/// `GET /api/v1/live`
pub async fn live(State(state): State<AppState>) -> Json<Snapshot> {
    Json(current_snapshot(&state))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::reading;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, 18, 42, 7).unwrap()
    }

    #[test]
    fn fresh_reading_is_live() {
        let r = reading(now() - chrono::Duration::seconds(1), 684.0, 21.4, 46.2);
        let s = build_snapshot(Some(r), now(), Duration::from_secs(5), Today::default(), 0);
        assert_eq!(s.status, LiveStatus::Live);
        assert_eq!(s.power.unwrap().active_w, 684.0);
        assert_eq!(s.env.unwrap().dew_point_c, 9.4);
    }

    #[test]
    fn old_reading_is_stale() {
        let r = reading(now() - chrono::Duration::seconds(6), 684.0, 21.4, 46.2);
        let s = build_snapshot(Some(r), now(), Duration::from_secs(5), Today::default(), 0);
        assert_eq!(s.status, LiveStatus::Stale);
        assert_eq!(s.ts, r.ts, "the snapshot keeps the reading's own time");
    }

    #[test]
    fn no_reading_is_unavailable() {
        let s = build_snapshot(None, now(), Duration::from_secs(5), Today::default(), 0);
        assert_eq!(s.status, LiveStatus::Unavailable);
        assert!(s.power.is_none() && s.env.is_none());
    }
}
