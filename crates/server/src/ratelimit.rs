//! Per-key token bucket (key = token hash). In-process; each replica enforces its own share.
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Instant;

pub struct RateLimiter {
    rate: f64,
    burst: f64,
    buckets: Mutex<HashMap<Vec<u8>, (f64, Instant)>>,
}

impl RateLimiter {
    pub fn new(rate: f64) -> Self {
        RateLimiter {
            rate,
            burst: rate * 2.0,
            buckets: Mutex::new(HashMap::new()),
        }
    }
    pub fn allow(&self, key: &[u8]) -> bool {
        self.allow_n(key, 1.0)
    }
    pub fn allow_n(&self, key: &[u8], n: f64) -> bool {
        let now = Instant::now();
        let mut m = self.buckets.lock();
        if m.len() > 50_000 {
            m.retain(|_, (_, t)| now.duration_since(*t).as_secs() < 60);
        }
        let e = m.entry(key.to_vec()).or_insert((self.burst, now));
        e.0 = (e.0 + now.duration_since(e.1).as_secs_f64() * self.rate).min(self.burst);
        e.1 = now;
        if e.0 >= n {
            e.0 -= n;
            true
        } else {
            false
        }
    }
}
