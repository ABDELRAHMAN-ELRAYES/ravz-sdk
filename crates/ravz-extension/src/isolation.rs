//! Fault containment, handler time-budget accounting, and rolling circuit-breaker quarantine
//! (`Phase 5 §11`, `EXT-012`..`EXT-014`, `EXT-020`, `ADR-X06`).

use std::collections::VecDeque;

use ravz_doc::codes;

use crate::diagnostics::{DiagnosticSink, ExtDiag};

/// Configurable fault-isolation and circuit-breaker parameters (`§11.2`, provisional defaults).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct IsolationConfig {
    /// Provisional post-return handler duration warning budget in microseconds (`5,000 µs` = `5 ms`).
    pub handler_budget_us: u64,
    /// Rolling invocation window size inspected by the circuit breaker (`16` calls).
    pub window_size: usize,
    /// Total fault weight within `window_size` that triggers quarantine (`3` faults).
    pub quarantine_threshold: u32,
}

impl Default for IsolationConfig {
    fn default() -> Self {
        Self {
            handler_budget_us: 5_000,
            window_size: 16,
            quarantine_threshold: 3,
        }
    }
}

/// Per-extension fault history and quarantine tracker (`§11.2`).
#[derive(Clone, Debug)]
pub struct ExtensionFaultTracker {
    ext_id: String,
    config: IsolationConfig,
    recent_weights: VecDeque<u32>,
    total_faults: u64,
    quarantined: bool,
    quarantine_reported: bool,
}

impl ExtensionFaultTracker {
    #[must_use]
    pub fn new(ext_id: impl Into<String>, config: IsolationConfig) -> Self {
        Self {
            ext_id: ext_id.into(),
            config,
            recent_weights: VecDeque::with_capacity(config.window_size.max(1)),
            total_faults: 0,
            quarantined: false,
            quarantine_reported: false,
        }
    }

    #[must_use]
    pub const fn is_quarantined(&self) -> bool {
        self.quarantined
    }

    #[must_use]
    pub const fn total_faults(&self) -> u64 {
        self.total_faults
    }

    /// Records a clean invocation (`weight = 0`), advancing the rolling window.
    pub fn record_success(
        &mut self,
        elapsed_us: u64,
        contrib_id: &str,
        sink: &mut DiagnosticSink,
    ) -> bool {
        if elapsed_us > self.config.handler_budget_us {
            sink.push(
                ExtDiag::warning(
                    codes::EXT_014,
                    &self.ext_id,
                    format!(
                        "handler exceeded provisional budget ({} us > {} us)",
                        elapsed_us, self.config.handler_budget_us
                    ),
                )
                .with_contribution(contrib_id),
            );
            return self.push_weight(1, sink);
        }
        self.push_weight(0, sink)
    }

    /// Records a handler failure (`EXT-012` throw/panic or `EXT-013` invalid outcome), returning
    /// `true` if this fault newly transitioned the extension into quarantine (`EXT-020`).
    pub fn record_fault(&mut self, weight: u32, sink: &mut DiagnosticSink) -> bool {
        self.total_faults = self.total_faults.saturating_add(1);
        self.push_weight(weight.max(1), sink)
    }

    /// Explicitly clears quarantine so the host can re-enable a repaired/transiently faulted extension.
    pub fn reenable(&mut self) {
        self.quarantined = false;
        self.quarantine_reported = false;
        self.recent_weights.clear();
    }

    fn push_weight(&mut self, weight: u32, sink: &mut DiagnosticSink) -> bool {
        if self.recent_weights.len() >= self.config.window_size.max(1) {
            self.recent_weights.pop_front();
        }
        self.recent_weights.push_back(weight);
        let sum: u32 = self.recent_weights.iter().copied().sum();
        if !self.quarantined && sum >= self.config.quarantine_threshold {
            self.quarantined = true;
            if !self.quarantine_reported {
                self.quarantine_reported = true;
                sink.push(ExtDiag::error(
                    codes::EXT_020,
                    &self.ext_id,
                    format!(
                        "extension quarantined after fault weight {sum} >= {} within {} calls",
                        self.config.quarantine_threshold, self.config.window_size
                    ),
                ));
            }
            return true;
        }
        false
    }
}
