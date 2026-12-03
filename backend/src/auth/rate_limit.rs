//! In-memory sliding-window rate limiter (a single home server needs nothing
//! shared). Each key may make `max` attempts per `window`. Also a counter
//! of open connections ([`ConnectionLimiter`]).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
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

/// Counts open long-lived connections (WebSockets): at most `max_total`
/// at once, and at most `max_per_key` from one key (IP address). A slot is
/// held by the returned [`ConnectionSlot`] and freed when it is dropped.
pub struct ConnectionLimiter {
    max_total: usize,
    max_per_key: usize,
    open: Mutex<HashMap<String, usize>>,
}

impl ConnectionLimiter {
    pub fn new(max_total: usize, max_per_key: usize) -> Self {
        Self {
            max_total,
            max_per_key,
            open: Mutex::new(HashMap::new()),
        }
    }

    /// A slot for `key`, or `None` when the key or the server is full.
    pub fn try_acquire(self: &Arc<Self>, key: &str) -> Option<ConnectionSlot> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        let total: usize = open.values().sum();
        let mine = open.get(key).copied().unwrap_or(0);
        if total >= self.max_total || mine >= self.max_per_key {
            return None;
        }
        open.insert(key.to_owned(), mine + 1);
        Some(ConnectionSlot {
            limiter: Arc::clone(self),
            key: key.to_owned(),
        })
    }
}

pub struct ConnectionSlot {
    limiter: Arc<ConnectionLimiter>,
    key: String,
}

impl Drop for ConnectionSlot {
    fn drop(&mut self) {
        let mut open = self.limiter.open.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = open.get_mut(&self.key) {
            *n -= 1;
            if *n == 0 {
                open.remove(&self.key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_slots_are_capped_per_key_and_in_total() {
        let limiter = Arc::new(ConnectionLimiter::new(3, 2));
        let a1 = limiter.try_acquire("a").unwrap();
        let _a2 = limiter.try_acquire("a").unwrap();
        assert!(limiter.try_acquire("a").is_none(), "per-key cap");
        let _b1 = limiter.try_acquire("b").unwrap();
        assert!(limiter.try_acquire("c").is_none(), "total cap");
        drop(a1);
        assert!(limiter.try_acquire("a").is_some(), "freed on drop");
    }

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
