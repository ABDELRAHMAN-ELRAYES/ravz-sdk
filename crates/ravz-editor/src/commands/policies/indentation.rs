use ravz_doc::kernel::{Operation, TransactionPlan};
use ravz_doc::{BlockId, ParentId};

use crate::error::EditorError;
use crate::state::EditorState;

pub fn plan_indent_block(
    state: &EditorState,
    block_id: BlockId,
) -> Result<TransactionPlan, EditorError> {
    let block = state
        .doc
        .block(block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: block_id.as_u128(),
        })?;
    let siblings = state.doc.children_of(block.parent_id);
    let idx = siblings.iter().position(|&id| id == block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: block_id.as_u128(),
        },
    )?;
    let prev_idx = idx.checked_sub(1).ok_or(EditorError::CannotExecute {
        command: "IndentBlock",
        reason: "no previous sibling to indent under",
    })?;
    let new_parent_id = siblings[prev_idx];
    let new_parent_block =
        state
            .doc
            .block(new_parent_id)
            .ok_or(EditorError::InvalidSelectionBlock {
                raw_id: new_parent_id.as_u128(),
            })?;
    let parent_def = state
        .registry
        .get(&new_parent_block.block_type)
        .ok_or_else(|| EditorError::SelectionCapabilityInvalid {
            type_id: new_parent_block.block_type.as_str().to_owned(),
        })?;
    parent_def.validate_child_type(new_parent_id.as_u128(), &block.block_type)?;

    let last_child = state
        .doc
        .children_of(ParentId::Block(new_parent_id))
        .last()
        .copied();
    Ok(TransactionPlan::new(vec![Operation::MoveBlock {
        id: block_id,
        new_parent: ParentId::Block(new_parent_id),
        after_sibling: last_child,
    }])
    .with_selection(state.selection.clone())
    .force_new_group())
}

pub fn plan_outdent_block(
    state: &EditorState,
    block_id: BlockId,
) -> Result<TransactionPlan, EditorError> {
    let block = state
        .doc
        .block(block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: block_id.as_u128(),
        })?;
    let ParentId::Block(parent_id) = block.parent_id else {
        return Err(EditorError::CannotExecute {
            command: "OutdentBlock",
            reason: "root-level block cannot be outdented",
        });
    };
    let parent_block = state
        .doc
        .block(parent_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: parent_id.as_u128(),
        })?;
    let grandparent = parent_block.parent_id;
    if let ParentId::Block(gp_id) = grandparent {
        let gp_block = state
            .doc
            .block(gp_id)
            .ok_or(EditorError::InvalidSelectionBlock {
                raw_id: gp_id.as_u128(),
            })?;
        let gp_def = state.registry.get(&gp_block.block_type).ok_or_else(|| {
            EditorError::SelectionCapabilityInvalid {
                type_id: gp_block.block_type.as_str().to_owned(),
            }
        })?;
        gp_def.validate_child_type(gp_id.as_u128(), &block.block_type)?;
    }

    Ok(TransactionPlan::new(vec![Operation::MoveBlock {
        id: block_id,
        new_parent: grandparent,
        after_sibling: Some(parent_id),
    }])
    .with_selection(state.selection.clone())
    .force_new_group())
}
