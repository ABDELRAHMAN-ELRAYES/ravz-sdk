//! Headless [`EditorEngine`] orchestration, lifecycle, intent routing, and change subscription.

mod document_ops;
mod intent_dispatch;
pub mod seams;
mod subscribers;
mod transaction_commit;

use crate::commands::capabilities::CapabilitiesCache;
use crate::history::Clock;
use crate::input::rules::InputRuleSet;
use crate::plugins::{DecorationSet, Extension, ExtensionManifest, ExtensionRegistry};
use ravz_doc::kernel::{ChangeSet, Selection, TextPosition};
use ravz_doc::{BlockRegistry, Document, IdGenerator, TextCapability};

use crate::commands::policies::sync_stored_marks_for_selection;
use crate::commands::{Command, CommandRegistry};
use crate::error::EditorError;
use crate::input::composition::CompositionConflictPolicy;
use crate::selection::anchors::AnchorTable;
use crate::selection::{marks_at_position, validate_selection};
use crate::state::ports::{
    CommitSink, GoalColumn, LayoutQuery, NoopTelemetry, TelemetryEvent, TelemetryPort,
};
use crate::state::snapshot::RecentChangeLog;
use crate::state::{EditorConfig, EditorMode, EditorState};

pub use seams::{EditorCheckpoint, PendingCommit, RemoteBatchError, RevertReport};
pub use subscribers::{ChangeSubscriber, DeferredCommandQueue, SubscriberTopics};

/// Headless pure-Rust `std` Editor Engine facade (`Stage 2`).
pub struct EditorEngine<G: IdGenerator, C: Clock> {
    pub(super) state: EditorState,
    pub(super) id_gen: G,
    pub(super) clock: C,
    command_registry: CommandRegistry,
    pub(super) subscribers: Vec<Box<dyn ChangeSubscriber>>,
    pub(super) anchors: AnchorTable,
    pub(super) change_log: RecentChangeLog,
    pub(super) capabilities_cache: CapabilitiesCache,
    pub(super) telemetry: Box<dyn TelemetryPort>,
    pub(super) commit_sink: Option<Box<dyn CommitSink>>,
    pub(super) layout_query: Option<Box<dyn LayoutQuery>>,
    pub(super) goal_column: Option<GoalColumn>,
    pub(super) queued_remote_txs: Vec<ravz_doc::kernel::TransactionPlan>,
    pub(super) pending_commits: Vec<PendingCommit>,
    pub(super) next_tx_id: u64,
    pub(super) input_rules: InputRuleSet,
}

