use crate::richtext::{InlineSegment, Mark, MarkKind, MarkSet, RichText};
use crate::{
    Block, BlockId, BlockTypeId, ChildConversionPolicy, DeletePolicy, NewBlock, ParentId,
    PositionKey, PropertyMap,
};

use crate::kernel::changeset::{TransactionKind, TransactionOrigin};
use crate::kernel::selection::Selection;

/// Maximum permitted operations (primary + extension-normalized) inside one transaction (`TX-003`).
pub const MAX_OPS_PER_TX: usize = 4_096;

/// Captured pre-deletion subtree state enabling exact lossless undo (`DeleteBlock` inverse).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeletedSubtree {
    /// Deleted blocks in pre-order (root-most first so restoration restores parents before children).
    pub blocks: Vec<Block>,
    /// Children reparented during `DeletePolicy::ReparentChildren` with their prior `(id, parent, position)`.
    pub reparented_children: Vec<(BlockId, ParentId, PositionKey)>,
}

/// Hint attached to a [`TransactionPlan`] for deterministic history coalescing.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum CoalesceHint {
    #[default]
    None,
    Typing {
        block_id: BlockId,
        /// Byte offset immediately after the newly inserted text.
        end_offset: usize,
    },
    DeletingBackward {
        block_id: BlockId,
        /// Byte offset immediately after the backward deletion (where cursor now sits).
        start_offset: usize,
    },
}

/// Atomic, schema-checked mutation against canonical [`crate::Document`] state.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Operation {
    InsertBlock {
        parent: ParentId,
        after_sibling: Option<BlockId>,
        block: NewBlock,
    },
    /// Inserts an already-positioned block (used by exact undo/redo restoration).
    InsertPositionedBlock {
        block: Block,
        unretire_if_deleted: bool,
    },
    /// Restores a previously deleted subtree (or reparents lifted children back under restored parent).
    RestoreSubtree {
        subtree: DeletedSubtree,
    },
    DeleteBlock {
        id: BlockId,
        policy: DeletePolicy,
    },
    MoveBlock {
        id: BlockId,
        new_parent: ParentId,
        after_sibling: Option<BlockId>,
    },
    /// Moves `id` to an exact `(parent, position)` placement (exact inverse of `MoveBlock`).
    SetBlockPlacement {
        id: BlockId,
        parent: ParentId,
        position: PositionKey,
    },
    SplitBlock {
        block_id: BlockId,
        offset: usize,
        new_block_id: BlockId,
        new_block_type: BlockTypeId,
        new_properties: Option<PropertyMap>,
        unretire_if_deleted: bool,
    },
    MergeBlocks {
        target_id: BlockId,
        source_id: BlockId,
    },
    ChangeBlockType {
        id: BlockId,
        new_type: BlockTypeId,
        new_properties: Option<PropertyMap>,
        child_policy: ChildConversionPolicy,
    },
    /// Restores full pre-mutation block state + affected children (exact inverse of `ChangeBlockType` / `MergeBlocks`).
    RestoreBlockState {
        block: Block,
        restored_children: Vec<Block>,
        reparented_children: Vec<(BlockId, ParentId, PositionKey)>,
    },
    UpdateProperties {
        id: BlockId,
        patch: PropertyMap,
    },
    ReplaceProperties {
        id: BlockId,
        properties: PropertyMap,
    },
    UpdateDocumentMetadata {
        patch: PropertyMap,
    },
    ReplaceDocumentMetadata {
        attributes: PropertyMap,
    },
    InsertText {
        block_id: BlockId,
        offset: usize,
        text: String,
        marks: MarkSet,
    },
    InsertRichSlice {
        block_id: BlockId,
        offset: usize,
        slice: RichText,
    },
    DeleteText {
        block_id: BlockId,
        start: usize,
        end: usize,
    },
    /// Replaces `[start..end]` with an exact `RichText` slice (lossless inverse of `ApplyMark`/`RemoveMark`).
    ReplaceRichRange {
        block_id: BlockId,
        start: usize,
        end: usize,
        replacement: RichText,
    },
    ApplyMark {
        block_id: BlockId,
        start: usize,
        end: usize,
        mark: Mark,
    },
    RemoveMark {
        block_id: BlockId,
        start: usize,
        end: usize,
        mark_kind: MarkKind,
    },
    InsertInlineNode {
        block_id: BlockId,
        offset: usize,
        segment: InlineSegment,
    },
}

