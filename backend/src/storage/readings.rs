// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Reading history. The recorder task is another consumer of the reading
//! broadcast: it folds readings into 10-second buckets and writes them in
//! batches, so the acquisition loop never waits for the database.

use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use tokio::sync::broadcast;

use super::Db;
use crate::energy::MAX_GAP_S;
use crate::models::Reading;

pub const BUCKET_S: i64 = 10;

/// One stored 10-second bucket.
#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct Bucket {
    pub ts: i64,
    pub samples: i64,
    pub voltage_v: f64,
    pub current_a: f64,
    pub active_w: f64,
    pub max_active_w: f64,
    pub apparent_va: f64,
    pub power_factor: f64,
    pub frequency_hz: f64,
    pub temperature_c: f64,
    pub humidity_pct: f64,
    pub energy_wh: f64,
}

pub fn bucket_start(ts: DateTime<Utc>) -> i64 {
    ts.timestamp().div_euclid(BUCKET_S) * BUCKET_S
}

fn secs(ts: DateTime<Utc>) -> f64 {
    ts.timestamp_millis() as f64 / 1000.0
}

/// Running sums for the bucket being filled.
#[derive(Debug, Clone, Default)]
struct Sums {
    ts: i64,
    n: i64,
    voltage: f64,
    current: f64,
    active: f64,
    max_active: f64,
    apparent: f64,
    pf: f64,
    freq: f64,
    temp: f64,
    hum: f64,
    energy_wh: f64,
}

impl Sums {
    fn add(&mut self, r: &Reading) {
        self.n += 1;
        self.voltage += r.power.voltage_v;
        self.current += r.power.current_a;
        self.active += r.power.active_w;
        self.max_active = if self.n == 1 {
            r.power.active_w
        } else {
            self.max_active.max(r.power.active_w)
        };
        self.apparent += r.power.apparent_va;
        self.pf += r.power.power_factor;
        self.freq += r.power.frequency_hz;
        self.temp += r.env.temperature_c;
        self.hum += r.env.humidity_pct;
    }

    fn finish(&self) -> Bucket {
        let n = self.n.max(1) as f64;
        Bucket {
            ts: self.ts,
            samples: self.n,
            voltage_v: self.voltage / n,
            current_a: self.current / n,
            active_w: self.active / n,
            max_active_w: self.max_active,
            apparent_va: self.apparent / n,
            power_factor: self.pf / n,
            frequency_hz: self.freq / n,
            temperature_c: self.temp / n,
            humidity_pct: self.hum / n,
            energy_wh: self.energy_wh,
        }
    }
}

/// Folds readings into 10-second buckets. Energy between two readings uses
/// the earlier power over the real elapsed time and is split at bucket
/// boundaries, so each bucket gets exactly its share.
#[derive(Debug, Default)]
pub struct BucketAccumulator {
    current: Option<Sums>,
    last: Option<(f64, f64)>, // (seconds, watts)
}

impl BucketAccumulator {
    /// Adds a reading; returns the previous bucket when this one starts a new bucket.
    pub fn push(&mut self, r: &Reading) -> Option<Bucket> {
        let now_s = secs(r.ts);
        let start = bucket_start(r.ts);
        let mut done = None;

        // Energy since the previous reading, split at this bucket's start.
        let mut energy_here = 0.0;
        if let Some((prev_s, prev_w)) = self.last {
            let dt = now_s - prev_s;
            if dt > 0.0 && dt <= MAX_GAP_S {
                let boundary = start as f64;
                if prev_s < boundary {
                    if let Some(cur) = self.current.as_mut() {
                        cur.energy_wh += prev_w * (boundary - prev_s) / 3600.0;
                    }
                    energy_here = prev_w * (now_s - boundary) / 3600.0;
                } else {
                    energy_here = prev_w * dt / 3600.0;
                }
            }
        }

        match self.current.as_mut() {
            Some(cur) if cur.ts == start => {}
            Some(_) => {
                done = self.current.take().map(|s| s.finish());
                self.current = Some(Sums {
                    ts: start,
                    ..Sums::default()
                });
            }
            None => {
                self.current = Some(Sums {
                    ts: start,
                    ..Sums::default()
                })
            }
        }
        let cur = self.current.as_mut().expect("set above");
        cur.add(r);
        cur.energy_wh += energy_here;
        self.last = Some((now_s, r.power.active_w));
        done
    }

