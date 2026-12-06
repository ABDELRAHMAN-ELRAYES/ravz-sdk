//! `ravz-extension` — Ravz SDK Phase 5 Extension Host (`#!(forbid(unsafe_code))`, pure `std`).
//!
//! Provides:
//! - Validated extension manifests (`ExtensionManifest`), SHA-256 content-hash idempotency, and
//!   `ravzApi` semantic compatibility checks (`CURRENT_EXTENSION_API_VERSION = 1.0.0`);
//! - Order-independent topological dependency resolution (`(priority DESC, id_ascii ASC)`);
//! - Total 8-state lifecycle state machine (`Registered`, `Resolved`, `Activating`, `Active`,
//!   `Deactivating`, `Inactive`, `Faulted`, `Disposed`) with atomic staged activation rollback;
//! - Declarative contribution registries (`blocks`, `inlines`, `marks`, `commands`, `keymaps`,
//!   linear-time `O(W)` `input_rules`, `ui_items`, `node_views`) plus `T2`/`T3` [`HandlerPort`]
//!   command proposals, post-commit `events`, and transient `decorations`;
//! - Explicit `Strict` vs `Lenient` conflict handling (`EXT-009`..`EXT-011`) and rolling
//!   circuit-breaker fault quarantine (`EXT-012`..`EXT-014`, `EXT-016`, `EXT-020`);
//! - First-party built-in dogfooding (`DOGFOOD_BUILTINS_MANIFEST_JSON` / `ravz.builtins`).
//!
//! ### Public API Tier Policy
//! Direct Rust consumers embed Ravz through `ravz-api`; `ravz-extension` types re-exported by
//! `ravz-api` carry explicit `stable` or `experimental` tier markers in `contracts/api/tiers.json`.

#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod compat;
pub mod conflicts;
pub mod contributions;
pub mod diagnostics;
pub mod handlers;
pub mod isolation;
pub mod lifecycle;
pub mod limits;
pub mod manifest;
pub mod registry;
pub mod resolve;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use compat::{SemVer, VersionRange, CURRENT_EXTENSION_API_VERSION};
pub use conflicts::{ConflictKind, ConflictPolicy};
pub use contributions::{
    assemble_schema, assemble_view_registry, inspect_document_extension_compat,
    stamp_document_extension_requirements, validate_namespaced_contribution_id, AssembledSchema,
    CaptureCharClass, Chord, ChordSequence, CommandExecKind, CommandTemplate, ExtBlockSpec,
    ExtCommandSpec, ExtDecorationProviderSpec, ExtEventSubscriptionSpec, ExtEventTopic,
    ExtInlineAtomSpec, ExtInputRuleSpec, ExtKeybindingSpec, ExtMarkSpec, ExtNodeViewKind,
    ExtNodeViewSpec, ExtUiItemSpec, ExtensionSchemaSlice, InputPattern, InputRuleAction,
    InsertRelativePos, LinearMatch, LinearPattern, PlatformTarget, ResolvedUiItem,
    SelectionKindMatch, TemplateStep, UiItemKind, ValueExpr, WhenCondition,
    DOC_META_KIND_VERSIONS_KEY,
};
pub use diagnostics::{DiagnosticSink, ExtDiag, Severity};
pub use handlers::{
    compile_proposal_to_plan, CommitEventView, HandlerCallReturn, HandlerContext, HandlerFault,
    HandlerOutcome, HandlerPort, ProposedOp,
};
pub use isolation::{ExtensionFaultTracker, IsolationConfig};
pub use lifecycle::{step_lifecycle, LifecycleEvent, LifecycleState};
pub use limits::ExtensionLimits;
pub use manifest::{Capability, ExtensionManifest, ExtensionMetadata, ManifestContributions};
pub use registry::{
    ExtCommandRunOutcome, ExtensionHandle, ExtensionHost, ExtensionHostConfig, ExtensionStatus,
    PreparedCommandCall, StagedPlanSlot, DOGFOOD_BUILTINS_MANIFEST_JSON,
};
pub use resolve::{resolve_extension_order, DependencySpec, ResolvableExtension};
