//! Bounded `batch_id` idempotent replay cache (`§6.3`).

use std::collections::VecDeque;

use crate::protocol::BatchResult;

const DEFAULT_REPLAY_CACHE_CAP: usize = 64;

/// Retains recent `(batch_id, BatchResult)` pairs per editor so replaying an identical `batch_id`
/// returns the cached result with `replayed = true` without re-applying mutations (`§6.3`).
#[derive(Clone, Debug)]
pub struct BatchReplayCache {
    entries: VecDeque<(String, BatchResult)>,
    capacity: usize,
}

impl Default for BatchReplayCache {
    fn default() -> Self {
        Self::new(DEFAULT_REPLAY_CACHE_CAP)
    }
}

impl BatchReplayCache {
    #[must_use]
    pub const fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            capacity,
        }
    }

    #[must_use]
    pub fn lookup(&self, batch_id: &str) -> Option<BatchResult> {
        for (id, res) in &self.entries {
            if id == batch_id {
                let mut copy = res.clone();
                copy.replayed = true;
                return Some(copy);
            }
        }
        None
    }

    pub fn record(&mut self, batch_id: String, result: BatchResult) {
        if self.capacity == 0 {
            return;
        }
        if self.entries.len() >= self.capacity {
            let _ = self.entries.pop_front();
        }
        self.entries.push_back((batch_id, result));
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
