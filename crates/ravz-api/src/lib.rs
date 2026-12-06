#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-api` — Public runtime facade over `ravz-doc`, `ravz-editor`, `ravz-render`, and
//! `ravz-extension` (`Phase 4 & Phase 5`, `ADR-B01`, `ADR-X04`, `ADR-X05`).
//!
//! Every exported symbol carries an explicit [`ExportTier`] (`Stable`, `Experimental`, or
//! `Internal`) verified against `contracts/api/tiers.json` and `contracts/api/snapshots/rust/` by
//! `tools/api-snapshot/verify-snapshots.mjs` (`§12`, `§13`).

pub(crate) mod batch;
pub(crate) mod editor;
pub(crate) mod errors;
pub(crate) mod events;
pub(crate) mod ext_bridge;
pub(crate) mod fault;
pub(crate) mod handles;
pub(crate) mod panic_guard;
pub(crate) mod protocol;
pub(crate) mod runtime;
#[cfg(any(test, feature = "testing"))]
#[doc(hidden)]
pub mod testing;

/// Internal re-export seam allowing legacy prototype `bindings/ffi` to depend exclusively on
/// `ravz-api` in strict compliance with `§3.2` Rule 1 ("Bindings depend only on `ravz-api`").
/// @tier internal
#[doc(hidden)]
pub mod legacy_ffi_seam {
    pub use ravz_doc as doc;
    pub use ravz_editor as editor;
    pub use ravz_render as render;
}

// ---------------------------------------------------------------------------
// Internal carrier boundary helpers (`#[doc(hidden)]`, `@tier internal`)
// ---------------------------------------------------------------------------

/// @tier internal
#[doc(hidden)]
pub use panic_guard::{catch_panic, catch_panic_result};

/// @tier internal
#[doc(hidden)]
pub use protocol::encode_api_error_json;

// ---------------------------------------------------------------------------
// Stable Freeze-Candidate Surface (`@tier stable`, Phase 5 §12–§13)
// ---------------------------------------------------------------------------

/// @tier stable
pub use editor::{CreatedEditor, RavzRuntime};
/// @tier stable
pub use errors::ApiError;
/// @tier stable
pub use fault::LifecycleState;
/// @tier stable
pub use handles::HandleId;
/// @tier stable
pub use protocol::{
    decode_batch_envelope, decode_batch_result_forward_compat, decode_core_hello_forward_compat,
    decode_create_config, decode_host_hello, encode_batch_envelope_canonical,
    encode_batch_result_canonical, encode_core_hello_canonical, encode_create_config_canonical,
    encode_drain_events_canonical, encode_host_hello_canonical, BatchEnvelope, BatchFailurePolicy,
    BatchResult, BoundaryEvent, BoundaryEventKind, BoundaryLimits, CoreHello, CreateConfig,
    HostHello, HostInfoWire, HostPlatform, LoadModeWire, ProtocolRequest, RequestResult,
    SliceFlags, StateSlices, WireOffset, WirePosition, WireSelection, WireUnit,
    CONTRACT_BUILD_HASH, PROTOCOL_VERSION, SDK_VERSION,
};
/// @tier stable
pub use ravz_extension::{
    ConflictPolicy, ExtensionHandle, ExtensionLimits, ExtensionManifest, ExtensionStatus,
    PlatformTarget, ResolvedUiItem, CURRENT_EXTENSION_API_VERSION,
};
/// @tier stable
pub use runtime::HostServices;

// ---------------------------------------------------------------------------
// Experimental Surface (`@tier experimental`, Phase 5 §12.1 — T2 handlers, host services, dogfood)
// ---------------------------------------------------------------------------

/// @tier experimental
pub use ext_bridge::{HostExtensionService, RustExtensionPortRegistry};
/// @tier experimental
pub use protocol::FaultTargetWire;
/// @tier experimental
pub use ravz_extension::{
    HandlerCallReturn, HandlerContext, HandlerFault, HandlerOutcome, HandlerPort, ProposedOp,
    DOGFOOD_BUILTINS_MANIFEST_JSON,
};
/// @tier experimental
pub use runtime::{
    HostCaretMoveAnswer, HostCaretMoveQuery, HostEntropySource, HostGeometryService,
    HostNotifyService,
};

/// Stability tier assigned to every symbol exported by `ravz-api` (`§12.1`).
/// @tier stable
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ExportTier {
    Stable,
    Experimental,
    Internal,
}

/// Machine-readable export manifest entry consumed by tier-verification and API snapshot tooling (`§12.1`).
/// @tier stable
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExportEntry {
    pub symbol: &'static str,
    pub tier: ExportTier,
}

/// Authoritative export manifest for `ravz-api` (`Phase 5 §12–§13` Freeze Candidate).
/// @tier stable
pub const EXPORT_MANIFEST: &[ExportEntry] = &[
    // Stable constants
    ExportEntry {
        symbol: "PROTOCOL_VERSION",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "SDK_VERSION",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "CONTRACT_BUILD_HASH",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "CURRENT_EXTENSION_API_VERSION",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "EXPORT_MANIFEST",
        tier: ExportTier::Stable,
    },
    // Stable runtime & types
    ExportEntry {
        symbol: "ExportTier",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ExportEntry",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "RavzRuntime",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "CreatedEditor",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "HandleId",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ApiError",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "LifecycleState",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "BoundaryLimits",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "HostHello",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "CoreHello",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "CreateConfig",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "HostInfoWire",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "HostPlatform",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "LoadModeWire",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "BatchEnvelope",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "BatchFailurePolicy",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ProtocolRequest",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "BatchResult",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "RequestResult",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "BoundaryEvent",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "BoundaryEventKind",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "SliceFlags",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "StateSlices",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "WireUnit",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "WireOffset",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "WirePosition",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "WireSelection",
        tier: ExportTier::Stable,
    },
    // Stable declarative extension contracts
    ExportEntry {
        symbol: "ConflictPolicy",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ExtensionHandle",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ExtensionLimits",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ExtensionManifest",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ExtensionStatus",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "PlatformTarget",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "ResolvedUiItem",
        tier: ExportTier::Stable,
    },
    // Stable canonical wire codec functions
    ExportEntry {
        symbol: "decode_batch_envelope",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "decode_batch_result_forward_compat",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "decode_core_hello_forward_compat",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "decode_create_config",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "decode_host_hello",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "encode_batch_envelope_canonical",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "encode_batch_result_canonical",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "encode_core_hello_canonical",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "encode_create_config_canonical",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "encode_drain_events_canonical",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "encode_host_hello_canonical",
        tier: ExportTier::Stable,
    },
    // Experimental host services, T2 handlers, & testing hooks
    ExportEntry {
        symbol: "HostServices",
        tier: ExportTier::Stable,
    },
    ExportEntry {
        symbol: "HostGeometryService",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostCaretMoveQuery",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HostCaretMoveAnswer",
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
        symbol: "HostExtensionService",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "RustExtensionPortRegistry",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandlerPort",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandlerContext",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandlerOutcome",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandlerCallReturn",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "HandlerFault",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "ProposedOp",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "FaultTargetWire",
        tier: ExportTier::Experimental,
    },
    ExportEntry {
        symbol: "DOGFOOD_BUILTINS_MANIFEST_JSON",
        tier: ExportTier::Experimental,
    },
    // Internal carrier seams (`#[doc(hidden)]`)
    ExportEntry {
        symbol: "catch_panic",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "catch_panic_result",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "encode_api_error_json",
        tier: ExportTier::Internal,
    },
    ExportEntry {
        symbol: "legacy_ffi_seam",
        tier: ExportTier::Internal,
    },
];
