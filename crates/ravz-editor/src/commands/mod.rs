//! High-level platform-neutral editor [`Command`]s and [`CommandRegistry`].

pub mod capabilities;
mod planner;
pub mod policies;

pub use capabilities::{compute_capabilities_uncached, Capabilities, CapabilitiesCache};

use std::collections::BTreeSet;

use ravz_doc::kernel::Selection;
use ravz_doc::richtext::{InlineAttrs, Mark, MarkKind, RichText};
use ravz_doc::{BlockId, BlockTypeId, ChildConversionPolicy, IdGenerator, ParentId, PropertyMap};

use crate::commands::policies::PlannedAction;
use crate::error::EditorError;
use crate::state::EditorState;

/// High-level platform-neutral user intentions (`Stage 2 §4`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    InsertText {
        text: String,
    },
    DeleteBackward,
    DeleteForward,
    ToggleMark {
        mark: MarkKind,
    },
    ApplyMark {
        mark: Mark,
    },
    RemoveMark {
        mark: MarkKind,
    },
    ApplyLink {
        href: String,
        title: Option<String>,
    },
    RemoveLink,
    InsertBlockBefore {
        target_block_id: Option<BlockId>,
        block_type: BlockTypeId,
        properties: Option<PropertyMap>,
    },
    InsertBlockAfter {
        block_type: BlockTypeId,
        properties: Option<PropertyMap>,
    },
    InsertBlockAfterTarget {
        target_block_id: BlockId,
        block_type: BlockTypeId,
        properties: Option<PropertyMap>,
    },
    InsertChildBlock {
        parent_block_id: BlockId,
        block_type: BlockTypeId,
        properties: Option<PropertyMap>,
    },
    DeleteSelectionOrBlock,
    DeleteBlocks {
        block_ids: Vec<BlockId>,
    },
    DuplicateBlocks {
        block_ids: Vec<BlockId>,
    },
    SplitBlockAtSelection,
    MergeWithPreviousBlock,
    MoveBlock {
        block_id: BlockId,
        new_parent: ParentId,
        after_sibling: Option<BlockId>,
    },
    MoveBlocks {
        block_ids: Vec<BlockId>,
        new_parent: ParentId,
        after_sibling: Option<BlockId>,
    },
    MoveBlockUp {
        block_id: BlockId,
    },
    MoveBlockDown {
        block_id: BlockId,
    },
    ChangeBlockType {
        block_id: BlockId,
        new_type: BlockTypeId,
        new_properties: Option<PropertyMap>,
        child_policy: ChildConversionPolicy,
    },
    TransformBlocks {
        block_ids: Vec<BlockId>,
        new_type: BlockTypeId,
        new_properties: Option<PropertyMap>,
        child_policy: ChildConversionPolicy,
    },
    ReplaceBlock {
        block_id: BlockId,
        block_type: BlockTypeId,
        properties: Option<PropertyMap>,
        content: Option<RichText>,
    },
    ExecuteSlashCommand {
        block_id: BlockId,
        slash_start_utf16: usize,
        slash_end_utf16: usize,
        block_type: Option<BlockTypeId>,
        properties: Option<PropertyMap>,
        custom_command: Option<String>,
        custom_args: PropertyMap,
    },
    IndentBlock {
        block_id: BlockId,
    },
    OutdentBlock {
        block_id: BlockId,
    },
    ToggleTodo {
        block_id: BlockId,
    },
    ToggleCollapse {
        block_id: BlockId,
    },
    InsertInlineNode {
        kind: String,
        attrs: InlineAttrs,
    },
    UpdateBlockProperties {
        block_id: BlockId,
        patch: PropertyMap,
    },
    UpdateBlockContent {
        block_id: BlockId,
        content: RichText,
    },
    UpdateDocumentMetadata {
        patch: PropertyMap,
    },
    Undo,
    Redo,
    Custom {
        name: String,
        args: PropertyMap,
    },
}

