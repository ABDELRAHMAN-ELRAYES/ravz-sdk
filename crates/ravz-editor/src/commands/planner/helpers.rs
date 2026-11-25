use std::collections::HashSet;

use ravz_doc::kernel::{Operation, Selection, TextPosition};
use ravz_doc::richtext::RichText;
use ravz_doc::{
    Block, BlockId, BlockTypeId, DocumentError, IdGenerator, NewBlock, ParentId, PositionKey,
    PropertyMap, TextCapability, UnknownBlockPolicy,
};

use crate::error::EditorError;
use crate::selection::{ordered_range_endpoints, validate_selection};
use crate::state::EditorState;

pub(in crate::commands) struct ProbeIdGen {
    next: u128,
}

impl ProbeIdGen {
    pub const fn new() -> Self {
        Self {
            next: u128::MAX - 1_000_000,
        }
    }
}

impl IdGenerator for ProbeIdGen {
    fn next_block_id(&mut self) -> BlockId {
        let cur = self.next;
        self.next = self.next.saturating_add(1);
        BlockId::new(cur).unwrap_or(BlockId::MIN)
    }
    fn next_document_id(&mut self) -> ravz_doc::DocumentId {
        ravz_doc::DocumentId::MIN
    }
}

pub(super) fn resolve_anchor_sibling(
    state: &EditorState,
    explicit_target: Option<BlockId>,
    use_first_on_block_sel: bool,
) -> Result<(ParentId, Option<BlockId>), EditorError> {
    if let Some(tid) = explicit_target {
        let b = state
            .doc
            .block(tid)
            .ok_or(EditorError::InvalidSelectionBlock {
                raw_id: tid.as_u128(),
            })?;
        return Ok((b.parent_id, Some(tid)));
    }
    validate_selection(&state.selection, &state.doc, &state.registry)?;
    match &state.selection {
        Selection::Collapsed(pos) => {
            let b = state
                .doc
                .block(pos.block_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: pos.block_id.as_u128(),
                })?;
            Ok((b.parent_id, Some(pos.block_id)))
        }
        Selection::TextRange { anchor, focus, .. } => {
            let target_id = if use_first_on_block_sel {
                let (s, _) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
                s.block_id
            } else {
                let (_, e) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
                e.block_id
            };
            let b = state
                .doc
                .block(target_id)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: target_id.as_u128(),
                })?;
            Ok((b.parent_id, Some(target_id)))
        }
        Selection::Block(ids) => {
            let chosen = if use_first_on_block_sel {
                ids.first()
            } else {
                ids.last()
            };
            let &bid = chosen.ok_or(EditorError::InvalidSelectionBlock { raw_id: 0 })?;
            let b = state
                .doc
                .block(bid)
                .ok_or(EditorError::InvalidSelectionBlock {
                    raw_id: bid.as_u128(),
                })?;
            Ok((b.parent_id, Some(bid)))
        }
        Selection::None => {
            let sib = if use_first_on_block_sel {
                state.doc.root_block_ids().first().copied()
            } else {
                state.doc.root_block_ids().last().copied()
            };
            Ok((ParentId::Root, sib))
        }
    }
}

