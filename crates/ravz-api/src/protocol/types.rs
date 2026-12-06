//! Rust protocol data structures matching `contracts/schemas/v1/boundary/*.schema.json`.

use std::collections::BTreeMap;

use ravz_doc::{BlockId, PropertyMap};
use ravz_editor::plugins::{KeyPlatform, KeyStroke};
use ravz_editor::{Command, EditorMode, InputIntent};
use ravz_extension::{ConflictPolicy, PlatformTarget};
use ravz_render::{OffsetUnit, ThemeMode};

use crate::errors::ApiError;
use crate::fault::RequestKindTag;

/// Owned Phase 4 boundary protocol version (`ADR-S06`, `ADR-B10`).
pub const PROTOCOL_VERSION: &str = "1.0";

/// Lockstep v1 SDK version (`§2.4`).
pub const SDK_VERSION: &str = "0.1.0";

/// Build-time contract identity hash verified during `negotiate` (`§6.6`, `BND-015`).
pub const CONTRACT_BUILD_HASH: &str = "ravz-contracts-v1-p4-b100";

/// Boundary resource ceilings (`§6.7`, all numeric defaults PROVISIONAL).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BoundaryLimits {
    pub max_request_bytes: usize,
    pub max_requests_per_batch: usize,
    pub max_payload_depth: usize,
    pub max_pending_events: usize,
    pub max_pending_event_bytes: usize,
    pub max_editors_per_process: usize,
    pub max_identifier_bytes: usize,
    pub max_callback_result_bytes: usize,
}

impl BoundaryLimits {
    pub const HARD_MAX_REQUEST_BYTES: usize = 64 * 1024 * 1024;
    pub const HARD_MAX_REQUESTS_PER_BATCH: usize = 4_096;
    pub const HARD_MAX_PAYLOAD_DEPTH: usize = 128;
    pub const HARD_MAX_PENDING_EVENTS: usize = 16_384;
    pub const HARD_MAX_PENDING_EVENT_BYTES: usize = 64 * 1024 * 1024;
    pub const HARD_MAX_EDITORS_PER_PROCESS: usize = 1_024;
    pub const HARD_MAX_IDENTIFIER_BYTES: usize = 256;
    pub const HARD_MAX_CALLBACK_RESULT_BYTES: usize = 256 * 1024;

    pub fn validate(&self) -> Result<(), ApiError> {
        if self.max_request_bytes < 1024 || self.max_request_bytes > Self::HARD_MAX_REQUEST_BYTES {
            return Err(ApiError::limit_exceeded(
                "maxRequestBytes",
                Self::HARD_MAX_REQUEST_BYTES,
                self.max_request_bytes,
            ));
        }
        if self.max_requests_per_batch == 0
            || self.max_requests_per_batch > Self::HARD_MAX_REQUESTS_PER_BATCH
        {
            return Err(ApiError::limit_exceeded(
                "maxRequestsPerBatch",
                Self::HARD_MAX_REQUESTS_PER_BATCH,
                self.max_requests_per_batch,
            ));
        }
        if self.max_payload_depth < 4 || self.max_payload_depth > Self::HARD_MAX_PAYLOAD_DEPTH {
            return Err(ApiError::limit_exceeded(
                "maxPayloadDepth",
                Self::HARD_MAX_PAYLOAD_DEPTH,
                self.max_payload_depth,
            ));
        }
        if self.max_pending_events == 0 || self.max_pending_events > Self::HARD_MAX_PENDING_EVENTS {
            return Err(ApiError::limit_exceeded(
                "maxPendingEvents",
                Self::HARD_MAX_PENDING_EVENTS,
                self.max_pending_events,
            ));
        }
        if self.max_pending_event_bytes < 1024
            || self.max_pending_event_bytes > Self::HARD_MAX_PENDING_EVENT_BYTES
        {
            return Err(ApiError::limit_exceeded(
                "maxPendingEventBytes",
                Self::HARD_MAX_PENDING_EVENT_BYTES,
                self.max_pending_event_bytes,
            ));
        }
        if self.max_editors_per_process == 0
            || self.max_editors_per_process > Self::HARD_MAX_EDITORS_PER_PROCESS
        {
            return Err(ApiError::limit_exceeded(
                "maxEditorsPerProcess",
                Self::HARD_MAX_EDITORS_PER_PROCESS,
                self.max_editors_per_process,
            ));
        }
        if self.max_identifier_bytes < 16
            || self.max_identifier_bytes > Self::HARD_MAX_IDENTIFIER_BYTES
        {
            return Err(ApiError::limit_exceeded(
                "maxIdentifierBytes",
                Self::HARD_MAX_IDENTIFIER_BYTES,
                self.max_identifier_bytes,
            ));
        }
        if self.max_callback_result_bytes < 256
            || self.max_callback_result_bytes > Self::HARD_MAX_CALLBACK_RESULT_BYTES
        {
            return Err(ApiError::limit_exceeded(
                "maxCallbackResultBytes",
                Self::HARD_MAX_CALLBACK_RESULT_BYTES,
                self.max_callback_result_bytes,
            ));
        }
        Ok(())
    }
}

