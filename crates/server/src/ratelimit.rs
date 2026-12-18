//! Per-key token bucket (key = token hash). In-process; each replica enforces its own share.
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Instant;
use uuid::Uuid;

/// Connections of one account that may be keeping a change back at the same moment.
const HELD_PER_ACCOUNT: usize = 4;

pub struct RateLimiter {
    rate: f64,
    burst: f64,
    buckets: Mutex<HashMap<Vec<u8>, (f64, Instant)>>,
    held: Mutex<HashMap<Uuid, usize>>,
}

/// One of an account's places for a change that waits its turn; given back when dropped.
pub struct Held<'a> {
    limiter: &'a RateLimiter,
    account: Uuid,
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let mut held = self.limiter.held.lock();
        if let Some(n) = held.get_mut(&self.account) {
            *n -= 1;
            if *n == 0 {
                held.remove(&self.account);
            }
        }
    }
}

impl RateLimiter {
    pub fn new(rate: f64) -> Self {
        RateLimiter {
            rate,
            burst: rate * 2.0,
            buckets: Mutex::new(HashMap::new()),
            held: Mutex::new(HashMap::new()),
        }
    }
    /// `None` when the account already keeps as many changes back as it may.
    pub fn hold(&self, account: Uuid) -> Option<Held<'_>> {
        let mut held = self.held.lock();
        let n = held.entry(account).or_default();
        if *n >= HELD_PER_ACCOUNT {
            return None;
        }
        *n += 1;
        Some(Held {
            limiter: self,
            account,
        })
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
