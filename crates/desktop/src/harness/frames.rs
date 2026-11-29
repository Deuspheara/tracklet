//! Frame-time ring buffer: the last `CAP` frame durations (ms), shown in the debug panel and
//! summarised by `--bench-scroll`.
use std::collections::VecDeque;
use std::sync::Mutex;

const CAP: usize = 512;
static RING: Mutex<VecDeque<f32>> = Mutex::new(VecDeque::new());

/// Push one frame duration (ms) into the ring.
pub fn record(ms: f32) {
    let mut r = RING.lock().unwrap();
    if r.len() == CAP {
        r.pop_front();
    }
    r.push_back(ms);
}

/// Empty the ring.
pub fn clear() {
    RING.lock().unwrap().clear();
}

/// Copy of the recorded frame times.
pub fn snapshot() -> Vec<f32> {
    RING.lock().unwrap().iter().copied().collect()
}

/// (p50, p95, p99, dropped) where `dropped` counts frames longer than `budget_ms`.
pub fn summary(frames: &[f32], budget_ms: f32) -> (f32, f32, f32, usize) {
    if frames.is_empty() {
        return (0., 0., 0., 0);
    }
    let mut v = frames.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |q: f32| v[((v.len() as f32 - 1.) * q).round() as usize];
    let dropped = frames.iter().filter(|f| **f > budget_ms).count();
    (at(0.5), at(0.95), at(0.99), dropped)
}

static MANUAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Bench mode times explicit draws; the interactive render hook must not add display-link deltas.
pub fn set_manual(on: bool) {
    MANUAL.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// True while a harness draws frames by hand (the render loop must not record).
pub fn manual() -> bool {
    MANUAL.load(std::sync::atomic::Ordering::Relaxed)
}