    /// The bucket being filled, if any (written on shutdown).
    pub fn partial(&self) -> Option<Bucket> {
        self.current.as_ref().map(Sums::finish)
    }
}

/// Writes buckets in one transaction. A bucket that already exists (for
/// example after a quick restart) is merged rather than overwritten.
pub async fn insert_batch(db: &Db, buckets: &[Bucket]) -> Result<(), sqlx::Error> {
    if buckets.is_empty() {
        return Ok(());
    }
    let mut tx = db.begin().await?;
    for b in buckets {
        sqlx::query(
            "INSERT INTO readings (ts, samples, voltage_v, current_a, active_w, max_active_w,
                 apparent_va, power_factor, frequency_hz, temperature_c, humidity_pct, energy_wh)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (ts) DO UPDATE SET
                 active_w = (active_w * samples + excluded.active_w * excluded.samples)
                            / (samples + excluded.samples),
                 max_active_w = MAX(max_active_w, excluded.max_active_w),
                 energy_wh = energy_wh + excluded.energy_wh,
                 samples = samples + excluded.samples",
        )
        .bind(b.ts)
        .bind(b.samples)
        .bind(b.voltage_v)
        .bind(b.current_a)
        .bind(b.active_w)
        .bind(b.max_active_w)
        .bind(b.apparent_va)
        .bind(b.power_factor)
        .bind(b.frequency_hz)
        .bind(b.temperature_c)
        .bind(b.humidity_pct)
        .bind(b.energy_wh)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

/// Watt-hours stored from `from` (inclusive) to `to` (exclusive).
pub async fn energy_wh_between(db: &Db, from: i64, to: i64) -> Result<f64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT COALESCE(SUM(energy_wh), 0.0) FROM readings WHERE ts >= ? AND ts < ?",
    )
    .bind(from)
    .bind(to)
    .fetch_one(db)
    .await
}

pub async fn range(db: &Db, from: i64, to: i64) -> Result<Vec<Bucket>, sqlx::Error> {
    sqlx::query_as("SELECT * FROM readings WHERE ts >= ? AND ts < ? ORDER BY ts")
        .bind(from)
        .bind(to)
        .fetch_all(db)
        .await
}

pub async fn delete_older_than(db: &Db, cutoff: i64) -> Result<u64, sqlx::Error> {
    Ok(sqlx::query("DELETE FROM readings WHERE ts < ?")
        .bind(cutoff)
        .execute(db)
        .await?
        .rows_affected())
}

/// The recorder task: buckets readings and flushes every `flush_every`.
pub fn spawn_recorder(db: Db, mut readings: broadcast::Receiver<Reading>, flush_every: Duration) {
    tokio::spawn(async move {
        let mut acc = BucketAccumulator::default();
        let mut pending: Vec<Bucket> = Vec::new();
        let mut flush = tokio::time::interval(flush_every);
        flush.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                msg = readings.recv() => match msg {
                    Ok(r) => pending.extend(acc.push(&r)),
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!(skipped = n, "recorder lagged behind readings");
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                },
                _ = flush.tick() => {
                    if let Err(e) = insert_batch(&db, &pending).await {
                        tracing::warn!(error = %e, buckets = pending.len(), "saving readings failed, will retry");
                    } else {
                        pending.clear();
                    }
                }
            }
        }
        pending.extend(acc.partial());
        let _ = insert_batch(&db, &pending).await;
    });
}

