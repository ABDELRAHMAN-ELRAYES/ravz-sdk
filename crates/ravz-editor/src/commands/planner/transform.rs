use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionKind, TransactionPlan};
use ravz_doc::{
    BlockId, BlockTypeId, ChildConversionPolicy, DocumentError, ParentId, PropertyMap,
    TextCapability,
};

use crate::commands::policies::PlannedAction;
use crate::error::EditorError;
use crate::state::EditorState;

pub(super) fn plan_transform_blocks_inner(
    state: &EditorState,
    block_ids: &[BlockId],
    new_type: &BlockTypeId,
    new_properties: Option<&PropertyMap>,
    child_policy: ChildConversionPolicy,
) -> Result<PlannedAction, EditorError> {
    if block_ids.is_empty() {
        return Err(EditorError::CannotExecute {
            command: "TransformBlocks",
            reason: "block_ids must not be empty",
        });
    }
    let new_def = state
        .registry
        .get(new_type)
        .ok_or_else(|| DocumentError::UnknownBlockType {
            type_id: new_type.as_str().to_owned(),
        })?;

    let mut ops = Vec::with_capacity(block_ids.len());
    for &bid in block_ids {
        let block = state
            .doc
            .block(bid)
            .ok_or(EditorError::InvalidSelectionBlock {
                raw_id: bid.as_u128(),
            })?;
        let cur_def = state.registry.get(&block.block_type).ok_or_else(|| {
            DocumentError::UnknownBlockType {
                type_id: block.block_type.as_str().to_owned(),
            }
        })?;
        if block.block_type != *new_type && !cur_def.convertible_to.contains(new_type) {
            return Err(EditorError::Document(DocumentError::ConversionDisallowed {
                from_type: block.block_type.as_str().to_owned(),
                to_type: new_type.as_str().to_owned(),
            }));
        }
        // Never silently destroy non-empty text when converting into a non-text block (e.g. Divider)
        if new_def.text_capability == TextCapability::None && !block.content.is_empty() {
            return Err(EditorError::Document(DocumentError::ConversionDisallowed {
                from_type: block.block_type.as_str().to_owned(),
                to_type: new_type.as_str().to_owned(),
            }));
        }
        if let ParentId::Block(pid) = block.parent_id {
            let pb = state
                .doc
                .block(pid)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: pid.as_u128(),
                })?;
            state
                .registry
                .validate_parent_child(pid.as_u128(), &pb.block_type, new_type)?;
        }
        ops.push(Operation::ChangeBlockType {
            id: bid,
            new_type: new_type.clone(),
            new_properties: new_properties.cloned(),
            child_policy,
        });
    }

    let next_sel = if new_def.text_capability == TextCapability::None {
        Selection::Block(block_ids.to_vec())
    } else if block_ids.len() == 1 {
        let only_id = block_ids[0];
        match &state.selection {
            Selection::Collapsed(p) if p.block_id == only_id => state.selection.clone(),
            Selection::TextRange { anchor, focus, .. }
                if anchor.block_id == only_id && focus.block_id == only_id =>
            {
                state.selection.clone()
            }
            _ => {
                let len = state.doc.block(only_id).map_or(0, |b| b.content.len_utf8());
                Selection::Collapsed(TextPosition::new(only_id, len))
            }
        }
    } else {
        Selection::Block(block_ids.to_vec())
    };

    Ok(PlannedAction::Transaction(
        TransactionPlan::new(ops)
            .with_kind(TransactionKind::BlockTransform)
            .with_selection(next_sel)
            .force_new_group(),
    ))
}
