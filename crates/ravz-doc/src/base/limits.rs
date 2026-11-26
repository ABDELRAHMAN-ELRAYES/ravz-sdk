use std::sync::atomic::{AtomicBool, Ordering};

use crate::model::document::MAX_NESTING_DEPTH;
use crate::model::error::DocumentError;
use crate::ops::operation::MAX_OPS_PER_TX;
use crate::serialize::CodecLimits;

/// Explicit resource limits governing document parsing, validation, integrity checks, and transactions.
///
/// Callers may tighten or adjust limits up to [`Self::hard_ceilings`], which cannot be exceeded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    pub max_document_bytes: usize,
    pub max_blocks: usize,
    pub max_depth: usize,
    pub max_block_text_bytes: usize,
    pub max_runs_per_block: usize,
    pub max_marks_per_run: usize,
    pub max_props_per_block: usize,
    pub max_ops_per_tx: usize,
    pub max_json_depth: usize,
    pub max_extension_bytes: usize,
    pub max_diagnostics: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_document_bytes: 32 * 1024 * 1024, // 32 MiB provisional default
            max_blocks: 100_000,
            max_depth: MAX_NESTING_DEPTH,
            max_block_text_bytes: 1024 * 1024, // 1 MiB
            max_runs_per_block: 16_384,
            max_marks_per_run: 16,
            max_props_per_block: 256,
            max_ops_per_tx: MAX_OPS_PER_TX,
            max_json_depth: 64,
            max_extension_bytes: 256 * 1024, // 256 KiB unknown/extension preservation budget
            max_diagnostics: 256,
        }
    }
}

impl Limits {
    /// Non-negotiable upper bounds preventing unbounded allocation even when a caller raises defaults.
    #[must_use]
    pub const fn hard_ceilings() -> Self {
        Self {
            max_document_bytes: 128 * 1024 * 1024, // 128 MiB ceiling
            max_blocks: 500_000,
            max_depth: 64,
            max_block_text_bytes: 16 * 1024 * 1024, // 16 MiB ceiling
            max_runs_per_block: 65_536,
            max_marks_per_run: 32,
            max_props_per_block: 1_024,
            max_ops_per_tx: 16_384,
            max_json_depth: 128,
            max_extension_bytes: 2 * 1024 * 1024, // 2 MiB ceiling
            max_diagnostics: 4_096,
        }
    }

    /// Validates that no configured limit is zero or exceeds [`Self::hard_ceilings`].
    pub fn validate(&self) -> Result<(), DocumentError> {
        let ceil = Self::hard_ceilings();
        let checks: [(&'static str, usize, usize); 11] = [
            (
                "max_document_bytes",
                self.max_document_bytes,
                ceil.max_document_bytes,
            ),
            ("max_blocks", self.max_blocks, ceil.max_blocks),
            ("max_depth", self.max_depth, ceil.max_depth),
            (
                "max_block_text_bytes",
                self.max_block_text_bytes,
                ceil.max_block_text_bytes,
            ),
            (
                "max_runs_per_block",
                self.max_runs_per_block,
                ceil.max_runs_per_block,
            ),
            (
                "max_marks_per_run",
                self.max_marks_per_run,
                ceil.max_marks_per_run,
            ),
            (
                "max_props_per_block",
                self.max_props_per_block,
                ceil.max_props_per_block,
            ),
            ("max_ops_per_tx", self.max_ops_per_tx, ceil.max_ops_per_tx),
            ("max_json_depth", self.max_json_depth, ceil.max_json_depth),
            (
                "max_extension_bytes",
                self.max_extension_bytes,
                ceil.max_extension_bytes,
            ),
            (
                "max_diagnostics",
                self.max_diagnostics,
                ceil.max_diagnostics,
            ),
        ];
        for (name, val, max_val) in checks {
            if val == 0 || val > max_val {
                return Err(DocumentError::SerializationLimitExceeded {
                    limit_name: name,
                    limit: max_val,
                });
            }
        }
        Ok(())
    }

    /// Projects serialization-specific limits into [`CodecLimits`].
    #[must_use]
    pub const fn to_codec_limits(&self) -> CodecLimits {
        CodecLimits {
            max_payload_bytes: self.max_document_bytes,
            max_blocks: self.max_blocks,
            max_json_depth: self.max_json_depth,
            max_block_text_bytes: self.max_block_text_bytes,
        }
    }
}

/// Deterministic resource counter charged during parsing, validation, and transaction execution.
#[derive(Clone, Debug)]
pub struct Meter {
    limits: Limits,
    bytes_used: usize,
    blocks_used: usize,
    ops_used: usize,
    extension_bytes_used: usize,
}

impl Meter {
    #[must_use]
    pub const fn new(limits: Limits) -> Self {
        Self {
            limits,
            bytes_used: 0,
            blocks_used: 0,
            ops_used: 0,
            extension_bytes_used: 0,
        }
    }

