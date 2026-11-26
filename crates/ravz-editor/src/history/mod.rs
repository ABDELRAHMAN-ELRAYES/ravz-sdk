//! `ravz-editor` — Transaction-based inverse-operation [`HistoryStack`], injected [`Clock`]
//! port for deterministic typing coalescing, selection restoration, and bounded eviction.

pub mod clock;
pub mod entry;
pub mod error;
pub mod rebase;
pub mod stack;

pub use clock::Clock;
pub use entry::HistoryEntry;
pub use error::HistoryError;
pub use rebase::{rebase_history_stack, rebase_operation};
pub use stack::{
    HistoryConfig, HistoryStack, DEFAULT_GROUP_WINDOW_MS, DEFAULT_MAX_HISTORY_BYTES,
    MAX_HISTORY_DEPTH,
};
