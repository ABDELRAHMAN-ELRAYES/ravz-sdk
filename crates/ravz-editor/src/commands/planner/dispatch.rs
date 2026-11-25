use std::collections::HashSet;

use ravz_doc::kernel::{
    Operation, Selection, TextPosition, TransactionKind, TransactionOrigin, TransactionPlan,
};
use ravz_doc::richtext::{InlineSegment, RichText, INLINE_NODE_UTF8_LEN};
use ravz_doc::{
    builtin, Block, BlockId, DocumentError, IdGenerator, NewBlock, ParentId, PositionKey,
    PropertyMap, PropertyValue, TextCapability,
};

use crate::commands::policies::{
    append_delete_range_ops, plan_apply_link, plan_apply_mark, plan_delete_backward,
    plan_delete_forward, plan_delete_selected_blocks_with_id_gen, plan_indent_block,
    plan_insert_text, plan_outdent_block, plan_remove_link, plan_remove_mark, plan_split_block,
    plan_toggle_mark, PlannedAction,
};
use crate::error::EditorError;
use crate::input::intents::DeleteUnit;
use crate::selection::{ordered_range_endpoints, validate_selection};
use crate::state::EditorState;

use super::super::Command;
use super::helpers::{
    build_validated_insert_op, clone_subtree_ops, resolve_anchor_sibling,
    validate_single_move_preconditions,
};
use super::slash::plan_execute_slash_command;
use super::transform::plan_transform_blocks_inner;

