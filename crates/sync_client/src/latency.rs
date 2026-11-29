/// Commit-to-applied latency samples (ms), bounded ring.
#[derive(Default, Clone)]
pub struct LatencyStats {
    samples: Vec<u32>,
    next: usize,
}
const CAP: usize = 2048;
impl LatencyStats {
    pub fn record(&mut self, ms: i64) {
        let v = ms.clamp(0, u32::MAX as i64) as u32;
        if self.samples.len() < CAP {
            self.samples.push(v);
        } else {
            self.samples[self.next] = v;
            self.next = (self.next + 1) % CAP;
        }
    }
    pub fn percentile(&self, p: f64) -> Option<u32> {
        if self.samples.is_empty() {
            return None;
        }
        let mut s = self.samples.clone();
        s.sort_unstable();
        Some(s[((s.len() - 1) as f64 * p).round() as usize])
    }
    pub fn count(&self) -> usize {
        self.samples.len()
    }
}
