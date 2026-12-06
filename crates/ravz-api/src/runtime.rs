//! Concurrency contract, host-service callbacks, monotonic clock, entropy/ID injection, and
//! cooperative cancellation (`§9`, `§12`, `ADR-B02`, `ADR-B09`, `ADR-B11`).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ravz_doc::{AtomicCancellationToken, BlockId, Document, SeededIdGenerator};
use ravz_editor::history::Clock;

use crate::errors::ApiError;

/// Validated geometry query sent from `ravz-api` to a host callback when resolving layout-dependent
/// caret movement (`§9.1`, `ADR-B09` Candidate A, zero internal locks held per `BND-007`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HostCaretMoveQuery {
    pub epoch: u64,
    pub block_id: BlockId,
    pub current_utf8_offset: usize,
    pub direction: String,
}

/// Answer returned by [`HostGeometryService::resolve_caret_move`], validated by `ravz-api` before
/// mutating selection (`BND-019`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HostCaretMoveAnswer {
    pub epoch: u64,
    pub target_block_id: BlockId,
    pub target_utf8_offset: usize,
}

/// Optional host-implemented geometry callback (`§9.1`..`§9.3`).
///
/// Implementations in bindings MUST catch host exceptions (JS/Swift/Kotlin) at the shim boundary
/// and return `Err(description)` rather than unwinding through Rust frames (`BND-011`, `BND-019`).
pub trait HostGeometryService: Send + Sync {
    fn resolve_caret_move(
        &self,
        query: &HostCaretMoveQuery,
    ) -> Result<Option<HostCaretMoveAnswer>, String>;
}

/// Optional post-call notification hook invoked AFTER the editor lock is released (`BND-007`).
/// Carries no state absent from `BatchResult` (`H-A2`, `§8.3`).
pub trait HostNotifyService: Send + Sync {
    fn on_batch_committed(&self, handle_raw: u64, revision: u64);
}

/// Explicit host entropy provider used when seeding an editor without an explicit deterministic
/// `seed` (`§9.4`, `ADR-B11` — zero ambient randomness inside the core or on WASM).
pub trait HostEntropySource: Send + Sync {
    fn fill_seed_bytes(&self, dest: &mut [u8; 16]) -> Result<(), String>;
}

/// Bundle of optional host-provided callbacks attached to an editor at creation.
#[derive(Clone, Default)]
pub struct HostServices {
    pub geometry: Option<Arc<dyn HostGeometryService>>,
    pub notify: Option<Arc<dyn HostNotifyService>>,
    pub entropy: Option<Arc<dyn HostEntropySource>>,
    pub extensions: Option<Arc<dyn crate::ext_bridge::HostExtensionService>>,
    pub rust_extension_ports: Option<crate::ext_bridge::RustExtensionPortRegistry>,
    #[cfg(any(test, feature = "testing"))]
    pub use_standard_test_handler_pack: bool,
}

impl fmt::Debug for HostServices {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostServices")
            .field("has_geometry", &self.geometry.is_some())
            .field("has_notify", &self.notify.is_some())
            .field("has_entropy", &self.entropy.is_some())
            .field("has_extensions", &self.extensions.is_some())
            .finish()
    }
}

/// Validates a [`HostCaretMoveAnswer`] against the live [`Document`] and `expected_epoch`
/// (`BND-019` — invalid host return yields `HOST_CALLBACK_FAILED` and zero state change).
pub fn validate_host_caret_answer(
    ans: &HostCaretMoveAnswer,
    expected_epoch: u64,
    doc: &Document,
) -> Result<(), ApiError> {
    if ans.epoch != expected_epoch {
        return Err(ApiError::host_callback_failed(
            "geometry.resolve_caret_move",
            format!(
                "stale epoch in host callback answer (expected {expected_epoch}, got {})",
                ans.epoch
            ),
        ));
    }
    let Some(block) = doc.block(ans.target_block_id) else {
        return Err(ApiError::host_callback_failed(
            "geometry.resolve_caret_move",
            format!("host returned non-existent block {}", ans.target_block_id),
        ));
    };
    let plain = block.content.to_plain_text();
    if ans.target_utf8_offset > plain.len()
        || !ravz_doc::richtext::is_grapheme_boundary(&plain, ans.target_utf8_offset)
            .unwrap_or(false)
    {
        return Err(ApiError::host_callback_failed(
            "geometry.resolve_caret_move",
            format!(
                "host returned invalid or mid-grapheme UTF-8 offset {}",
                ans.target_utf8_offset
            ),
        ));
    }
    Ok(())
}

