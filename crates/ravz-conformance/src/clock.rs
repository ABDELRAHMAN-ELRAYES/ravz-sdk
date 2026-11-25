use std::cell::Cell;
use std::rc::Rc;

use ravz_editor::history::Clock;

/// Deterministic mock [`Clock`] for testing time-window history coalescing (`HIS-001`).
#[derive(Clone, Default, Debug)]
pub struct MockClock {
    now_ms: Rc<Cell<u64>>,
}

impl MockClock {
    #[must_use]
    pub fn new(initial_ms: u64) -> Self {
        Self {
            now_ms: Rc::new(Cell::new(initial_ms)),
        }
    }

    pub fn set(&self, ms: u64) {
        self.now_ms.set(ms);
    }

    pub fn advance(&self, delta_ms: u64) {
        self.now_ms.set(self.now_ms.get().saturating_add(delta_ms));
    }
}

impl Clock for MockClock {
    fn now_millis(&self) -> u64 {
        self.now_ms.get()
    }
}
