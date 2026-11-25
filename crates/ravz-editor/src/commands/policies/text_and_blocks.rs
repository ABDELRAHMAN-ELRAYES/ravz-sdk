use ravz_doc::kernel::{CoalesceHint, Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::RichText;
use ravz_doc::{
    builtin, BlockId, BlockTypeId, ChildConversionPolicy, DeletePolicy, IdGenerator, NewBlock,
    ParentId, PropertyMap, PropertyValue, TextCapability,
};

use crate::error::EditorError;
use crate::input::intents::DeleteUnit;
use crate::selection::{ordered_range_endpoints, validate_selection};
use crate::state::EditorState;

use super::boundaries::{
    append_delete_range_ops, compute_delete_backward_start, compute_delete_forward_end,
};
use super::indentation::plan_outdent_block;
use super::{is_convertible_block_to_paragraph_on_backspace, is_list_item_type, PlannedAction};

pub fn plan_insert_text(state: &EditorState, text: &str) -> Result<TransactionPlan, EditorError> {
    if text.is_empty() {
        return Err(EditorError::CannotExecute {
            command: "InsertText",
            reason: "text must not be empty",
        });
    }
    validate_selection(&state.selection, &state.doc, &state.registry)?;

    match &state.selection {
        Selection::Collapsed(pos) => {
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
            let marks = if def.text_capability == TextCapability::PlainText {
                ravz_doc::richtext::MarkSet::new()
            } else {
                state.stored_marks.clone()
            };
            let new_off = pos.offset + text.len();
            Ok(TransactionPlan::new(vec![Operation::InsertText {
                block_id: pos.block_id,
                offset: pos.offset,
                text: text.to_owned(),
                marks,
            }])
            .with_selection(Selection::Collapsed(TextPosition::new(
                pos.block_id,
                new_off,
            )))
            .with_coalesce_hint(CoalesceHint::Typing {
                block_id: pos.block_id,
                end_offset: new_off,
            }))
        }
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let mut ops = Vec::new();
            let cursor =
                append_delete_range_ops(start, end, &state.doc, &state.registry, &mut ops)?;
            let block =
                state
                    .doc
                    .block(cursor.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: cursor.block_id.as_u128(),
                    })?;
            let def = state.registry.get(&block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: block.block_type.as_str().to_owned(),
                }
            })?;
            let marks = if def.text_capability == TextCapability::PlainText {
                ravz_doc::richtext::MarkSet::new()
            } else {
                state.stored_marks.clone()
            };
            let new_off = cursor.offset + text.len();
            ops.push(Operation::InsertText {
                block_id: cursor.block_id,
                offset: cursor.offset,
                text: text.to_owned(),
                marks,
            });
            Ok(TransactionPlan::new(ops)
                .with_selection(Selection::Collapsed(TextPosition::new(
                    cursor.block_id,
                    new_off,
                )))
                .force_new_group())
        }
        Selection::None | Selection::Block(_) => Err(EditorError::CannotExecute {
            command: "InsertText",
            reason: "requires a text selection",
        }),
    }
}

pub fn plan_split_block(
    state: &EditorState,
    id_gen: &mut dyn IdGenerator,
) -> Result<TransactionPlan, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;

    let (pos, mut pre_ops) = match &state.selection {
        Selection::Collapsed(p) => (*p, Vec::new()),
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let mut ops = Vec::new();
            let cur = append_delete_range_ops(start, end, &state.doc, &state.registry, &mut ops)?;
            (cur, ops)
        }
        Selection::None | Selection::Block(_) => {
            return Err(EditorError::CannotExecute {
                command: "SplitBlockAtSelection",
                reason: "requires a text selection",
            });
        }
    };

    let block = state
        .doc
        .block(pos.block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: pos.block_id.as_u128(),
        })?;

    // Section 6.4: Empty list item behavior
    if is_list_item_type(&block.block_type) && block.content.is_empty() && pre_ops.is_empty() {
        return match block.parent_id {
            ParentId::Block(_) => plan_outdent_block(state, pos.block_id),
            ParentId::Root => Ok(TransactionPlan::new(vec![Operation::ChangeBlockType {
                id: pos.block_id,
                new_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                new_properties: Some(PropertyMap::new()),
                child_policy: ChildConversionPolicy::LiftToParent,
            }])
            .with_selection(Selection::Collapsed(TextPosition::new(pos.block_id, 0)))
            .force_new_group()),
        };
    }

    let (new_type, new_props) = if is_list_item_type(&block.block_type) {
        let mut props = PropertyMap::new();
        if block.block_type.as_str() == builtin::TODO_ITEM {
            props.insert("checked".to_owned(), PropertyValue::Bool(false));
        }
        (block.block_type.clone(), Some(props))
    } else {
        // Paragraph, Heading, Quote, Callout, Toggle, Code -> trailing half becomes Paragraph.
        (
            BlockTypeId::from_static(builtin::PARAGRAPH),
            Some(PropertyMap::new()),
        )
    };

    let new_id = id_gen.next_block_id();
    pre_ops.push(Operation::SplitBlock {
        block_id: pos.block_id,
        offset: pos.offset,
        new_block_id: new_id,
        new_block_type: new_type,
        new_properties: new_props,
        unretire_if_deleted: false,
    });

    Ok(TransactionPlan::new(pre_ops)
        .with_selection(Selection::Collapsed(TextPosition::new(new_id, 0)))
        .force_new_group())
}