pub(super) fn build_validated_insert_op(
    state: &EditorState,
    parent: ParentId,
    after_sibling: Option<BlockId>,
    block_type: &BlockTypeId,
    properties: Option<&PropertyMap>,
    content: RichText,
    id_gen: &mut dyn IdGenerator,
) -> Result<(Operation, Selection), EditorError> {
    let def = state
        .registry
        .get(block_type)
        .ok_or_else(|| DocumentError::UnknownBlockType {
            type_id: block_type.as_str().to_owned(),
        })?;

    if let ParentId::Block(pid) = parent {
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

    let resolved_props = properties
        .cloned()
        .unwrap_or_else(|| def.validator.default_properties());
    let new_id = id_gen.next_block_id();
    let mut normalized_content = content;
    normalized_content.normalize();

    let candidate = Block {
        id: new_id,
        block_type: block_type.clone(),
        parent_id: parent,
        position: PositionKey::initial(),
        content: normalized_content.clone(),
        properties: resolved_props.clone(),
    };
    state.registry.validate_block(&candidate)?;

    let sel = if def.text_capability == TextCapability::None {
        Selection::Block(vec![new_id])
    } else {
        Selection::Collapsed(TextPosition::new(new_id, 0))
    };

    Ok((
        Operation::InsertBlock {
            parent,
            after_sibling,
            block: NewBlock {
                id: Some(new_id),
                block_type: block_type.clone(),
                content: normalized_content,
                properties: Some(resolved_props),
            },
        },
        sel,
    ))
}

pub(super) fn clone_subtree_ops(
    state: &EditorState,
    src_id: BlockId,
    target_parent: ParentId,
    after_sibling: Option<BlockId>,
    id_gen: &mut dyn IdGenerator,
    ops: &mut Vec<Operation>,
) -> Result<BlockId, EditorError> {
    let src = state
        .doc
        .block(src_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: src_id.as_u128(),
        })?;
    let new_id = id_gen.next_block_id();

    if state.registry.get(&src.block_type).is_some() {
        ops.push(Operation::InsertBlock {
            parent: target_parent,
            after_sibling,
            block: NewBlock {
                id: Some(new_id),
                block_type: src.block_type.clone(),
                content: src.content.clone(),
                properties: Some(src.properties.clone()),
            },
        });
    } else if state.registry.unknown_block_policy() == UnknownBlockPolicy::PreserveInert
        && !src.block_type.as_str().starts_with("core.")
    {
        // Allocate a sibling position right after `after_sibling` by computing valid PositionKey
        let siblings = state.doc.children_of(target_parent);
        let pos = match after_sibling {
            None => match siblings.first().and_then(|&fid| state.doc.block(fid)) {
                Some(fb) => PositionKey::between(None, Some(&fb.position))
                    .unwrap_or_else(PositionKey::initial),
                None => PositionKey::initial(),
            },
            Some(aid) => {
                let idx = siblings.iter().position(|&x| x == aid).unwrap_or(0);
                let left_pos = state.doc.block(aid).map(|b| &b.position);
                let right_pos = siblings
                    .get(idx + 1)
                    .and_then(|&rid| state.doc.block(rid))
                    .map(|b| &b.position);
                PositionKey::between(left_pos, right_pos).unwrap_or_else(PositionKey::initial)
            }
        };
        ops.push(Operation::InsertPositionedBlock {
            block: Block {
                id: new_id,
                block_type: src.block_type.clone(),
                parent_id: target_parent,
                position: pos,
                content: src.content.clone(),
                properties: src.properties.clone(),
            },
            unretire_if_deleted: false,
        });
    } else {
        return Err(EditorError::Document(DocumentError::UnknownBlockType {
            type_id: src.block_type.as_str().to_owned(),
        }));
    }

    let mut prev_child = None;
    for &cid in state.doc.children_of(ParentId::Block(src_id)) {
        let cloned_cid =
            clone_subtree_ops(state, cid, ParentId::Block(new_id), prev_child, id_gen, ops)?;
        prev_child = Some(cloned_cid);
    }
    Ok(new_id)
}

pub(super) fn validate_single_move_preconditions(
    state: &EditorState,
    id: BlockId,
    new_parent: ParentId,
    after_sibling: Option<BlockId>,
    moving_batch: &HashSet<BlockId>,
) -> Result<(), EditorError> {
    let block = state
        .doc
        .block(id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: id.as_u128(),
        })?;

    if let Some(sib) = after_sibling {
        if moving_batch.contains(&sib) {
            return Err(EditorError::CannotExecute {
                command: "MoveBlocks",
                reason: "afterSibling cannot be one of the blocks being moved",
            });
        }
        if !state.doc.children_of(new_parent).contains(&sib) {
            return Err(EditorError::Document(DocumentError::BlockNotFound {
                raw_id: sib.as_u128(),
            }));
        }
    }

    if let ParentId::Block(np_id) = new_parent {
        if np_id == id || moving_batch.contains(&np_id) {
            return Err(EditorError::Document(DocumentError::CycleDetected {
                block_id: id.as_u128(),
                target_parent_id: np_id.as_u128(),
            }));
        }
        let np_block = state
            .doc
            .block(np_id)
            .ok_or(EditorError::InvalidSelectionBlock {
                raw_id: np_id.as_u128(),
            })?;
        let mut cursor = np_block.parent_id;
        while let ParentId::Block(anc_id) = cursor {
            if anc_id == id || moving_batch.contains(&anc_id) {
                return Err(EditorError::Document(DocumentError::CycleDetected {
                    block_id: id.as_u128(),
                    target_parent_id: np_id.as_u128(),
                }));
            }
            cursor = state
                .doc
                .block(anc_id)
                .map_or(ParentId::Root, |a| a.parent_id);
        }
        state.registry.validate_parent_child(
            np_id.as_u128(),
            &np_block.block_type,
            &block.block_type,
        )?;
    }
    Ok(())
}
