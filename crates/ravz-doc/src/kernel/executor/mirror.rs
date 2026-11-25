use crate::kernel::changeset::ChangeSetBuilder;
use crate::kernel::error::TransactionError;
use crate::ops::operation::{ExecutedOp, Operation};

pub(super) fn apply_one_to_builder_mirror(
    _op: &Operation,
    cs_builder: &mut ChangeSetBuilder,
    executed_ops: &[ExecutedOp],
) -> Result<(), TransactionError> {
    if let Some(last) = executed_ops.last() {
        match &last.forward {
            Operation::InsertBlock { .. } => {
                if let Operation::DeleteBlock { id, .. } = last.inverse {
                    cs_builder.record_inserted(id);
                }
            }
            Operation::InsertPositionedBlock { block, .. } => {
                cs_builder.record_inserted(block.id);
            }
            Operation::DeleteBlock { id, .. } => {
                cs_builder.record_deleted(*id);
            }
            Operation::MoveBlock { id, .. } | Operation::SetBlockPlacement { id, .. } => {
                cs_builder.record_moved(*id);
            }
            Operation::UpdateProperties { id, .. }
            | Operation::ReplaceProperties { id, .. }
            | Operation::ChangeBlockType { id, .. }
            | Operation::InsertText { block_id: id, .. }
            | Operation::InsertRichSlice { block_id: id, .. }
            | Operation::DeleteText { block_id: id, .. }
            | Operation::ReplaceRichRange { block_id: id, .. }
            | Operation::ApplyMark { block_id: id, .. }
            | Operation::RemoveMark { block_id: id, .. }
            | Operation::InsertInlineNode { block_id: id, .. } => {
                cs_builder.record_updated(*id);
            }
            Operation::SplitBlock {
                block_id,
                new_block_id,
                ..
            } => {
                cs_builder.record_updated(*block_id);
                cs_builder.record_inserted(*new_block_id);
            }
            Operation::MergeBlocks {
                target_id,
                source_id,
            } => {
                cs_builder.record_updated(*target_id);
                cs_builder.record_deleted(*source_id);
            }
            Operation::RestoreSubtree { subtree } => {
                for b in &subtree.blocks {
                    cs_builder.record_inserted(b.id);
                }
            }
            Operation::RestoreBlockState {
                block,
                restored_children,
                ..
            } => {
                cs_builder.record_updated(block.id);
                for ch in restored_children {
                    cs_builder.record_inserted(ch.id);
                }
            }
            Operation::UpdateDocumentMetadata { .. }
            | Operation::ReplaceDocumentMetadata { .. } => {
                cs_builder.record_metadata_changed();
            }
        }
    }
    Ok(())
}