pub fn plan_delete_backward(
    state: &EditorState,
    unit: DeleteUnit,
) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;

    match &state.selection {
        Selection::None => Err(EditorError::CannotExecute {
            command: "DeleteBackward",
            reason: "no active selection",
        }),
        Selection::Block(ids) => plan_delete_selected_blocks(state, ids),
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let mut ops = Vec::new();
            let cur = append_delete_range_ops(start, end, &state.doc, &state.registry, &mut ops)?;
            if ops.is_empty() {
                return Ok(PlannedAction::StateOnly {
                    selection: Some(Selection::Collapsed(cur)),
                    stored_marks: None,
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_selection(Selection::Collapsed(cur))
                    .force_new_group(),
            ))
        }
        Selection::Collapsed(pos) => {
            let block =
                state
                    .doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;

            if pos.offset > 0 {
                let del_start = compute_delete_backward_start(&block.content, pos.offset, unit)?;
                let mut plan = TransactionPlan::new(vec![Operation::DeleteText {
                    block_id: pos.block_id,
                    start: del_start,
                    end: pos.offset,
                }])
                .with_selection(Selection::Collapsed(TextPosition::new(
                    pos.block_id,
                    del_start,
                )));
                if unit == DeleteUnit::Grapheme {
                    plan = plan.with_coalesce_hint(CoalesceHint::DeletingBackward {
                        block_id: pos.block_id,
                        start_offset: del_start,
                    });
                } else {
                    plan = plan.force_new_group();
                }
                return Ok(PlannedAction::Transaction(plan));
            }

            // Offset == 0 policies (Section 6.4):
            if is_list_item_type(&block.block_type) && matches!(block.parent_id, ParentId::Block(_))
            {
                return Ok(PlannedAction::Transaction(plan_outdent_block(
                    state,
                    pos.block_id,
                )?));
            }

            if is_convertible_block_to_paragraph_on_backspace(&block.block_type) {
                return Ok(PlannedAction::Transaction(
                    TransactionPlan::new(vec![Operation::ChangeBlockType {
                        id: pos.block_id,
                        new_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                        new_properties: Some(PropertyMap::new()),
                        child_policy: ChildConversionPolicy::LiftToParent,
                    }])
                    .with_selection(Selection::Collapsed(TextPosition::new(pos.block_id, 0)))
                    .force_new_group(),
                ));
            }

            // Paragraph / Code / Toggle at offset 0: check previous sibling.
            let siblings = state.doc.children_of(block.parent_id);
            let idx = siblings.iter().position(|&id| id == pos.block_id).ok_or(
                EditorError::InvalidSelectionBlock {
                    raw_id: pos.block_id.as_u128(),
                },
            )?;

            if let Some(prev_idx) = idx.checked_sub(1) {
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
                    // Two-step safety UX: select previous non-text leaf block first.
                    return Ok(PlannedAction::StateOnly {
                        selection: Some(Selection::Block(vec![prev_id])),
                        stored_marks: None,
                    });
                }

                let join_offset = prev_block.content.len_utf8();
                return Ok(PlannedAction::Transaction(
                    TransactionPlan::new(vec![Operation::MergeBlocks {
                        target_id: prev_id,
                        source_id: pos.block_id,
                    }])
                    .with_selection(Selection::Collapsed(TextPosition::new(
                        prev_id,
                        join_offset,
                    )))
                    .force_new_group(),
                ));
            }

            // Nested first child at offset 0 -> outdent to grandparent.
            if matches!(block.parent_id, ParentId::Block(_)) {
                return Ok(PlannedAction::Transaction(plan_outdent_block(
                    state,
                    pos.block_id,
                )?));
            }

            Err(EditorError::CannotExecute {
                command: "DeleteBackward",
                reason: "cursor is already at the start of the first root block",
            })
        }
    }
}