impl<G: IdGenerator + std::fmt::Debug, C: Clock + std::fmt::Debug> std::fmt::Debug
    for EditorEngine<G, C>
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EditorEngine")
            .field("state", &self.state)
            .field("id_gen", &self.id_gen)
            .field("clock", &self.clock)
            .field("subscribers_count", &self.subscribers.len())
            .finish()
    }
}

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    /// Creates an [`EditorEngine`] over an existing validated [`Document`], sealing both the
    /// block and extension registries against post-init schema mutations (`EXT-REG-SEALED`).
    pub fn new(
        doc: Document,
        registry: BlockRegistry,
        id_gen: G,
        clock: C,
        config: EditorConfig,
    ) -> Result<Self, EditorError> {
        doc.validate(&registry)?;
        let mut state = EditorState::new(doc, registry, config);
        state.registry.seal();
        state.extensions.seal();
        Ok(Self::finalize_init(state, id_gen, clock))
    }

    /// Creates an [`EditorEngine`] with Rust-native extensions registered pre-init and seals the
    /// registries immediately afterwards (`EXT-REG-SEALED`).
    pub fn new_with_extensions(
        doc: Document,
        mut registry: BlockRegistry,
        extensions: Vec<Box<dyn Extension>>,
        id_gen: G,
        clock: C,
        config: EditorConfig,
    ) -> Result<Self, EditorError> {
        let mut ext_reg = ExtensionRegistry::new();
        for ext in extensions {
            ext_reg.register(ext, &mut registry)?;
        }
        doc.validate(&registry)?;
        let mut state = EditorState::new(doc, registry, config);
        state.extensions = ext_reg;
        state.registry.seal();
        state.extensions.seal();
        Ok(Self::finalize_init(state, id_gen, clock))
    }

    /// Creates an [`EditorEngine`] from a declarative [`ExtensionManifest`] pre-init and seals
    /// both registries immediately afterwards (`EXT-REG-SEALED`).
    pub fn new_with_manifest(
        doc: Document,
        mut registry: BlockRegistry,
        manifest: &ExtensionManifest,
        id_gen: G,
        clock: C,
        config: EditorConfig,
    ) -> Result<Self, EditorError> {
        let mut ext_reg = ExtensionRegistry::new();
        ext_reg.register_manifest(manifest.clone(), &mut registry)?;
        doc.validate(&registry)?;
        let mut state = EditorState::new(doc, registry, config);
        state.extensions = ext_reg;
        state.registry.seal();
        state.extensions.seal();
        Ok(Self::finalize_init(state, id_gen, clock))
    }

    fn finalize_init(mut state: EditorState, id_gen: G, clock: C) -> Self {
        // Place initial cursor on first text block if present.
        for id in state.doc.traverse_preorder() {
            if let Some(b) = state.doc.block(id) {
                let has_text = match state.registry.get(&b.block_type) {
                    Some(d) => d.text_capability != TextCapability::None,
                    None => false,
                };
                if has_text {
                    let pos = TextPosition::new(id, 0);
                    state.selection = Selection::Collapsed(pos);
                    state.stored_marks = marks_at_position(pos, &state.doc);
                    break;
                }
            }
        }
        let max_anchors = state.config.max_anchors;
        let max_change_log = state.config.max_change_log;
        let enable_rules = state.config.enable_input_rules;
        Self {
            state,
            id_gen,
            clock,
            command_registry: CommandRegistry::with_builtins(),
            subscribers: Vec::new(),
            anchors: AnchorTable::with_limit(max_anchors),
            change_log: RecentChangeLog::new(max_change_log),
            capabilities_cache: CapabilitiesCache::new(),
            telemetry: Box::new(NoopTelemetry),
            commit_sink: None,
            layout_query: None,
            goal_column: None,
            queued_remote_txs: Vec::new(),
            pending_commits: Vec::new(),
            next_tx_id: 1,
            input_rules: InputRuleSet {
                enabled: enable_rules,
            },
        }
    }

    #[must_use]
    pub const fn state(&self) -> &EditorState {
        &self.state
    }

    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.state.doc
    }

    #[must_use]
    pub const fn mode(&self) -> EditorMode {
        self.state.mode
    }

    pub fn set_mode(&mut self, mode: EditorMode) {
        if self.state.mode == mode {
            return;
        }
        let mut comp_cancelled = false;
        if mode != EditorMode::Editable {
            if let Some(comp) = self.state.composition.take() {
                if comp.active {
                    comp_cancelled = true;
                    self.telemetry.emit(&TelemetryEvent::CompositionCancelled {
                        block_id: comp.block_id.as_u128(),
                        reason: "MODE-CHANGED-NON-EDITABLE",
                    });
                }
            }
        }
        self.state.mode = mode;
        self.state.revision = self.state.revision.saturating_add(1);
        let cs = ChangeSet {
            revision: self.state.revision,
            kind: ravz_doc::kernel::TransactionKind::StateOnly,
            origin: ravz_doc::kernel::TransactionOrigin::Api,
            composition_changed: comp_cancelled,
            ..ChangeSet::default()
        };
        self.change_log.record(cs.clone(), true, false);
        self.notify(&cs);
    }

    pub fn decorations_mut(&mut self) -> &mut DecorationSet {
        &mut self.state.decorations
    }

    #[must_use]
    pub const fn command_registry(&self) -> &CommandRegistry {
        &self.command_registry
    }

    pub fn register_extension(&mut self, ext: Box<dyn Extension>) -> Result<(), EditorError> {
        self.state
            .extensions
            .register(ext, &mut self.state.registry)?;
        Ok(())
    }

    pub fn subscribe(&mut self, subscriber: Box<dyn ChangeSubscriber>) {
        self.subscribers.push(subscriber);
    }

    /// Updates the editor [`Selection`], syncing `stored_marks` and notifying selection/mark
    /// subscribers without modifying `Document` or `HistoryStack`.
    pub fn set_selection(&mut self, selection: Selection) -> Result<ChangeSet, EditorError> {
        validate_selection(&selection, &self.state.doc, &self.state.registry)?;
        self.goal_column = None;
        let selection_changed = self.state.selection != selection;
        let next_marks = sync_stored_marks_for_selection(&selection, &self.state.doc);
        let marks_changed = self.state.stored_marks != next_marks;
        self.state.selection = selection;
        self.state.stored_marks = next_marks;

        let cs = ChangeSet {
            revision: self.state.revision,
            kind: ravz_doc::kernel::TransactionKind::StateOnly,
            origin: ravz_doc::kernel::TransactionOrigin::Selection,
            selection_changed,
            active_marks_changed: marks_changed,
            ..ChangeSet::default()
        };
        if cs.selection_changed || cs.active_marks_changed {
            self.change_log.record(cs.clone(), false, false);
            self.notify(&cs);
        }
        Ok(cs)
    }

    #[must_use]
    pub fn can_execute(&self, cmd: &Command) -> bool {
        cmd.can_execute(&self.state)
    }

    /// Enforces `CMP-003` when an external mutating command targets an actively composing block.
    /// Returns `true` if `AutoCancel` should clear `state.composition` upon commit.
    pub(super) fn guard_or_cancel_composition(
        &self,
        target_block: Option<ravz_doc::BlockId>,
    ) -> Result<bool, EditorError> {
        let Some(comp) = self.state.composition.as_ref().filter(|c| c.active) else {
            return Ok(false);
        };
        let conflicts = match target_block {
            None => true,
            Some(b) => b == comp.block_id,
        };
        if !conflicts {
            return Ok(false);
        }
        match self.state.config.composition_conflict_policy {
            CompositionConflictPolicy::RejectWithConflict => {
                Err(EditorError::CompositionActiveConflict {
                    block_id: comp.block_id.as_u128(),
                })
            }
            CompositionConflictPolicy::AutoCancel => Ok(true),
        }
    }
}
