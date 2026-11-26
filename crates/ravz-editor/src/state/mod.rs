pub mod ports;
pub mod snapshot;

use crate::history::{HistoryConfig, HistoryStack};
use crate::plugins::{DecorationSet, ExtensionRegistry};
use ravz_doc::kernel::Selection;
use ravz_doc::richtext::MarkSet;
use ravz_doc::{BlockRegistry, Document};

use crate::input::composition::{CompositionConflictPolicy, CompositionState};
use crate::selection::anchors::MAX_ANCHORS;
use crate::state::snapshot::DEFAULT_MAX_CHANGE_LOG;

pub use ports::{
    CommitEntry, CommitSink, FixedWidthFakeLayout, GoalColumn, LayoutQuery, LineEdge,
    NoopTelemetry, TelemetryEvent, TelemetryPort, VerticalDir, VisualDir,
};
pub use snapshot::{ChangeSummary, EditorSnapshot, EditorStateDump, RecentChangeLog};

/// Default cap on queued foreign transactions while IME composition is active (`CMP-QUEUE-OVERFLOW`).
pub const DEFAULT_MAX_QUEUED_REMOTE_TXS: usize = 128;

/// Default cap on unacknowledged local commits tracked for `revert_pending` (`EDT-LIMIT-EXCEEDED`).
pub const DEFAULT_MAX_PENDING_COMMITS: usize = 128;

/// Default cap on deferred subscriber commands per notification round (`EDT-LIMIT-EXCEEDED`).
pub const DEFAULT_MAX_DEFERRED_COMMANDS: usize = 64;

/// Default cap on active transient decorations (`EDT-LIMIT-EXCEEDED`).
pub const DEFAULT_MAX_DECORATIONS: usize = 8_192;

/// Mutability mode of the editor instance (`ReadOnly` rejects edits with `CMD-READ-ONLY`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum EditorMode {
    #[default]
    Editable,
    ReadOnly,
}

/// Configuration for [`EditorState`] and [`crate::EditorEngine`] (all numeric bounds PROVISIONAL).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EditorConfig {
    pub history: HistoryConfig,
    pub composition_conflict_policy: CompositionConflictPolicy,
    pub max_anchors: usize,
    pub max_change_log: usize,
    pub max_queued_remote_txs: usize,
    pub max_pending_commits: usize,
    pub max_deferred_commands: usize,
    pub max_decorations: usize,
    pub enable_input_rules: bool,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            history: HistoryConfig::default(),
            composition_conflict_policy: CompositionConflictPolicy::default(),
            max_anchors: MAX_ANCHORS,
            max_change_log: DEFAULT_MAX_CHANGE_LOG,
            max_queued_remote_txs: DEFAULT_MAX_QUEUED_REMOTE_TXS,
            max_pending_commits: DEFAULT_MAX_PENDING_COMMITS,
            max_deferred_commands: DEFAULT_MAX_DEFERRED_COMMANDS,
            max_decorations: DEFAULT_MAX_DECORATIONS,
            enable_input_rules: false,
        }
    }
}

/// Canonical + transient editing state owned by Pillar 2 (`Stage 2 §3`).
///
/// - Canonical state: `doc` (serialized on export).
/// - Editor state: `selection`, `stored_marks`, `composition`, `decorations`, `history`, `mode`, `revision`.
#[derive(Debug)]
pub struct EditorState {
    pub doc: Document,
    pub registry: BlockRegistry,
    pub selection: Selection,
    pub stored_marks: MarkSet,
    pub composition: Option<CompositionState>,
    pub decorations: DecorationSet,
    pub history: HistoryStack,
    pub extensions: ExtensionRegistry,
    pub mode: EditorMode,
    pub config: EditorConfig,
    pub revision: u64,
}

impl EditorState {
    #[must_use]
    pub fn new(doc: Document, registry: BlockRegistry, config: EditorConfig) -> Self {
        Self {
            doc,
            registry,
            selection: Selection::None,
            stored_marks: MarkSet::new(),
            composition: None,
            decorations: DecorationSet::new(),
            history: HistoryStack::new(config.history),
            extensions: ExtensionRegistry::new(),
            mode: EditorMode::Editable,
            config,
            revision: 0,
        }
    }

    #[must_use]
    pub const fn is_read_only(&self) -> bool {
        matches!(self.mode, EditorMode::ReadOnly)
    }

    #[must_use]
    pub fn has_active_composition(&self) -> bool {
        self.composition.as_ref().is_some_and(|c| c.active)
    }
}