/// Deletes raw readings older than `retention_days`, once an hour.
pub fn spawn_retention(db: Db, retention_days: i64) {
    tokio::spawn(async move {
        let mut every = tokio::time::interval(Duration::from_secs(3600));
        loop {
            every.tick().await;
            let cutoff = Utc::now().timestamp() - retention_days * 86_400;
            match delete_older_than(&db, cutoff).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(removed = n, "old readings removed"),
                Err(e) => tracing::warn!(error = %e, "reading retention failed"),
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::connect_memory;
    use crate::testing::reading;
    use chrono::{Duration as CDuration, TimeZone};

    fn t0() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, 12, 0, 0).unwrap()
    }

    fn at(ms: i64, w: f64) -> Reading {
        reading(t0() + CDuration::milliseconds(ms), w, 20.0, 50.0)
    }

    #[test]
    fn averages_and_peaks_per_bucket() {
        let mut acc = BucketAccumulator::default();
        assert!(acc.push(&at(0, 100.0)).is_none());
        assert!(acc.push(&at(5000, 300.0)).is_none());
        let b = acc.push(&at(10_000, 50.0)).expect("first bucket done");
        assert_eq!(b.ts, t0().timestamp());
        assert_eq!(b.samples, 2);
        assert_eq!(b.active_w, 200.0);
        assert_eq!(b.max_active_w, 300.0);
        // 100 W for 5 s + 300 W for 5 s = 2000 Ws
        assert!((b.energy_wh - 2000.0 / 3600.0).abs() < 1e-9);
    }

    #[test]
    fn energy_is_split_at_the_bucket_boundary() {
        let mut acc = BucketAccumulator::default();
        acc.push(&at(8000, 3600.0));
        let first = acc.push(&at(12_000, 0.0)).unwrap();
        // 2 s before the boundary at 3600 W = 2 Wh, 2 s after = 2 Wh.
        assert!((first.energy_wh - 2.0).abs() < 1e-9);
        assert!((acc.partial().unwrap().energy_wh - 2.0).abs() < 1e-9);
    }

    #[test]
    fn long_gaps_add_no_energy() {
        let mut acc = BucketAccumulator::default();
        acc.push(&at(0, 1000.0));
        let b = acc.push(&at(600_000, 1000.0)).unwrap();
        assert_eq!(b.energy_wh, 0.0);
        assert_eq!(acc.partial().unwrap().energy_wh, 0.0);
    }

    #[tokio::test]
    async fn batches_are_stored_and_merged() {
        let db = connect_memory().await.unwrap();
        let mut acc = BucketAccumulator::default();
        let mut done = Vec::new();
        for i in 0..=30 {
            done.extend(acc.push(&at(i * 1000, 360.0)));
        }
        assert_eq!(done.len(), 3);
        insert_batch(&db, &done).await.unwrap();
        let rows = range(&db, 0, i64::MAX).await.unwrap();
        assert_eq!(rows.len(), 3);
        // 360 W for 30 s = 3 Wh
        let wh = energy_wh_between(&db, 0, i64::MAX).await.unwrap();
        assert!((wh - 3.0).abs() < 1e-9);

        // Writing the same bucket again (after a restart) adds to it.
        insert_batch(&db, &done[..1]).await.unwrap();
        let wh = energy_wh_between(&db, 0, i64::MAX).await.unwrap();
        assert!((wh - 4.0).abs() < 1e-9);
        assert_eq!(range(&db, 0, i64::MAX).await.unwrap()[0].samples, 20);
    }

    #[tokio::test]
    async fn retention_deletes_old_rows() {
        let db = connect_memory().await.unwrap();
        let mut acc = BucketAccumulator::default();
        let mut done = Vec::new();
        for i in 0..=20 {
            done.extend(acc.push(&at(i * 1000, 100.0)));
        }
        insert_batch(&db, &done).await.unwrap();
        let removed = delete_older_than(&db, t0().timestamp() + 10).await.unwrap();
        assert_eq!(removed, 1);
        assert_eq!(
            range(&db, 0, i64::MAX).await.unwrap()[0].ts,
            t0().timestamp() + 10
        );
    }

    #[tokio::test]
    async fn recorder_writes_from_the_broadcast_channel() {
        let db = connect_memory().await.unwrap();
        let (tx, rx) = broadcast::channel(64);
        spawn_recorder(db.clone(), rx, Duration::from_millis(20));
        for i in 0..=25 {
            tx.send(at(i * 1000, 720.0)).unwrap();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        let rows = range(&db, 0, i64::MAX).await.unwrap();
        assert_eq!(rows.len(), 2, "two complete buckets flushed");
        assert!((rows[0].energy_wh - 2.0).abs() < 1e-9);
    }
}