pub fn plan_delete_forward(
    state: &EditorState,
    unit: DeleteUnit,
) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;

    match &state.selection {
        Selection::None => Err(EditorError::CannotExecute {
            command: "DeleteForward",
            reason: "no active selection",
        }),
        Selection::Block(ids) => plan_delete_selected_blocks(state, ids),
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let mut ops = Vec::new();
            let cur = append_delete_range_ops(start, end, &state.doc, &state.registry, &mut ops)?;
            if ops.is_empty() {
                return Ok(PlannedAction::StateOnly {
                    selection: Some(Selection::Collapsed(cur)),
                    stored_marks: None,
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_selection(Selection::Collapsed(cur))
                    .force_new_group(),
            ))
        }
        Selection::Collapsed(pos) => {
            let block =
                state
                    .doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;
            let total = block.content.len_utf8();
            if pos.offset < total {
                let del_end = compute_delete_forward_end(&block.content, pos.offset, unit)?;
                return Ok(PlannedAction::Transaction(
                    TransactionPlan::new(vec![Operation::DeleteText {
                        block_id: pos.block_id,
                        start: pos.offset,
                        end: del_end,
                    }])
                    .with_selection(Selection::Collapsed(*pos))
                    .force_new_group(),
                ));
            }

            // At end of block: merge next sibling if text-capable.
            let siblings = state.doc.children_of(block.parent_id);
            let idx = siblings.iter().position(|&id| id == pos.block_id).ok_or(
                EditorError::InvalidSelectionBlock {
                    raw_id: pos.block_id.as_u128(),
                },
            )?;
            if let Some(&next_id) = siblings.get(idx + 1) {
                let next_block =
                    state
                        .doc
                        .block(next_id)
                        .ok_or(EditorError::InvalidSelectionBlock {
                            raw_id: next_id.as_u128(),
                        })?;
                let next_def = state.registry.get(&next_block.block_type).ok_or_else(|| {
                    EditorError::SelectionCapabilityInvalid {
                        type_id: next_block.block_type.as_str().to_owned(),
                    }
                })?;
                if next_def.text_capability == TextCapability::None {
                    return Ok(PlannedAction::StateOnly {
                        selection: Some(Selection::Block(vec![next_id])),
                        stored_marks: None,
                    });
                }
                return Ok(PlannedAction::Transaction(
                    TransactionPlan::new(vec![Operation::MergeBlocks {
                        target_id: pos.block_id,
                        source_id: next_id,
                    }])
                    .with_selection(Selection::Collapsed(*pos))
                    .force_new_group(),
                ));
            }

            Err(EditorError::CannotExecute {
                command: "DeleteForward",
                reason: "cursor is at the end of the last sibling",
            })
        }
    }
}

pub fn plan_delete_selected_blocks(
    state: &EditorState,
    ids: &[BlockId],
) -> Result<PlannedAction, EditorError> {
    plan_delete_selected_blocks_inner(state, ids, None)
}

pub fn plan_delete_selected_blocks_with_id_gen(
    state: &EditorState,
    ids: &[BlockId],
    id_gen: &mut dyn IdGenerator,
) -> Result<PlannedAction, EditorError> {
    plan_delete_selected_blocks_inner(state, ids, Some(id_gen))
}

fn plan_delete_selected_blocks_inner(
    state: &EditorState,
    ids: &[BlockId],
    id_gen: Option<&mut dyn IdGenerator>,
) -> Result<PlannedAction, EditorError> {
    if ids.is_empty() {
        return Err(EditorError::CannotExecute {
            command: "DeleteSelectionOrBlock",
            reason: "empty block selection",
        });
    }
    let mut deleting_all = std::collections::HashSet::new();
    let mut ops = Vec::with_capacity(ids.len() + 1);
    for &id in ids {
        if deleting_all.contains(&id) {
            continue;
        }
        if state.doc.block(id).is_some() {
            for sub in state.doc.collect_subtree_ids_preorder(id) {
                deleting_all.insert(sub);
            }
            ops.push(Operation::DeleteBlock {
                id,
                policy: DeletePolicy::Cascade,
            });
        }
    }
    if ops.is_empty() {
        return Err(EditorError::InvalidSelectionBlock {
            raw_id: ids[0].as_u128(),
        });
    }

    // RC-14: Ensure the document never strands with 0 root blocks after deleting everything.
    let all_roots_deleted = !state.doc.root_block_ids().is_empty()
        && state
            .doc
            .root_block_ids()
            .iter()
            .all(|rid| deleting_all.contains(rid));

    if all_roots_deleted {
        let fresh_id = id_gen.map(|g| g.next_block_id());
        ops.push(Operation::InsertBlock {
            parent: ParentId::Root,
            after_sibling: None,
            block: NewBlock {
                id: fresh_id,
                block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                content: RichText::empty(),
                properties: Some(PropertyMap::new()),
            },
        });
        let mut plan = TransactionPlan::new(ops)
            .with_kind(ravz_doc::kernel::TransactionKind::BlockDelete)
            .force_new_group();
        if let Some(fid) = fresh_id {
            plan = plan.with_selection(Selection::Collapsed(TextPosition::new(fid, 0)));
        }
        return Ok(PlannedAction::Transaction(plan));
    }

    // `selection_after` omitted so `PositionMap` maps cleanly to surviving adjacent block.
    Ok(PlannedAction::Transaction(
        TransactionPlan::new(ops)
            .with_kind(ravz_doc::kernel::TransactionKind::BlockDelete)
            .force_new_group(),
    ))
}
