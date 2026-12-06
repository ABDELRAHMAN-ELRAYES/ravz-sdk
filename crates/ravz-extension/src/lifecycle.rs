//! Extension lifecycle state machine (`Phase 5 §8.1`, `EXT-015`, `EXT-022`).

use ravz_doc::codes;

use crate::diagnostics::ExtDiag;

/// Explicit extension lifecycle state (`§8.1`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[non_exhaustive]
pub enum LifecycleState {
    Registered,
    Resolved,
    Activating,
    Active,
    Deactivating,
    Inactive,
    Faulted,
    Disposed,
}

impl LifecycleState {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Registered => "registered",
            Self::Resolved => "resolved",
            Self::Activating => "activating",
            Self::Active => "active",
            Self::Deactivating => "deactivating",
            Self::Inactive => "inactive",
            Self::Faulted => "faulted",
            Self::Disposed => "disposed",
        }
    }
}

/// Lifecycle transition triggers (`§8.1`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LifecycleEvent {
    ResolveOk,
    BeginActivate,
    FinishActivateOk,
    ActivateRollback,
    BeginDeactivate,
    FinishDeactivateOk,
    QuarantineFault,
    ReenableFromQuarantine,
    Dispose,
}

/// Pure, total transition table (`§8.1`).
///
/// - Any non-`Dispose` operation on `Disposed` returns `EXT-022`.
/// - `Dispose` on `Disposed` is an idempotent no-op returning `Ok(Disposed)`.
/// - Any other disallowed `(state, event)` pair returns `EXT-015`.
pub fn step_lifecycle(
    ext_id: &str,
    current: LifecycleState,
    event: LifecycleEvent,
) -> Result<LifecycleState, ExtDiag> {
    if current == LifecycleState::Disposed {
        if event == LifecycleEvent::Dispose {
            return Ok(LifecycleState::Disposed);
        }
        return Err(ExtDiag::error(
            codes::EXT_022,
            ext_id,
            "cannot operate on a disposed extension",
        ));
    }

    match (current, event) {
        (_, LifecycleEvent::Dispose) => Ok(LifecycleState::Disposed),

        (LifecycleState::Registered | LifecycleState::Inactive, LifecycleEvent::ResolveOk) => {
            Ok(LifecycleState::Resolved)
        }
        (LifecycleState::Resolved, LifecycleEvent::ResolveOk) => Ok(LifecycleState::Resolved),

        (LifecycleState::Resolved | LifecycleState::Inactive, LifecycleEvent::BeginActivate) => {
            Ok(LifecycleState::Activating)
        }
        (LifecycleState::Activating, LifecycleEvent::FinishActivateOk) => {
            Ok(LifecycleState::Active)
        }
        (LifecycleState::Activating, LifecycleEvent::ActivateRollback) => {
            Ok(LifecycleState::Resolved)
        }

        (LifecycleState::Active | LifecycleState::Faulted, LifecycleEvent::BeginDeactivate) => {
            Ok(LifecycleState::Deactivating)
        }
        (LifecycleState::Deactivating, LifecycleEvent::FinishDeactivateOk) => {
            Ok(LifecycleState::Inactive)
        }

        (
            LifecycleState::Active | LifecycleState::Activating | LifecycleState::Deactivating,
            LifecycleEvent::QuarantineFault,
        ) => Ok(LifecycleState::Faulted),

        (LifecycleState::Faulted, LifecycleEvent::ReenableFromQuarantine) => {
            Ok(LifecycleState::Active)
        }

        _ => Err(ExtDiag::error(
            codes::EXT_015,
            ext_id,
            format!(
                "illegal lifecycle transition from '{}' via {:?}",
                current.as_str(),
                event
            ),
        )),
    }
}