impl Operation {
    /// Approximate memory footprint in bytes for bounded history eviction (`HIS-003`).
    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        64 + match self {
            Self::InsertText { text, .. } => text.len(),
            Self::InsertRichSlice { slice, .. }
            | Self::ReplaceRichRange {
                replacement: slice, ..
            } => slice.len_utf8() + slice.segments().len() * 32,
            Self::InsertBlock { block, .. } => block.content.len_utf8() + 64,
            Self::InsertPositionedBlock { block, .. } => block.content.len_utf8() + 96,
            Self::RestoreSubtree { subtree } => {
                subtree
                    .blocks
                    .iter()
                    .map(|b| b.content.len_utf8() + 96)
                    .sum::<usize>()
                    + subtree.reparented_children.len() * 48
            }
            Self::RestoreBlockState {
                block,
                restored_children,
                reparented_children,
            } => {
                block.content.len_utf8()
                    + 96
                    + restored_children
                        .iter()
                        .map(|b| b.content.len_utf8() + 96)
                        .sum::<usize>()
                    + reparented_children.len() * 48
            }
            _ => 32,
        }
    }
}

/// Forward operation paired with its captured lossless inverse operation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExecutedOp {
    pub forward: Operation,
    pub inverse: Operation,
}

impl ExecutedOp {
    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        self.forward.approx_bytes() + self.inverse.approx_bytes()
    }
}

/// Atomic batch of planned operations plus selection & history metadata.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransactionPlan {
    pub ops: Vec<Operation>,
    pub kind: TransactionKind,
    pub origin: TransactionOrigin,
    pub selection_after: Option<Selection>,
    pub add_to_history: bool,
    pub force_new_history_group: bool,
    pub coalesce_hint: CoalesceHint,
}

impl TransactionPlan {
    #[must_use]
    pub fn new(ops: Vec<Operation>) -> Self {
        let kind = infer_transaction_kind(&ops);
        Self {
            ops,
            kind,
            origin: TransactionOrigin::Command,
            selection_after: None,
            add_to_history: true,
            force_new_history_group: false,
            coalesce_hint: CoalesceHint::None,
        }
    }

    #[must_use]
    pub const fn with_kind(mut self, kind: TransactionKind) -> Self {
        self.kind = kind;
        self
    }

    #[must_use]
    pub const fn with_origin(mut self, origin: TransactionOrigin) -> Self {
        self.origin = origin;
        self
    }

    #[must_use]
    pub fn with_selection(mut self, selection: Selection) -> Self {
        self.selection_after = Some(selection);
        self
    }

    #[must_use]
    pub const fn with_history(mut self, add_to_history: bool) -> Self {
        self.add_to_history = add_to_history;
        self
    }

    #[must_use]
    pub const fn force_new_group(mut self) -> Self {
        self.force_new_history_group = true;
        self
    }

    #[must_use]
    pub const fn with_coalesce_hint(mut self, hint: CoalesceHint) -> Self {
        self.coalesce_hint = hint;
        self
    }
}

fn infer_transaction_kind(ops: &[Operation]) -> TransactionKind {
    let Some(first) = ops.first() else {
        return TransactionKind::StateOnly;
    };
    match first {
        Operation::InsertText { .. }
        | Operation::InsertRichSlice { .. }
        | Operation::InsertInlineNode { .. } => TransactionKind::TextInsert,
        Operation::DeleteText { .. } | Operation::ReplaceRichRange { .. } => {
            if ops
                .iter()
                .any(|o| matches!(o, Operation::InsertText { .. }))
            {
                TransactionKind::TextInsert
            } else {
                TransactionKind::TextDelete
            }
        }
        Operation::ApplyMark { .. } | Operation::RemoveMark { .. } => TransactionKind::Formatting,
        Operation::InsertBlock { .. }
        | Operation::InsertPositionedBlock { .. }
        | Operation::RestoreSubtree { .. }
        | Operation::SplitBlock { .. } => TransactionKind::BlockInsert,
        Operation::DeleteBlock { .. } | Operation::MergeBlocks { .. } => {
            TransactionKind::BlockDelete
        }
        Operation::MoveBlock { .. } | Operation::SetBlockPlacement { .. } => {
            TransactionKind::BlockMove
        }
        Operation::ChangeBlockType { .. } | Operation::RestoreBlockState { .. } => {
            TransactionKind::BlockTransform
        }
        Operation::UpdateProperties { .. } | Operation::ReplaceProperties { .. } => {
            TransactionKind::PropertyUpdate
        }
        Operation::UpdateDocumentMetadata { .. } | Operation::ReplaceDocumentMetadata { .. } => {
            TransactionKind::MetadataUpdate
        }
    }
}