impl Default for BoundaryLimits {
    fn default() -> Self {
        Self {
            max_request_bytes: 32 * 1024 * 1024,
            max_requests_per_batch: 1_024,
            max_payload_depth: 64,
            max_pending_events: 4_096,
            max_pending_event_bytes: 16 * 1024 * 1024,
            max_editors_per_process: 256,
            max_identifier_bytes: 128,
            max_callback_result_bytes: 64 * 1024,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HostPlatform {
    Rust,
    Wasm,
    Ios,
    Android,
    ReactNative,
    Flutter,
    CAbi,
}

impl HostPlatform {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Wasm => "wasm",
            Self::Ios => "ios",
            Self::Android => "android",
            Self::ReactNative => "react-native",
            Self::Flutter => "flutter",
            Self::CAbi => "c-abi",
        }
    }

    pub fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "rust" => Ok(Self::Rust),
            "wasm" => Ok(Self::Wasm),
            "ios" => Ok(Self::Ios),
            "android" => Ok(Self::Android),
            "react-native" => Ok(Self::ReactNative),
            "flutter" => Ok(Self::Flutter),
            "c-abi" => Ok(Self::CAbi),
            _ => Err(ApiError::invalid_arg(format!("unknown hostPlatform '{s}'"))),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HostHello {
    pub supported_protocols: Vec<String>,
    pub contract_build_hash: String,
    pub host_platform: HostPlatform,
    pub requested_capabilities: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CoreHello {
    pub selected_protocol: String,
    pub contract_build_hash: String,
    pub sdk_version: String,
    pub capabilities: Vec<String>,
    pub limits: BoundaryLimits,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum LoadModeWire {
    #[default]
    Strict,
    Recover,
}

impl LoadModeWire {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Recover => "recover",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum WireUnit {
    #[default]
    Canonical,
    Utf8,
    Utf16,
    Scalar,
}

impl WireUnit {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Canonical => "canonical",
            Self::Utf8 => "utf8",
            Self::Utf16 => "utf16",
            Self::Scalar => "scalar",
        }
    }

    pub fn parse(s: &str) -> Result<Self, ApiError> {
        match s {
            "canonical" => Ok(Self::Canonical),
            "utf8" => Ok(Self::Utf8),
            "utf16" => Ok(Self::Utf16),
            "scalar" => Ok(Self::Scalar),
            _ => Err(ApiError::invalid_arg(format!("unknown offset unit '{s}'"))),
        }
    }

    #[must_use]
    pub const fn to_render_unit(self) -> OffsetUnit {
        match self {
            Self::Canonical | Self::Utf8 => OffsetUnit::Utf8,
            Self::Utf16 => OffsetUnit::Utf16,
            Self::Scalar => OffsetUnit::Scalar,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WireOffset {
    pub unit: WireUnit,
    pub value: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WirePosition {
    pub block_id: BlockId,
    pub offset: WireOffset,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum WireSelection {
    None,
    Collapsed(WirePosition),
    Range {
        anchor: WirePosition,
        focus: WirePosition,
    },
    Blocks(Vec<BlockId>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CreateConfig {
    pub protocol: String,
    pub document_json: Option<String>,
    pub document_bytes: Option<Vec<u8>>,
    pub load_mode: LoadModeWire,
    pub offset_unit: WireUnit,
    pub theme_mode: ThemeMode,
    pub editor_mode: EditorMode,
    pub seed: Option<u64>,
    pub initial_clock_ms: Option<u64>,
    pub enable_input_rules: bool,
    pub limits_override: Option<BoundaryLimits>,
    pub extensions: Vec<String>,
    pub conflict_policy: ConflictPolicy,
    pub extension_platform: PlatformTarget,
    pub include_builtin_dogfood: bool,
    pub preserve_unknown_blocks: bool,
}

impl Default for CreateConfig {
    fn default() -> Self {
        Self {
            protocol: PROTOCOL_VERSION.to_owned(),
            document_json: None,
            document_bytes: None,
            load_mode: LoadModeWire::Strict,
            offset_unit: WireUnit::Utf16,
            theme_mode: ThemeMode::Light,
            editor_mode: EditorMode::Editable,
            seed: None,
            initial_clock_ms: None,
            enable_input_rules: false,
            limits_override: None,
            extensions: Vec::new(),
            conflict_policy: ConflictPolicy::Strict,
            extension_platform: PlatformTarget::Web,
            include_builtin_dogfood: false,
            preserve_unknown_blocks: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum BatchFailurePolicy {
    Continue,
    #[default]
    Stop,
}

impl BatchFailurePolicy {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::Stop => "stop",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct HostInfoWire {
    pub timestamp_ms: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FaultTargetWire {
    PanicInRequest,
    PanicMidRenderUpdate,
    ForceInternalError,
    TriggerHostCallbackCheck,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ProtocolRequest {
    LoadDocument {
        document_json: String,
        mode: LoadModeWire,
        cancel_token: Option<String>,
    },
    ReplaceDocument {
        document_json: String,
        mode: LoadModeWire,
        cancel_token: Option<String>,
    },
    ExportDocument {
        include_fingerprint: bool,
        cancel_token: Option<String>,
    },
    Command {
        command: Command,
    },
    Intent {
        intent: InputIntent,
        /// Optional explicit unit-tagged replace/composition override converted at facade entry.
        unit_override: Option<(WirePosition, Option<WireOffset>)>,
    },
    SetSelection {
        selection: WireSelection,
        normalize_grapheme: bool,
    },
    Group {
        requests: Vec<ProtocolRequest>,
    },
    QueryCapabilities {
        commands: Vec<String>,
    },
    QueryState {
        slices: Vec<String>,
    },
    QuerySnapshot,
    SetMode {
        mode: EditorMode,
    },
    SetHostInfo {
        timestamp_ms: u64,
    },
    Cancel {
        token_id: String,
    },
    FaultInject {
        target: FaultTargetWire,
    },
    MoveCaretLayout {
        direction: String,
    },
    RegisterExtension {
        manifest_json: String,
        activate: bool,
    },
    ActivateExtension {
        extension_id: String,
    },
    DeactivateExtension {
        extension_id: String,
    },
    DisposeExtension {
        extension_id: String,
    },
    ReenableExtension {
        extension_id: String,
    },
    ExecuteExtensionCommand {
        command_id: String,
        args: PropertyMap,
    },
    QueryExtensions,
    QueryUiItems,
    ResolveKeymap {
        strokes: Vec<KeyStroke>,
        platform: KeyPlatform,
    },
}

impl ProtocolRequest {
    #[must_use]
    pub const fn kind_tag(&self) -> RequestKindTag {
        match self {
            Self::LoadDocument { .. } => RequestKindTag::LoadDocument,
            Self::ReplaceDocument { .. } => RequestKindTag::ReplaceDocument,
            Self::ExportDocument { .. } => RequestKindTag::ExportDocument,
            Self::Command { .. }
            | Self::MoveCaretLayout { .. }
            | Self::RegisterExtension { .. }
            | Self::ActivateExtension { .. }
            | Self::DeactivateExtension { .. }
            | Self::DisposeExtension { .. }
            | Self::ReenableExtension { .. }
            | Self::ExecuteExtensionCommand { .. } => RequestKindTag::Command,
            Self::Intent { .. } => RequestKindTag::Intent,
            Self::SetSelection { .. } => RequestKindTag::SetSelection,
            Self::Group { .. } => RequestKindTag::Group,
            Self::QueryCapabilities { .. } | Self::QueryUiItems | Self::ResolveKeymap { .. } => {
                RequestKindTag::QueryCapabilities
            }
            Self::QueryState { .. } | Self::QueryExtensions => RequestKindTag::QueryState,
            Self::QuerySnapshot => RequestKindTag::QuerySnapshot,
            Self::SetMode { .. } => RequestKindTag::SetMode,
            Self::SetHostInfo { .. } => RequestKindTag::SetHostInfo,
            Self::Cancel { .. } => RequestKindTag::Cancel,
            Self::FaultInject { .. } => RequestKindTag::FaultInject,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BatchEnvelope {
    pub protocol: String,
    pub batch_id: String,
    pub on_error: BatchFailurePolicy,
    pub host_info: Option<HostInfoWire>,
    pub requests: Vec<ProtocolRequest>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RequestResult {
    Ok { data_json: String },
    NotApplicable { reason: String },
    Rejected { error: ApiError },
    Error { error: ApiError },
    Skipped,
}

impl RequestResult {
    #[must_use]
    pub const fn is_failure(&self) -> bool {
        matches!(self, Self::Rejected { .. } | Self::Error { .. })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoundaryEventKind {
    Snapshot,
    Patch,
    SliceUpdate,
    ResyncRequired,
}

impl BoundaryEventKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Snapshot => "snapshot",
            Self::Patch => "patch",
            Self::SliceUpdate => "slice_update",
            Self::ResyncRequired => "resync_required",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BoundaryEvent {
    pub epoch: u64,
    pub seq: u64,
    pub revision: u64,
    pub kind: BoundaryEventKind,
    pub payload_json: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct SliceFlags {
    pub selection: bool,
    pub mode: bool,
    pub capabilities: bool,
    pub metadata: bool,
    pub composition: bool,
    pub history: bool,
}

impl SliceFlags {
    #[must_use]
    pub const fn all_true() -> Self {
        Self {
            selection: true,
            mode: true,
            capabilities: true,
            metadata: true,
            composition: true,
            history: true,
        }
    }

    #[must_use]
    pub const fn any(self) -> bool {
        self.selection
            || self.mode
            || self.capabilities
            || self.metadata
            || self.composition
            || self.history
    }

    pub fn merge_assign(&mut self, other: Self) {
        self.selection |= other.selection;
        self.mode |= other.mode;
        self.capabilities |= other.capabilities;
        self.metadata |= other.metadata;
        self.composition |= other.composition;
        self.history |= other.history;
    }
}

#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct StateSlices {
    pub selection_json: Option<String>,
    pub mode: Option<EditorMode>,
    pub capabilities_json: Option<String>,
    pub metadata_props: Option<PropertyMap>,
    pub composition_json: Option<String>,
    pub history_json: Option<String>,
    pub extra_fields: BTreeMap<String, String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BatchResult {
    pub protocol: String,
    pub batch_id: String,
    pub replayed: bool,
    pub envelope_error: Option<ApiError>,
    pub results: Vec<RequestResult>,
    pub events: Vec<BoundaryEvent>,
    pub slices: StateSlices,
    pub slice_flags: SliceFlags,
}
