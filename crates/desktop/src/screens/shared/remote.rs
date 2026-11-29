//! What a screen holds of a list it fetches from the server, apart from the synced data: the
//! rows, whether they are loading, why they could not be, and which answer still counts.
//!
//! Owns: `Remote`. Entry points: `Remote::begin` / `finish`.
//! Not allowed: requests, rendering.

/// A list fetched from the server. `items` stays while a refresh is in flight.
#[derive(Clone, Debug)]
pub struct Remote<T> {
    pub items: Vec<T>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    /// Only the answer to the latest request is applied.
    seq: u64,
}

impl<T> Default for Remote<T> {
    fn default() -> Self {
        Remote {
            items: vec![],
            loaded: false,
            loading: false,
            error: None,
            seq: 0,
        }
    }
}

impl<T> Remote<T> {
    /// Mark a request as started and return its ticket.
    pub fn begin(&mut self) -> u64 {
        self.seq += 1;
        self.loading = true;
        self.error = None;
        self.seq
    }

    /// Apply the answer of request `seq` (stale answers are dropped).
    pub fn finish(&mut self, seq: u64, res: Result<Vec<T>, String>) {
        if seq != self.seq {
            return;
        }
        self.loading = false;
        match res {
            Ok(items) => {
                self.items = items;
                self.loaded = true;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// Change rows ahead of the server (it is asked again afterwards), dropping answers
    /// requested before.
    pub fn edit(&mut self, change: impl FnOnce(&mut [T])) {
        change(&mut self.items);
        self.seq += 1;
        self.loading = false;
    }

    /// Forget everything, as for another subject; answers on their way are dropped.
    pub fn clear(&mut self) {
        *self = Remote {
            seq: self.seq + 1,
            ..Default::default()
        };
    }

    /// Remove rows locally once the server confirmed it, and drop answers requested before that.
    pub fn remove(&mut self, gone: impl Fn(&T) -> bool) {
        self.items.retain(|i| !gone(i));
        self.seq += 1;
        self.loading = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_latest_answer_applies_and_removal_beats_stale_ones() {
        let mut r: Remote<i32> = Remote::default();
        let first = r.begin();
        let second = r.begin();
        r.finish(first, Ok(vec![1]));
        assert!(r.loading && !r.loaded);
        r.finish(second, Ok(vec![1, 2]));
        assert_eq!(r.items, [1, 2]);
        let stale = r.begin();
        r.remove(|i| *i == 1);
        r.finish(stale, Ok(vec![1, 2]));
        assert_eq!(r.items, [2], "a revoked row does not come back");
        let failed = r.begin();
        r.finish(failed, Err("offline".into()));
        assert_eq!(r.items, [2]);
        assert_eq!(r.error.as_deref(), Some("offline"));
    }
}
