#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-editor` — Headless pure-Rust `std` editor engine: `state`, block-addressed `selection`,
//! two-phase `commands` and editing policies, `dispatch` (`EditorEngine`), `input` intents and
//! composition, `clipboard` slices, inverse-operation `history`, and `plugins` (extension hooks).

pub mod clipboard;
pub mod commands;
pub mod dispatch;
pub mod error;
pub mod history;
pub mod input;
pub mod plugins;
pub mod selection;
pub mod state;

pub use clipboard::{
    decode_slice_json, encode_slice_json, slice::DocumentSlice, slice::SliceNode,
    slice::MAX_PASTE_BLOCKS, slice::MAX_SLICE_DEPTH, slice_from_plain_text, slice_to_plain_text,
    SLICE_FORMAT_VERSION, SLICE_MIME_TYPE,
};
pub use commands::{
    compute_capabilities_uncached, Capabilities, CapabilitiesCache, Command, CommandRegistry,
};
pub use dispatch::{
    ChangeSubscriber, DeferredCommandQueue, EditorCheckpoint, EditorEngine, PendingCommit,
    RemoteBatchError, RevertReport, SubscriberTopics,
};
pub use error::EditorError;
pub use input::composition::{minimal_common_diff, CompositionConflictPolicy, CompositionState};
pub use input::intents::{DeleteUnit, InputIntent};
pub use input::InputRuleSet;
pub use selection::{
    marks_at_position, normalize_selection_grapheme, ordered_range_endpoints,
    range_has_mark_everywhere, resolve_selection_marks, summarize_selection,
    text_position_from_utf16, text_position_to_utf16, validate_contiguous_block_selection,
    validate_selection, validate_text_position, verify_supplied_step_map, AnchorId, AnchorRecord,
    AnchorTable, Selection, SelectionDirection, SelectionSummary, SnapDirection, TextPosition,
    MAX_ANCHORS,
};
pub use state::{
    ChangeSummary, CommitEntry, CommitSink, EditorConfig, EditorMode, EditorSnapshot, EditorState,
    EditorStateDump, FixedWidthFakeLayout, GoalColumn, LayoutQuery, LineEdge, NoopTelemetry,
    RecentChangeLog, TelemetryEvent, TelemetryPort, VerticalDir, VisualDir,
};