    #[must_use]
    pub const fn limits(&self) -> &Limits {
        &self.limits
    }

    #[must_use]
    pub const fn bytes_used(&self) -> usize {
        self.bytes_used
    }

    #[must_use]
    pub const fn blocks_used(&self) -> usize {
        self.blocks_used
    }

    #[must_use]
    pub const fn ops_used(&self) -> usize {
        self.ops_used
    }

    #[must_use]
    pub const fn extension_bytes_used(&self) -> usize {
        self.extension_bytes_used
    }

    pub fn charge_bytes(&mut self, amount: usize) -> Result<(), DocumentError> {
        let next = self.bytes_used.saturating_add(amount);
        if next > self.limits.max_document_bytes {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_document_bytes",
                limit: self.limits.max_document_bytes,
            });
        }
        self.bytes_used = next;
        Ok(())
    }

    pub fn charge_blocks(&mut self, count: usize) -> Result<(), DocumentError> {
        let next = self.blocks_used.saturating_add(count);
        if next > self.limits.max_blocks {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_blocks",
                limit: self.limits.max_blocks,
            });
        }
        self.blocks_used = next;
        Ok(())
    }

    pub fn charge_ops(&mut self, count: usize) -> Result<(), DocumentError> {
        let next = self.ops_used.saturating_add(count);
        if next > self.limits.max_ops_per_tx {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_ops_per_tx",
                limit: self.limits.max_ops_per_tx,
            });
        }
        self.ops_used = next;
        Ok(())
    }

    pub fn charge_extension_bytes(&mut self, amount: usize) -> Result<(), DocumentError> {
        let next = self.extension_bytes_used.saturating_add(amount);
        if next > self.limits.max_extension_bytes {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_extension_bytes",
                limit: self.limits.max_extension_bytes,
            });
        }
        self.extension_bytes_used = next;
        Ok(())
    }

    pub fn check_depth(&self, depth: usize) -> Result<(), DocumentError> {
        if depth > self.limits.max_depth {
            return Err(DocumentError::SerializationLimitExceeded {
                limit_name: "max_depth",
                limit: self.limits.max_depth,
            });
        }
        Ok(())
    }
}

/// Cooperative cancellation hook polled at bounded intervals in long-running operations
/// (load, migration, full integrity check) without introducing clocks or async runtimes.
pub trait CancellationHook: Send + Sync {
    fn is_cancelled(&self) -> bool;
}

/// Thread-safe `AtomicBool`-backed [`CancellationHook`] for host/worker cancellation.
#[derive(Default, Debug)]
pub struct AtomicCancellationToken {
    cancelled: AtomicBool,
}

impl AtomicCancellationToken {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cancelled: AtomicBool::new(false),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn reset(&self) {
        self.cancelled.store(false, Ordering::Release);
    }
}

impl CancellationHook for AtomicCancellationToken {
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}