pub(in crate::commands) fn plan_command_inner(
    cmd: &Command,
    state: &EditorState,
    id_gen: &mut dyn IdGenerator,
) -> Result<PlannedAction, EditorError> {
    match cmd {
        Command::InsertText { text } => {
            Ok(PlannedAction::Transaction(plan_insert_text(state, text)?))
        }
        Command::DeleteBackward => plan_delete_backward(state, DeleteUnit::Grapheme),
        Command::DeleteForward => plan_delete_forward(state, DeleteUnit::Grapheme),
        Command::ToggleMark { mark } => plan_toggle_mark(state, *mark),
        Command::ApplyMark { mark } => plan_apply_mark(state, mark.clone()),
        Command::RemoveMark { mark } => plan_remove_mark(state, *mark),
        Command::ApplyLink { href, title } => plan_apply_link(state, href, title.clone()),
        Command::RemoveLink => plan_remove_link(state),

        Command::InsertBlockBefore {
            target_block_id,
            block_type,
            properties,
        } => {
            let (parent, target_opt) = resolve_anchor_sibling(state, *target_block_id, true)?;
            let after_sibling = match target_opt {
                None => None,
                Some(tid) => {
                    let siblings = state.doc.children_of(parent);
                    let idx = siblings.iter().position(|&x| x == tid).unwrap_or(0);
                    idx.checked_sub(1).and_then(|i| siblings.get(i).copied())
                }
            };
            let (op, sel) = build_validated_insert_op(
                state,
                parent,
                after_sibling,
                block_type,
                properties.as_ref(),
                RichText::empty(),
                id_gen,
            )?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![op])
                    .with_kind(TransactionKind::BlockInsert)
                    .with_selection(sel)
                    .force_new_group(),
            ))
        }

        Command::InsertBlockAfter {
            block_type,
            properties,
        } => {
            let (parent, after) = resolve_anchor_sibling(state, None, false)?;
            let (op, sel) = build_validated_insert_op(
                state,
                parent,
                after,
                block_type,
                properties.as_ref(),
                RichText::empty(),
                id_gen,
            )?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![op])
                    .with_kind(TransactionKind::BlockInsert)
                    .with_selection(sel)
                    .force_new_group(),
            ))
        }

        Command::InsertBlockAfterTarget {
            target_block_id,
            block_type,
            properties,
        } => {
            let (parent, after) = resolve_anchor_sibling(state, Some(*target_block_id), false)?;
            let (op, sel) = build_validated_insert_op(
                state,
                parent,
                after,
                block_type,
                properties.as_ref(),
                RichText::empty(),
                id_gen,
            )?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![op])
                    .with_kind(TransactionKind::BlockInsert)
                    .with_selection(sel)
                    .force_new_group(),
            ))
        }

        Command::InsertChildBlock {
            parent_block_id,
            block_type,
            properties,
        } => {
            if state.doc.block(*parent_block_id).is_none() {
                return Err(EditorError::InvalidSelectionBlock {
                    raw_id: parent_block_id.as_u128(),
                });
            }
            let parent = ParentId::Block(*parent_block_id);
            let after = state.doc.children_of(parent).last().copied();
            let (op, sel) = build_validated_insert_op(
                state,
                parent,
                after,
                block_type,
                properties.as_ref(),
                RichText::empty(),
                id_gen,
            )?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![op])
                    .with_kind(TransactionKind::BlockInsert)
                    .with_selection(sel)
                    .force_new_group(),
            ))
        }

        Command::DeleteSelectionOrBlock => {
            validate_selection(&state.selection, &state.doc, &state.registry)?;
            match &state.selection {
                Selection::Block(ids) => {
                    plan_delete_selected_blocks_with_id_gen(state, ids, id_gen)
                }
                Selection::TextRange { .. } => plan_delete_backward(state, DeleteUnit::Grapheme),
                Selection::Collapsed(pos) => {
                    plan_delete_selected_blocks_with_id_gen(state, &[pos.block_id], id_gen)
                }
                Selection::None => Err(EditorError::CannotExecute {
                    command: "DeleteSelectionOrBlock",
                    reason: "no active selection",
                }),
            }
        }

        Command::DeleteBlocks { block_ids } => {
            plan_delete_selected_blocks_with_id_gen(state, block_ids, id_gen)
        }

        Command::DuplicateBlocks { block_ids } => {
            let target_ids: Vec<BlockId> = if !block_ids.is_empty() {
                block_ids.clone()
            } else {
                match &state.selection {
                    Selection::Block(ids) => ids.clone(),
                    Selection::Collapsed(pos) => vec![pos.block_id],
                    Selection::TextRange { focus, .. } => vec![focus.block_id],
                    Selection::None => {
                        return Err(EditorError::CannotExecute {
                            command: "DuplicateBlocks",
                            reason: "no blocks specified or selected",
                        })
                    }
                }
            };
            if target_ids.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "DuplicateBlocks",
                    reason: "empty block list",
                });
            }

            // Preserve canonical document order & filter descendants whose ancestor is already in `target_ids`
            let requested: HashSet<BlockId> = target_ids.iter().copied().collect();
            let preorder = state.doc.traverse_preorder();
            let mut top_ordered = Vec::new();
            for bid in preorder {
                if !requested.contains(&bid) {
                    continue;
                }
                let mut has_selected_ancestor = false;
                let mut cur = state.doc.block(bid).map_or(ParentId::Root, |b| b.parent_id);
                while let ParentId::Block(pid) = cur {
                    if requested.contains(&pid) {
                        has_selected_ancestor = true;
                        break;
                    }
                    cur = state.doc.block(pid).map_or(ParentId::Root, |b| b.parent_id);
                }
                if !has_selected_ancestor {
                    top_ordered.push(bid);
                }
            }
            if top_ordered.is_empty() {
                return Err(EditorError::InvalidSelectionBlock {
                    raw_id: target_ids[0].as_u128(),
                });
            }

            let mut ops = Vec::new();
            let mut new_top_ids = Vec::with_capacity(top_ordered.len());
            // Group contiguous siblings under the same parent so `[A, B]` duplicates to `[A, B, A', B']`
            let mut idx = 0usize;
            while idx < top_ordered.len() {
                let first_id = top_ordered[idx];
                let first_blk =
                    state
                        .doc
                        .block(first_id)
                        .ok_or(EditorError::InvalidSelectionBlock {
                            raw_id: first_id.as_u128(),
                        })?;
                let parent = first_blk.parent_id;
                let siblings = state.doc.children_of(parent);

                let mut group_end = idx;
                while group_end + 1 < top_ordered.len() {
                    let next_id = top_ordered[group_end + 1];
                    let Some(nb) = state.doc.block(next_id) else {
                        break;
                    };
                    if nb.parent_id != parent {
                        break;
                    }
                    let cur_pos = siblings.iter().position(|&x| x == top_ordered[group_end]);
                    let nxt_pos = siblings.iter().position(|&x| x == next_id);
                    if matches!((cur_pos, nxt_pos), (Some(c), Some(n)) if n == c + 1) {
                        group_end += 1;
                    } else {
                        break;
                    }
                }

                let mut after_sib = Some(top_ordered[group_end]);
                for &src_id in &top_ordered[idx..=group_end] {
                    let cloned_id =
                        clone_subtree_ops(state, src_id, parent, after_sib, id_gen, &mut ops)?;
                    after_sib = Some(cloned_id);
                    new_top_ids.push(cloned_id);
                }
                idx = group_end + 1;
            }

            let next_sel = if new_top_ids.len() == 1 {
                let only_id = new_top_ids[0];
                let src_blk = state.doc.block(top_ordered[0]);
                let is_text = src_blk
                    .and_then(|b| state.registry.get(&b.block_type))
                    .is_some_and(|d| d.text_capability != TextCapability::None);
                if is_text {
                    let len = src_blk.map_or(0, |b| b.content.len_utf8());
                    Selection::Collapsed(TextPosition::new(only_id, len))
                } else {
                    Selection::Block(new_top_ids)
                }
            } else {
                Selection::Block(new_top_ids)
            };

            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(TransactionKind::BlockInsert)
                    .with_selection(next_sel)
                    .force_new_group(),
            ))
        }

        Command::SplitBlockAtSelection => Ok(PlannedAction::Transaction(
            plan_split_block(state, id_gen)?.with_kind(TransactionKind::BlockInsert),
        )),

        Command::MergeWithPreviousBlock => {
            validate_selection(&state.selection, &state.doc, &state.registry)?;
            let block_id = state
                .selection
                .focus_text_position()
                .map(|p| p.block_id)
                .ok_or(EditorError::CannotExecute {
                    command: "MergeWithPreviousBlock",
                    reason: "requires a text selection",
                })?;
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
                command: "MergeWithPreviousBlock",
                reason: "no previous sibling to merge into",
            })?;
            let prev_id = siblings[prev_idx];
            let prev_block =
                state
                    .doc
                    .block(prev_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: prev_id.as_u128(),
                    })?;
            let prev_def = state.registry.get(&prev_block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: prev_block.block_type.as_str().to_owned(),
                }
            })?;
            if prev_def.text_capability == TextCapability::None {
                return Err(EditorError::CannotExecute {
                    command: "MergeWithPreviousBlock",
                    reason: "previous block has no text capability",
                });
            }
            let join_off = prev_block.content.len_utf8();
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::MergeBlocks {
                    target_id: prev_id,
                    source_id: block_id,
                }])
                .with_kind(TransactionKind::BlockDelete)
                .with_selection(Selection::Collapsed(TextPosition::new(prev_id, join_off)))
                .force_new_group(),
            ))
        }

        Command::MoveBlock {
            block_id,
            new_parent,
            after_sibling,
        } => {
            let mut batch = HashSet::new();
            batch.insert(*block_id);
            validate_single_move_preconditions(
                state,
                *block_id,
                *new_parent,
                *after_sibling,
                &batch,
            )?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::MoveBlock {
                    id: *block_id,
                    new_parent: *new_parent,
                    after_sibling: *after_sibling,
                }])
                .with_kind(TransactionKind::BlockMove)
                .with_origin(TransactionOrigin::DragDrop)
                .with_selection(state.selection.clone())
                .force_new_group(),
            ))
        }

        Command::MoveBlocks {
            block_ids,
            new_parent,
            after_sibling,
        } => {
            if block_ids.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "MoveBlocks",
                    reason: "block_ids must not be empty",
                });
            }
            let requested: HashSet<BlockId> = block_ids.iter().copied().collect();
            for &id in block_ids {
                if state.doc.block(id).is_none() {
                    return Err(EditorError::InvalidSelectionBlock {
                        raw_id: id.as_u128(),
                    });
                }
            }
            // Order moving blocks in canonical document pre-order and drop descendants whose ancestor is moving
            let preorder = state.doc.traverse_preorder();
            let mut ordered_moving = Vec::new();
            for bid in preorder {
                if !requested.contains(&bid) {
                    continue;
                }
                let mut anc_moving = false;
                let mut cur = state.doc.block(bid).map_or(ParentId::Root, |b| b.parent_id);
                while let ParentId::Block(pid) = cur {
                    if requested.contains(&pid) {
                        anc_moving = true;
                        break;
                    }
                    cur = state.doc.block(pid).map_or(ParentId::Root, |b| b.parent_id);
                }
                if !anc_moving {
                    ordered_moving.push(bid);
                }
            }
            let moving_set: HashSet<BlockId> = ordered_moving.iter().copied().collect();
            for &id in &ordered_moving {
                validate_single_move_preconditions(
                    state,
                    id,
                    *new_parent,
                    *after_sibling,
                    &moving_set,
                )?;
            }

            let mut ops = Vec::with_capacity(ordered_moving.len());
            let mut prev_sib = *after_sibling;
            for &id in &ordered_moving {
                ops.push(Operation::MoveBlock {
                    id,
                    new_parent: *new_parent,
                    after_sibling: prev_sib,
                });
                prev_sib = Some(id);
            }
            let next_sel =
                if matches!(state.selection, Selection::Block(_)) || ordered_moving.len() > 1 {
                    Selection::Block(ordered_moving)
                } else {
                    state.selection.clone()
                };
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(TransactionKind::BlockMove)
                    .with_origin(TransactionOrigin::DragDrop)
                    .with_selection(next_sel)
                    .force_new_group(),
            ))
        }

        Command::MoveBlockUp { block_id } => {
            let block = state
                .doc
                .block(*block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                })?;
            let siblings = state.doc.children_of(block.parent_id);
            let idx = siblings.iter().position(|&id| id == *block_id).ok_or(
                EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                },
            )?;
            if idx == 0 {
                return Err(EditorError::CannotExecute {
                    command: "MoveBlockUp",
                    reason: "block is already the first sibling",
                });
            }
            let after_sibling = idx.checked_sub(2).and_then(|i| siblings.get(i).copied());
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::MoveBlock {
                    id: *block_id,
                    new_parent: block.parent_id,
                    after_sibling,
                }])
                .with_kind(TransactionKind::BlockMove)
                .with_selection(state.selection.clone())
                .force_new_group(),
            ))
        }

        Command::MoveBlockDown { block_id } => {
            let block = state
                .doc
                .block(*block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                })?;
            let siblings = state.doc.children_of(block.parent_id);
            let idx = siblings.iter().position(|&id| id == *block_id).ok_or(
                EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                },
            )?;
            let next_sib = siblings
                .get(idx + 1)
                .copied()
                .ok_or(EditorError::CannotExecute {
                    command: "MoveBlockDown",
                    reason: "block is already the last sibling",
                })?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::MoveBlock {
                    id: *block_id,
                    new_parent: block.parent_id,
                    after_sibling: Some(next_sib),
                }])
                .with_kind(TransactionKind::BlockMove)
                .with_selection(state.selection.clone())
                .force_new_group(),
            ))
        }

        Command::ChangeBlockType {
            block_id,
            new_type,
            new_properties,
            child_policy,
        } => plan_transform_blocks_inner(
            state,
            &[*block_id],
            new_type,
            new_properties.as_ref(),
            *child_policy,
        ),

        Command::TransformBlocks {
            block_ids,
            new_type,
            new_properties,
            child_policy,
        } => plan_transform_blocks_inner(
            state,
            block_ids,
            new_type,
            new_properties.as_ref(),
            *child_policy,
        ),

        Command::ReplaceBlock {
            block_id,
            block_type,
            properties,
            content,
        } => {
            let existing =
                state
                    .doc
                    .block(*block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: block_id.as_u128(),
                    })?;
            let def =
                state
                    .registry
                    .get(block_type)
                    .ok_or_else(|| DocumentError::UnknownBlockType {
                        type_id: block_type.as_str().to_owned(),
                    })?;
            if let ParentId::Block(pid) = existing.parent_id {
                let pb = state
                    .doc
                    .block(pid)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pid.as_u128(),
                    })?;
                state
                    .registry
                    .validate_parent_child(pid.as_u128(), &pb.block_type, block_type)?;
            }

            let siblings = state.doc.children_of(existing.parent_id);
            let idx = siblings.iter().position(|&x| x == *block_id).unwrap_or(0);
            let after_sib = idx.checked_sub(1).and_then(|i| siblings.get(i).copied());
            let resolved_props = properties
                .clone()
                .unwrap_or_else(|| def.validator.default_properties());
            let mut resolved_content = content.clone().unwrap_or_else(RichText::empty);
            resolved_content.normalize();

            let new_id = id_gen.next_block_id();
            let candidate = Block {
                id: new_id,
                block_type: block_type.clone(),
                parent_id: existing.parent_id,
                position: PositionKey::initial(),
                content: resolved_content.clone(),
                properties: resolved_props.clone(),
            };
            state.registry.validate_block(&candidate)?;

            let sel = if def.text_capability == TextCapability::None {
                Selection::Block(vec![new_id])
            } else {
                Selection::Collapsed(TextPosition::new(new_id, resolved_content.len_utf8()))
            };

            let ops = vec![
                Operation::DeleteBlock {
                    id: *block_id,
                    policy: ravz_doc::DeletePolicy::ReparentChildren,
                },
                Operation::InsertBlock {
                    parent: existing.parent_id,
                    after_sibling: after_sib,
                    block: NewBlock {
                        id: Some(new_id),
                        block_type: block_type.clone(),
                        content: resolved_content,
                        properties: Some(resolved_props),
                    },
                },
            ];
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(TransactionKind::BlockTransform)
                    .with_selection(sel)
                    .force_new_group(),
            ))
        }

        Command::ExecuteSlashCommand {
            block_id,
            slash_start_utf16,
            slash_end_utf16,
            block_type,
            properties,
            custom_command,
            custom_args,
        } => plan_execute_slash_command(
            state,
            *block_id,
            *slash_start_utf16,
            *slash_end_utf16,
            block_type.as_ref(),
            properties.as_ref(),
            custom_command.as_deref(),
            custom_args,
            id_gen,
        ),

        Command::IndentBlock { block_id } => Ok(PlannedAction::Transaction(
            plan_indent_block(state, *block_id)?.with_kind(TransactionKind::BlockMove),
        )),
        Command::OutdentBlock { block_id } => Ok(PlannedAction::Transaction(
            plan_outdent_block(state, *block_id)?.with_kind(TransactionKind::BlockMove),
        )),

        Command::ToggleTodo { block_id } => {
            let block = state
                .doc
                .block(*block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                })?;
            if block.block_type.as_str() != builtin::TODO_ITEM {
                return Err(EditorError::CannotExecute {
                    command: "ToggleTodo",
                    reason: "block is not core.todo_item",
                });
            }
            let current = match block.properties.get("checked") {
                Some(PropertyValue::Bool(v)) => *v,
                _ => false,
            };
            let mut patch = PropertyMap::new();
            patch.insert("checked".to_owned(), PropertyValue::Bool(!current));
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::UpdateProperties {
                    id: *block_id,
                    patch,
                }])
                .with_kind(TransactionKind::PropertyUpdate)
                .with_selection(state.selection.clone())
                .force_new_group(),
            ))
        }

        Command::ToggleCollapse { block_id } => {
            let block = state
                .doc
                .block(*block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                })?;
            if block.block_type.as_str() != builtin::TOGGLE {
                return Err(EditorError::CannotExecute {
                    command: "ToggleCollapse",
                    reason: "block is not core.toggle",
                });
            }
            let current = match block.properties.get("collapsed_default") {
                Some(PropertyValue::Bool(v)) => *v,
                _ => false,
            };
            let mut patch = PropertyMap::new();
            patch.insert(
                "collapsed_default".to_owned(),
                PropertyValue::Bool(!current),
            );
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::UpdateProperties {
                    id: *block_id,
                    patch,
                }])
                .with_kind(TransactionKind::PropertyUpdate)
                .with_selection(state.selection.clone())
                .force_new_group(),
            ))
        }

        Command::InsertInlineNode { kind, attrs } => {
            validate_selection(&state.selection, &state.doc, &state.registry)?;
            state.registry.validate_inline_node(kind, attrs)?;
            let mut ops = Vec::new();
            let pos = match &state.selection {
                Selection::Collapsed(p) => *p,
                Selection::TextRange { anchor, focus, .. } => {
                    let (s, e) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
                    append_delete_range_ops(s, e, &state.doc, &state.registry, &mut ops)?
                }
                _ => {
                    return Err(EditorError::CannotExecute {
                        command: "InsertInlineNode",
                        reason: "requires a text selection",
                    })
                }
            };
            let block =
                state
                    .doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;
            let def = state.registry.get(&block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: block.block_type.as_str().to_owned(),
                }
            })?;
            if def.text_capability != TextCapability::RichText {
                return Err(EditorError::CannotExecute {
                    command: "InsertInlineNode",
                    reason: "target block does not support rich-text inline nodes",
                });
            }
            ops.push(Operation::InsertInlineNode {
                block_id: pos.block_id,
                offset: pos.offset,
                segment: InlineSegment::InlineNode {
                    kind: kind.clone(),
                    attrs: attrs.clone(),
                    marks: state.stored_marks.clone(),
                },
            });
            let next_pos = TextPosition::new(pos.block_id, pos.offset + INLINE_NODE_UTF8_LEN);
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(TransactionKind::TextInsert)
                    .with_selection(Selection::Collapsed(next_pos))
                    .force_new_group(),
            ))
        }

        Command::UpdateBlockProperties { block_id, patch } => {
            let block = state
                .doc
                .block(*block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                })?;
            let mut candidate = block.clone();
            for (k, v) in patch {
                if *v == PropertyValue::Null {
                    candidate.properties.remove(k);
                } else {
                    candidate.properties.insert(k.clone(), v.clone());
                }
            }
            state.registry.validate_block(&candidate)?;
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::UpdateProperties {
                    id: *block_id,
                    patch: patch.clone(),
                }])
                .with_kind(TransactionKind::PropertyUpdate)
                .with_selection(state.selection.clone())
                .force_new_group(),
            ))
        }

        Command::UpdateBlockContent { block_id, content } => {
            let block = state
                .doc
                .block(*block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: block_id.as_u128(),
                })?;
            let mut normalized = content.clone();
            normalized.normalize();
            let mut candidate = block.clone();
            candidate.content = normalized.clone();
            state.registry.validate_block(&candidate)?;
            let new_len = normalized.len_utf8();
            let old_len = block.content.len_utf8();
            let next_sel = match &state.selection {
                Selection::Collapsed(p) if p.block_id == *block_id => {
                    Selection::Collapsed(TextPosition::new(*block_id, p.offset.min(new_len)))
                }
                _ => state.selection.clone(),
            };
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(vec![Operation::ReplaceRichRange {
                    block_id: *block_id,
                    start: 0,
                    end: old_len,
                    replacement: normalized,
                }])
                .with_kind(TransactionKind::TextInsert)
                .with_selection(next_sel)
                .force_new_group(),
            ))
        }

        Command::UpdateDocumentMetadata { patch } => Ok(PlannedAction::Transaction(
            TransactionPlan::new(vec![Operation::UpdateDocumentMetadata {
                patch: patch.clone(),
            }])
            .with_kind(TransactionKind::MetadataUpdate)
            .with_selection(state.selection.clone())
            .force_new_group(),
        )),

        Command::Undo => {
            if !state.history.can_undo() {
                return Err(EditorError::History(
                    crate::history::HistoryError::NothingToUndo,
                ));
            }
            Ok(PlannedAction::Undo)
        }
        Command::Redo => {
            if !state.history.can_redo() {
                return Err(EditorError::History(
                    crate::history::HistoryError::NothingToRedo,
                ));
            }
            Ok(PlannedAction::Redo)
        }
        Command::Custom { name, args } => {
            let Some(res) = state.extensions.plan_custom_command(
                name,
                &state.doc,
                &state.selection,
                args,
                id_gen,
            ) else {
                return Err(EditorError::UnknownCommand { name: name.clone() });
            };
            match res {
                Ok(plan) => Ok(PlannedAction::Transaction(plan)),
                Err(reason) => Err(EditorError::Transaction(
                    ravz_doc::kernel::TransactionError::AtomicRollback { reason },
                )),
            }
        }
    }
}
