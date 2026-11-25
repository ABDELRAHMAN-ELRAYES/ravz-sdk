use ravz_doc::kernel::{
    Operation, Selection, TextPosition, TransactionKind, TransactionOrigin, TransactionPlan,
};
use ravz_doc::richtext::{InlineSegment, RichText};
use ravz_doc::{
    Block, BlockId, BlockTypeId, ChildConversionPolicy, DocumentError, IdGenerator, NewBlock,
    ParentId, PositionKey, PropertyMap, TextCapability,
};

use crate::commands::policies::PlannedAction;
use crate::error::EditorError;
use crate::state::EditorState;

use super::helpers::build_validated_insert_op;

#[allow(clippy::too_many_arguments)]
pub(super) fn plan_execute_slash_command(
    state: &EditorState,
    block_id: BlockId,
    slash_start_utf16: usize,
    slash_end_utf16: usize,
    block_type: Option<&BlockTypeId>,
    properties: Option<&PropertyMap>,
    custom_command: Option<&str>,
    custom_args: &PropertyMap,
    id_gen: &mut dyn IdGenerator,
) -> Result<PlannedAction, EditorError> {
    let block = state
        .doc
        .block(block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: block_id.as_u128(),
        })?;
    let (lo16, hi16) = if slash_start_utf16 <= slash_end_utf16 {
        (slash_start_utf16, slash_end_utf16)
    } else {
        (slash_end_utf16, slash_start_utf16)
    };
    let start_u8 = block.content.utf16_to_utf8(lo16)?;
    let end_u8 = block.content.utf16_to_utf8(hi16)?;

    // Check if removing `[start_u8..end_u8]` leaves the block empty (modulo surrounding whitespace)
    let mut remaining = block.content.clone();
    if end_u8 > start_u8 {
        let _ = remaining.delete_range(start_u8, end_u8)?;
    }
    let block_had_only_slash = remaining.to_plain_text().trim().is_empty()
        && !remaining
            .segments()
            .iter()
            .any(|s| matches!(s, InlineSegment::InlineNode { .. }));

    let mut ops = Vec::new();

    if let Some(custom_name) = custom_command {
        // Strip the `/query` text first, then run the custom command plan
        if block_had_only_slash && block.content.len_utf8() > 0 {
            ops.push(Operation::DeleteText {
                block_id,
                start: 0,
                end: block.content.len_utf8(),
            });
        } else if end_u8 > start_u8 {
            ops.push(Operation::DeleteText {
                block_id,
                start: start_u8,
                end: end_u8,
            });
        }

        let synthetic_sel = Selection::Collapsed(TextPosition::new(
            block_id,
            if block_had_only_slash { 0 } else { start_u8 },
        ));
        let Some(res) = state.extensions.plan_custom_command(
            custom_name,
            &state.doc,
            &synthetic_sel,
            custom_args,
            id_gen,
        ) else {
            return Err(EditorError::UnknownCommand {
                name: custom_name.to_owned(),
            });
        };
        let custom_plan = res.map_err(|reason| {
            EditorError::Transaction(ravz_doc::kernel::TransactionError::AtomicRollback { reason })
        })?;

        let custom_inserts_block = custom_plan
            .ops
            .iter()
            .any(|o| matches!(o, Operation::InsertBlock { .. }));
        ops.extend(custom_plan.ops);

        // If the original paragraph only held `/query` and the custom command inserted a new block
        // after `block_id`, delete the now-empty temporary slash paragraph so zero orphan remains!
        if block_had_only_slash && custom_inserts_block {
            ops.push(Operation::DeleteBlock {
                id: block_id,
                policy: ravz_doc::DeletePolicy::ReparentChildren,
            });
        }

        let mut final_plan = TransactionPlan::new(ops)
            .with_kind(TransactionKind::BlockTransform)
            .with_origin(TransactionOrigin::SlashCommand)
            .force_new_group();
        if let Some(sel) = custom_plan.selection_after {
            final_plan = final_plan.with_selection(sel);
        }
        return Ok(PlannedAction::Transaction(final_plan));
    }

    let target_type = block_type.ok_or(EditorError::CannotExecute {
        command: "ExecuteSlashCommand",
        reason: "either blockType or customCommand is required",
    })?;
    let target_def =
        state
            .registry
            .get(target_type)
            .ok_or_else(|| DocumentError::UnknownBlockType {
                type_id: target_type.as_str().to_owned(),
            })?;

    if block_had_only_slash {
        // Transform or replace the active `/query` block directly in-place!
        if let ParentId::Block(pid) = block.parent_id {
            let pb = state
                .doc
                .block(pid)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: pid.as_u128(),
                })?;
            state
                .registry
                .validate_parent_child(pid.as_u128(), &pb.block_type, target_type)?;
        }

        let cur_def = state.registry.get(&block.block_type);
        let can_convert_directly = cur_def.is_some_and(|d| {
            block.block_type == *target_type || d.convertible_to.contains(target_type)
        });

        if can_convert_directly {
            if block.content.len_utf8() > 0 {
                ops.push(Operation::DeleteText {
                    block_id,
                    start: 0,
                    end: block.content.len_utf8(),
                });
            }
            ops.push(Operation::ChangeBlockType {
                id: block_id,
                new_type: target_type.clone(),
                new_properties: properties.cloned(),
                child_policy: ChildConversionPolicy::LiftToParent,
            });
            let sel = if target_def.text_capability == TextCapability::None {
                Selection::Block(vec![block_id])
            } else {
                Selection::Collapsed(TextPosition::new(block_id, 0))
            };
            return Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(TransactionKind::BlockTransform)
                    .with_origin(TransactionOrigin::SlashCommand)
                    .with_selection(sel)
                    .force_new_group(),
            ));
        }

        // For non-convertible target types (e.g. Image, File, Bookmark, Table), replace block in-place
        // and if it's non-text, also ensure a trailing paragraph exists if it was the last root block.
        let siblings = state.doc.children_of(block.parent_id);
        let idx = siblings.iter().position(|&x| x == block_id).unwrap_or(0);
        let after_sib = idx.checked_sub(1).and_then(|i| siblings.get(i).copied());
        let resolved_props = properties
            .cloned()
            .unwrap_or_else(|| target_def.validator.default_properties());
        let new_id = id_gen.next_block_id();
        let candidate = Block {
            id: new_id,
            block_type: target_type.clone(),
            parent_id: block.parent_id,
            position: PositionKey::initial(),
            content: RichText::empty(),
            properties: resolved_props.clone(),
        };
        state.registry.validate_block(&candidate)?;

        ops.push(Operation::DeleteBlock {
            id: block_id,
            policy: ravz_doc::DeletePolicy::ReparentChildren,
        });
        ops.push(Operation::InsertBlock {
            parent: block.parent_id,
            after_sibling: after_sib,
            block: NewBlock {
                id: Some(new_id),
                block_type: target_type.clone(),
                content: RichText::empty(),
                properties: Some(resolved_props),
            },
        });

        let sel = if target_def.text_capability == TextCapability::None {
            Selection::Block(vec![new_id])
        } else {
            Selection::Collapsed(TextPosition::new(new_id, 0))
        };
        return Ok(PlannedAction::Transaction(
            TransactionPlan::new(ops)
                .with_kind(TransactionKind::BlockTransform)
                .with_origin(TransactionOrigin::SlashCommand)
                .with_selection(sel)
                .force_new_group(),
        ));
    }

    // Preceding text exists in `block_id` (e.g., "Project summary /table"):
    // Strip `/table` from `block_id`, preserve "Project summary ", and insert the new block right after!
    if end_u8 > start_u8 {
        ops.push(Operation::DeleteText {
            block_id,
            start: start_u8,
            end: end_u8,
        });
    }
    let (ins_op, sel) = build_validated_insert_op(
        state,
        block.parent_id,
        Some(block_id),
        target_type,
        properties,
        RichText::empty(),
        id_gen,
    )?;
    ops.push(ins_op);

    Ok(PlannedAction::Transaction(
        TransactionPlan::new(ops)
            .with_kind(TransactionKind::BlockInsert)
            .with_origin(TransactionOrigin::SlashCommand)
            .with_selection(sel)
            .force_new_group(),
    ))
}
