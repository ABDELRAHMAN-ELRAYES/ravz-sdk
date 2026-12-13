//! Editor lifecycle & fault state machine (`§7.2`, `§10.3`, `§10.5`, `ADR-B08`).

use std::sync::Arc;

use ravz_doc::Code;

use crate::errors::ApiError;

/// Discriminant of protocol request kinds used to enforce the `Ready` / `Faulted` / `Disposed`
/// state matrix (`§7.2`, `BND-006`, `BND-010`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum RequestKindTag {
    LoadDocument,
    ReplaceDocument,
    ExportDocument,
    Command,
    Intent,
    SetSelection,
    Group,
    QueryCapabilities,
    QueryState,
    QuerySnapshot,
    SetMode,
    SetHostInfo,
    Cancel,
    FaultInject,
}

impl RequestKindTag {
    /// Returns `true` when this request is safe to execute on a `Faulted` editor (`§7.2`).
    #[must_use]
    pub const fn is_recovery_safe(self) -> bool {
        matches!(
            self,
            Self::ExportDocument | Self::QueryState | Self::QuerySnapshot
        )
    }
}

/// Lifecycle state of an editor handle (`§7.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LifecycleState {
    Ready,
    Faulted { code: Code, reason: String },
    Disposed,
}

impl LifecycleState {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Faulted { .. } => "faulted",
            Self::Disposed => "disposed",
        }
    }

    /// Validates whether `tag` is permitted in the current [`LifecycleState`].
    pub fn check_request_allowed(
        &self,
        handle_raw: u64,
        tag: RequestKindTag,
    ) -> Result<(), ApiError> {
        match self {
            Self::Ready => Ok(()),
            Self::Faulted { code, .. } => {
                if tag.is_recovery_safe() {
                    Ok(())
                } else {
                    Err(ApiError::faulted(handle_raw, code.id))
                }
            }
            Self::Disposed => Err(ApiError::disposed(handle_raw)),
        }
    }
}

/// Last known-good canonical document cache retained by `ravz-api` so `export_document` succeeds
/// safely even after an editor transitions to `Faulted` (`§10.5` Hypothesis `H-A6`), without
/// paying `O(N)` full-document JSON serialization on every normal keystroke.
#[derive(Clone, Debug)]
pub struct RecoveryCache {
    materialized_json: Option<Arc<str>>,
    last_committed_revision: u64,
}

impl RecoveryCache {
    #[must_use]
    pub fn new(initial_json: String, revision: u64) -> Self {
        Self {
            materialized_json: Some(Arc::from(initial_json)),
            last_committed_revision: revision,
        }
    }

    /// Marks `revision` committed in `O(1)` without eagerly serializing the full document.
    pub fn mark_committed(&mut self, revision: u64) {
        if self.last_committed_revision != revision {
            self.materialized_json = None;
            self.last_committed_revision = revision;
        }
    }

    pub fn store_materialized(&mut self, committed_json: String, revision: u64) {
        self.materialized_json = Some(Arc::from(committed_json));
        self.last_committed_revision = revision;
    }

    #[must_use]
    pub const fn has_materialized(&self) -> bool {
        self.materialized_json.is_some()
    }

    #[must_use]
    pub fn last_committed_json(&self) -> Option<&str> {
        self.materialized_json.as_deref()
    }

    #[must_use]
    pub const fn last_committed_revision(&self) -> u64 {
        self.last_committed_revision
    }
}
