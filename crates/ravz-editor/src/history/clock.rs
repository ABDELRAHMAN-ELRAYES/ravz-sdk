/// Injected time source port for deterministic history coalescing (`HIS-001`).
///
/// Core logic must never query OS wall-clock globals directly.
pub trait Clock {
    fn now_millis(&self) -> u64;
}
