//! Headless [`EditorEngine`] orchestration, lifecycle, intent routing, and change subscription.

mod document_ops;
mod intent_dispatch;
mod subscribers;
mod transaction_commit;

use crate::history::Clock;
use crate::plugins::{DecorationSet, Extension, ExtensionManifest, ExtensionRegistry};
use ravz_doc::kernel::{ChangeSet, Selection, TextPosition};
use ravz_doc::{BlockRegistry, Document, IdGenerator, TextCapability};

use crate::commands::policies::sync_stored_marks_for_selection;
use crate::commands::{Command, CommandRegistry};
use crate::error::EditorError;
use crate::input::composition::CompositionConflictPolicy;
use crate::selection::{marks_at_position, validate_selection};
use crate::state::{EditorConfig, EditorMode, EditorState};

pub use subscribers::{ChangeSubscriber, SubscriberTopics};

/// Headless pure-Rust `std` Editor Engine facade (`Stage 2`).
pub struct EditorEngine<G: IdGenerator, C: Clock> {
    pub(super) state: EditorState,
    pub(super) id_gen: G,
    pub(super) clock: C,
    command_registry: CommandRegistry,
    pub(super) subscribers: Vec<Box<dyn ChangeSubscriber>>,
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
        Self {
            state,
            id_gen,
            clock,
            command_registry: CommandRegistry::with_builtins(),
            subscribers: Vec::new(),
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
        self.state.mode = mode;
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
