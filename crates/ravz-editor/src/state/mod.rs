use crate::history::{HistoryConfig, HistoryStack};
use crate::plugins::{DecorationSet, ExtensionRegistry};
use ravz_doc::kernel::Selection;
use ravz_doc::richtext::MarkSet;
use ravz_doc::{BlockRegistry, Document};

use crate::input::composition::{CompositionConflictPolicy, CompositionState};

/// Mutability mode of the editor instance (`ReadOnly` rejects edits with `CMD-READ-ONLY`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum EditorMode {
    #[default]
    Editable,
    ReadOnly,
}

/// Configuration for [`EditorState`] and [`crate::EditorEngine`].
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct EditorConfig {
    pub history: HistoryConfig,
    pub composition_conflict_policy: CompositionConflictPolicy,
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
