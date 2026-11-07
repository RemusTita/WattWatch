// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! In-memory sliding-window rate limiter (a single home server needs nothing
//! shared). Each key may make `max` attempts per `window`.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct RateLimiter {
    max: usize,
    window: Duration,
    hits: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            max,
            window,
            hits: Mutex::new(HashMap::new()),
        }
    }

    /// Records an attempt. `Err(retry_after)` when the key is over its limit.
    pub fn check(&self, key: &str) -> Result<(), Duration> {
        self.check_at(key, Instant::now())
    }

    pub fn check_at(&self, key: &str, now: Instant) -> Result<(), Duration> {
        let mut hits = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if hits.len() > 10_000 {
            hits.retain(|_, q| {
                q.back()
                    .is_some_and(|t| now.duration_since(*t) < self.window)
            });
        }
        let queue = hits.entry(key.to_owned()).or_default();
        while queue
            .front()
            .is_some_and(|t| now.duration_since(*t) >= self.window)
        {
            queue.pop_front();
        }
        if queue.len() >= self.max {
            let oldest = *queue.front().expect("queue is full so not empty");
            return Err(self.window - now.duration_since(oldest));
        }
        queue.push_back(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_max_then_blocks_until_the_window_passes() {
        let rl = RateLimiter::new(5, Duration::from_secs(60));
        let t0 = Instant::now();
        for i in 0..5 {
            assert!(rl.check_at("k", t0 + Duration::from_secs(i)).is_ok());
        }
        let retry = rl.check_at("k", t0 + Duration::from_secs(10)).unwrap_err();
        assert_eq!(retry, Duration::from_secs(50));
        // Other keys are independent.
        assert!(rl.check_at("other", t0).is_ok());
        // After the first hit leaves the window there is room for one more.
        assert!(rl.check_at("k", t0 + Duration::from_secs(60)).is_ok());
        assert!(rl.check_at("k", t0 + Duration::from_secs(60)).is_err());
    }
}