///Derives a deterministic [`SeededIdGenerator`] from an explicit `seed` or a [`HostEntropySource`].
pub fn build_id_generator(
    explicit_seed: Option<u64>,
    entropy: Option<&Arc<dyn HostEntropySource>>,
) -> Result<SeededIdGenerator, ApiError> {
    if let Some(s) = explicit_seed {
        return Ok(SeededIdGenerator::new(s.max(1), 1));
    }
    if let Some(src) = entropy {
        let mut buf = [0u8; 16];
        src.fill_seed_bytes(&mut buf)
            .map_err(|e| ApiError::host_callback_failed("entropy.fill_seed_bytes", e))?;
        let hi = u64::from_le_bytes([
            buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
        ])
        .max(1);
        let lo = u64::from_le_bytes([
            buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14], buf[15],
        ])
        .max(1);
        return Ok(SeededIdGenerator::new(hi, lo));
    }
    Ok(SeededIdGenerator::new(1, 1))
}

/// Host-driven monotonic millisecond clock (`§9.4`, `ADR-B11`).
/// Never queries OS wall-clock or host timers.
#[derive(Clone, Debug)]
pub struct MonotonicHostClock {
    current_ms: Arc<AtomicU64>,
}

impl MonotonicHostClock {
    #[must_use]
    pub fn new(initial_ms: u64) -> Self {
        Self {
            current_ms: Arc::new(AtomicU64::new(initial_ms)),
        }
    }

    /// Advances the clock to `next_ms`, rejecting non-monotonic backwards timestamps with
    /// `INVALID_ARGUMENT` (`§9.4`).
    pub fn advance_to(&self, next_ms: u64) -> Result<(), ApiError> {
        let prev = self.current_ms.load(Ordering::Acquire);
        if next_ms < prev {
            return Err(ApiError::invalid_arg(format!(
                "non-monotonic host timestampMs {next_ms} < previous {prev}"
            )));
        }
        self.current_ms.store(next_ms, Ordering::Release);
        Ok(())
    }
}

impl Clock for MonotonicHostClock {
    fn now_millis(&self) -> u64 {
        self.current_ms.load(Ordering::Acquire)
    }
}

/// Per-editor map of active cooperative [`AtomicCancellationToken`]s triggerable from any thread
/// (`§12.4`).
#[derive(Clone, Default, Debug)]
pub struct CancellationRegistry {
    tokens: Arc<Mutex<BTreeMap<String, Arc<AtomicCancellationToken>>>>,
}

impl CancellationRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&self, token_id: &str) -> Arc<AtomicCancellationToken> {
        let tok = Arc::new(AtomicCancellationToken::new());
        if let Ok(mut guard) = self.tokens.lock() {
            if guard.len() >= 256 {
                guard.clear();
            }
            guard.insert(token_id.to_owned(), Arc::clone(&tok));
        }
        tok
    }

    pub fn remove(&self, token_id: &str) {
        if let Ok(mut guard) = self.tokens.lock() {
            guard.remove(token_id);
        }
    }

    /// Signals cooperative cancellation on `token_id` if active (`§12.4`).
    pub fn cancel(&self, token_id: &str) -> bool {
        if let Ok(guard) = self.tokens.lock() {
            if let Some(tok) = guard.get(token_id) {
                tok.cancel();
                return true;
            }
        }
        false
    }
}
