#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-api` — Phase 4 public runtime facade over `ravz-doc`, `ravz-editor`, and `ravz-render`.
//!
//! All exports carry an explicit [`ExportTier`] (`Experimental` or `Internal`) in
//! [`EXPORT_MANIFEST`]; zero items are marked `Stable` prior to the Phase 5 public API freeze
//! (`§2.4`, `§7.6`).

pub mod batch;
pub mod editor;
pub mod errors;
pub mod events;
pub mod fault;
pub mod handles;
pub mod panic_guard;
pub mod protocol;
pub mod runtime;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

/// Internal re-export seam allowing legacy prototype `bindings/ffi` to depend exclusively on
/// `ravz-api` in strict compliance with `§3.2` Rule 1 ("Bindings depend only on `ravz-api`").
#[doc(hidden)]
pub mod legacy_ffi_seam {
    pub use ravz_doc as doc;
    pub use ravz_editor as editor;
    pub use ravz_render as render;
}

pub use batch::BatchReplayCache;
pub use editor::{CreatedEditor, RavzRuntime};
pub use errors::{error_class_to_str, lookup_registered_code, ApiError};
pub use events::EventStreamManager;
pub use fault::{LifecycleState, RecoveryCache, RequestKindTag};
pub use handles::{EditorSlot, HandleId, HandleRegistry};
pub use panic_guard::{catch_panic, catch_panic_result};
pub use protocol::{
    base64_decode, base64_encode, decode_batch_envelope, decode_batch_result_forward_compat,
    decode_core_hello_forward_compat, decode_create_config, decode_host_hello,
    encode_api_error_json, encode_batch_envelope_canonical, encode_batch_result_canonical,
    encode_core_hello_canonical, encode_create_config_canonical, encode_drain_events_canonical,
    encode_host_hello_canonical, BatchEnvelope, BatchFailurePolicy, BatchResult, BoundaryEvent,
    BoundaryEventKind, BoundaryLimits, CoreHello, CreateConfig, FaultTargetWire, HostHello,
    HostInfoWire, HostPlatform, LoadModeWire, ProtocolRequest, RequestResult, SliceFlags,
    StateSlices, WireOffset, WirePosition, WireSelection, WireUnit, CONTRACT_BUILD_HASH,
    PROTOCOL_VERSION, SDK_VERSION,
};
pub use runtime::{
    build_id_generator, validate_host_caret_answer, CancellationRegistry, HostCaretMoveAnswer,
    HostCaretMoveQuery, HostEntropySource, HostGeometryService, HostNotifyService, HostServices,
    MonotonicHostClock,
};

/// Stability tier assigned to every symbol exported by `ravz-api` (`§7.6`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ExportTier {
    Stable,
    Experimental,
    Internal,
}

/// Machine-readable export manifest entry consumed by tier-verification tests and Phase 5 freeze
/// tooling (`§7.6`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExportEntry {
    pub symbol: &'static str,
    pub tier: ExportTier,
}

/// Authoritative export manifest for `ravz-api` (`§7.6` — zero `Stable` items until Phase 5).
pub const EXPORT_MANIFEST: &[ExportEntry] = &[
    ExportEntry {
        symbol: "PROTOCOL_VERSION",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "SDK_VERSION",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "CONTRACT_BUILD_HASH",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "RavzRuntime",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "CreatedEditor",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandleId",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "ApiError",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "BoundaryLimits",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostHello",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "CoreHello",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "CreateConfig",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "BatchEnvelope",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "BatchFailurePolicy",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "ProtocolRequest",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "BatchResult",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "RequestResult",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "BoundaryEvent",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "BoundaryEventKind",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "SliceFlags",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "StateSlices",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "WireUnit",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "WireOffset",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "WirePosition",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "WireSelection",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostServices",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostGeometryService",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostNotifyService",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostEntropySource",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "LifecycleState",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandleRegistry",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "EditorSlot",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "EventStreamManager",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "BatchReplayCache",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "RecoveryCache",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "MonotonicHostClock",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "CancellationRegistry",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "legacy_ffi_seam",
        tier: ExportTier::Internal,
    },
];