impl Command {
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::InsertText { .. } => "InsertText",
            Self::DeleteBackward => "DeleteBackward",
            Self::DeleteForward => "DeleteForward",
            Self::ToggleMark { .. } => "ToggleMark",
            Self::ApplyMark { .. } => "ApplyMark",
            Self::RemoveMark { .. } => "RemoveMark",
            Self::ApplyLink { .. } => "ApplyLink",
            Self::RemoveLink => "RemoveLink",
            Self::InsertBlockBefore { .. } => "InsertBlockBefore",
            Self::InsertBlockAfter { .. } => "InsertBlockAfter",
            Self::InsertBlockAfterTarget { .. } => "InsertBlockAfterTarget",
            Self::InsertChildBlock { .. } => "InsertChildBlock",
            Self::DeleteSelectionOrBlock => "DeleteSelectionOrBlock",
            Self::DeleteBlocks { .. } => "DeleteBlocks",
            Self::DuplicateBlocks { .. } => "DuplicateBlocks",
            Self::SplitBlockAtSelection => "SplitBlockAtSelection",
            Self::MergeWithPreviousBlock => "MergeWithPreviousBlock",
            Self::MoveBlock { .. } => "MoveBlock",
            Self::MoveBlocks { .. } => "MoveBlocks",
            Self::MoveBlockUp { .. } => "MoveBlockUp",
            Self::MoveBlockDown { .. } => "MoveBlockDown",
            Self::ChangeBlockType { .. } => "ChangeBlockType",
            Self::TransformBlocks { .. } => "TransformBlocks",
            Self::ReplaceBlock { .. } => "ReplaceBlock",
            Self::ExecuteSlashCommand { .. } => "ExecuteSlashCommand",
            Self::IndentBlock { .. } => "IndentBlock",
            Self::OutdentBlock { .. } => "OutdentBlock",
            Self::ToggleTodo { .. } => "ToggleTodo",
            Self::ToggleCollapse { .. } => "ToggleCollapse",
            Self::InsertInlineNode { .. } => "InsertInlineNode",
            Self::UpdateBlockProperties { .. } => "UpdateBlockProperties",
            Self::UpdateBlockContent { .. } => "UpdateBlockContent",
            Self::UpdateDocumentMetadata { .. } => "UpdateDocumentMetadata",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::Custom { name, .. } => name.as_str(),
        }
    }

    #[must_use]
    pub const fn is_mutating(&self) -> bool {
        true
    }

    /// Two-phase Phase 1: Returns `true` if this command can execute in `state`.
    #[must_use]
    pub fn can_execute(&self, state: &EditorState) -> bool {
        if state.is_read_only() && self.is_mutating() {
            return false;
        }
        match self {
            Self::Undo => state.history.can_undo(),
            Self::Redo => state.history.can_redo(),
            Self::Custom { name, .. } => state
                .extensions
                .can_execute_custom_command(name, &state.doc, &state.selection)
                .unwrap_or(false),
            _ => {
                let mut probe_ids = planner::ProbeIdGen::new();
                planner::plan_command_inner(self, state, &mut probe_ids).is_ok()
            }
        }
    }

    /// Two-phase Phase 2: Validates preconditions and plans an atomic [`PlannedAction`].
    pub fn plan(
        &self,
        state: &EditorState,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<PlannedAction, EditorError> {
        if state.is_read_only() && self.is_mutating() {
            return Err(EditorError::ReadOnly);
        }
        planner::plan_command_inner(self, state, id_gen)
    }

    /// Returns the target block ID if this command addresses a single explicit block.
    #[must_use]
    pub fn target_block_hint(&self, selection: &Selection) -> Option<BlockId> {
        match self {
            Self::MoveBlock { block_id, .. }
            | Self::MoveBlockUp { block_id }
            | Self::MoveBlockDown { block_id }
            | Self::ChangeBlockType { block_id, .. }
            | Self::ReplaceBlock { block_id, .. }
            | Self::ExecuteSlashCommand { block_id, .. }
            | Self::IndentBlock { block_id }
            | Self::OutdentBlock { block_id }
            | Self::ToggleTodo { block_id }
            | Self::ToggleCollapse { block_id }
            | Self::UpdateBlockProperties { block_id, .. }
            | Self::UpdateBlockContent { block_id, .. } => Some(*block_id),
            Self::InsertChildBlock {
                parent_block_id, ..
            } => Some(*parent_block_id),
            Self::InsertBlockBefore {
                target_block_id: Some(bid),
                ..
            } => Some(*bid),
            Self::InsertBlockAfterTarget {
                target_block_id, ..
            } => Some(*target_block_id),
            _ => selection.focus_text_position().map(|p| p.block_id),
        }
    }
}

/// Registry listing available built-in and extension-registered command names.
#[derive(Clone, Debug)]
pub struct CommandRegistry {
    builtins: BTreeSet<String>,
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl CommandRegistry {
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut builtins = BTreeSet::new();
        for name in [
            "InsertText",
            "DeleteBackward",
            "DeleteForward",
            "ToggleMark",
            "ApplyMark",
            "RemoveMark",
            "ApplyLink",
            "RemoveLink",
            "InsertBlockBefore",
            "InsertBlockAfter",
            "InsertBlockAfterTarget",
            "InsertChildBlock",
            "DeleteSelectionOrBlock",
            "DeleteBlocks",
            "DuplicateBlocks",
            "SplitBlockAtSelection",
            "MergeWithPreviousBlock",
            "MoveBlock",
            "MoveBlocks",
            "MoveBlockUp",
            "MoveBlockDown",
            "ChangeBlockType",
            "TransformBlocks",
            "ReplaceBlock",
            "ExecuteSlashCommand",
            "IndentBlock",
            "OutdentBlock",
            "ToggleTodo",
            "ToggleCollapse",
            "InsertInlineNode",
            "UpdateBlockProperties",
            "UpdateBlockContent",
            "UpdateDocumentMetadata",
            "Undo",
            "Redo",
        ] {
            builtins.insert(name.to_owned());
        }
        Self { builtins }
    }

    #[must_use]
    pub fn is_known(&self, name: &str, state: &EditorState) -> bool {
        self.builtins.contains(name) || state.extensions.has_custom_command(name)
    }

    #[must_use]
    pub fn list_all(&self, state: &EditorState) -> Vec<String> {
        let mut all: BTreeSet<String> = self.builtins.clone();
        all.extend(state.extensions.custom_command_names());
        all.into_iter().collect()
    }
}
