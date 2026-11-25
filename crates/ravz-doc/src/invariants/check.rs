use std::collections::HashSet;

use crate::model::document::{Document, MAX_NESTING_DEPTH};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, ParentId};
use crate::model::index::ChildrenIndex;
use crate::ordering::PositionKey;
use crate::schema::BlockRegistry;

/// Targeted `O(touched)` invariant verification for localized transactions (`TX-002`).
///
/// Validates every surviving block in `touched_blocks` (schema, `RichText`, `PositionKey`, parent
/// acceptance, cycle & `MAX_NESTING_DEPTH`) and verifies sorted/non-duplicate `ChildrenIndex`
/// consistency for every `ParentId` in `touched_parents` without scanning unaffected blocks.
pub fn validate_targeted(
    doc: &Document,
    touched_blocks: &[BlockId],
    touched_parents: &[ParentId],
    registry: &BlockRegistry,
) -> Result<(), DocumentError> {
    if doc.id.as_u128() == 0 {
        return Err(DocumentError::ZeroReservedId { kind: "DocumentId" });
    }

    let mut seen_blocks: HashSet<BlockId> = HashSet::with_capacity(touched_blocks.len());
    let mut sorted_blocks: Vec<BlockId> = touched_blocks
        .iter()
        .copied()
        .filter(|id| seen_blocks.insert(*id))
        .collect();
    sorted_blocks.sort();

    for id in sorted_blocks {
        if id.as_u128() == 0 {
            return Err(DocumentError::ZeroReservedId { kind: "BlockId" });
        }
        let Some(block) = doc.blocks.get(&id) else {
            // Deleted block: ensure its children bucket is empty.
            if !doc.children_of(ParentId::Block(id)).is_empty() {
                return Err(DocumentError::IndexParityMismatch {
                    detail: format!("deleted block {id} still has children in index"),
                });
            }
            continue;
        };

        if doc.deleted_block_ids.contains(&id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: id.as_u128(),
            });
        }
        if block.id != id {
            return Err(DocumentError::IndexParityMismatch {
                detail: format!("map key {} != block.id {}", id, block.id),
            });
        }
        PositionKey::validate_str(block.position.as_str())?;
        registry.validate_block(block)?;

        if let ParentId::Block(parent_id) = block.parent_id {
            if parent_id == id {
                return Err(DocumentError::CycleDetected {
                    block_id: id.as_u128(),
                    target_parent_id: parent_id.as_u128(),
                });
            }
            let parent_block = doc
                .blocks
                .get(&parent_id)
                .ok_or(DocumentError::MissingParent {
                    block_id: id.as_u128(),
                    missing_parent_id: parent_id.as_u128(),
                })?;
            registry.validate_parent_child(
                parent_id.as_u128(),
                &parent_block.block_type,
                &block.block_type,
            )?;
        }

        verify_ancestry(doc, id)?;
        if !doc.children_of(block.parent_id).contains(&id) {
            return Err(DocumentError::IndexParityMismatch {
                detail: format!("block {id} missing from parent {:?} index", block.parent_id),
            });
        }
    }

    let mut seen_parents: HashSet<ParentId> = HashSet::with_capacity(touched_parents.len());
    for &parent in touched_parents {
        if !seen_parents.insert(parent) {
            continue;
        }
        let children = doc.children_of(parent);
        if let ParentId::Block(pid) = parent {
            if !doc.blocks.contains_key(&pid) && !children.is_empty() {
                return Err(DocumentError::IndexParityMismatch {
                    detail: format!("missing parent {pid} retains child entries"),
                });
            }
        }

        let mut seen_children = HashSet::with_capacity(children.len());
        let mut prev: Option<(&PositionKey, BlockId)> = None;
        for &cid in children {
            if !seen_children.insert(cid) {
                return Err(DocumentError::IndexParityMismatch {
                    detail: format!("duplicate child {cid} under {parent:?}"),
                });
            }
            let child_block = doc
                .blocks
                .get(&cid)
                .ok_or(DocumentError::IndexParityMismatch {
                    detail: format!("index references non-existent child {cid}"),
                })?;
            if child_block.parent_id != parent {
                return Err(DocumentError::IndexParityMismatch {
                    detail: format!(
                        "child {cid} parent_id {:?} != index bucket {parent:?}",
                        child_block.parent_id
                    ),
                });
            }
            if let Some((prev_pos, prev_id)) = prev {
                if prev_pos.cmp_with_tiebreak(prev_id, &child_block.position, cid)
                    != std::cmp::Ordering::Less
                {
                    return Err(DocumentError::IndexParityMismatch {
                        detail: format!("children under {parent:?} are not strictly sorted"),
                    });
                }
            }
            prev = Some((&child_block.position, cid));
        }
    }

    Ok(())
}

/// Full structural, identity, ordering, schema, rich-text, and derived-index invariant validator.
pub fn validate_document(doc: &Document, registry: &BlockRegistry) -> Result<(), DocumentError> {
    if doc.id.as_u128() == 0 {
        return Err(DocumentError::ZeroReservedId { kind: "DocumentId" });
    }

    // Sort IDs so validation error reporting is 100% deterministic across HashMap random seeds.
    let mut sorted_ids: Vec<BlockId> = doc.blocks.keys().copied().collect();
    sorted_ids.sort();

    for id in sorted_ids {
        if id.as_u128() == 0 {
            return Err(DocumentError::ZeroReservedId { kind: "BlockId" });
        }
        if doc.deleted_block_ids.contains(&id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: id.as_u128(),
            });
        }

        let Some(block) = doc.blocks.get(&id) else {
            continue;
        };

        if block.id != id {
            return Err(DocumentError::IndexParityMismatch {
                detail: format!("map key {} != block.id {}", id, block.id),
            });
        }

        // ORD-001: PositionKey validation
        PositionKey::validate_str(block.position.as_str())?;

        // SCH-001, TXT-001, TXT-005: Schema, capability, RichText normalization, and property checks
        registry.validate_block(block)?;

        // STR-001 & SCH-002: Parent existence and child acceptance
        if let ParentId::Block(parent_id) = block.parent_id {
            if parent_id == id {
                return Err(DocumentError::CycleDetected {
                    block_id: id.as_u128(),
                    target_parent_id: parent_id.as_u128(),
                });
            }
            let parent_block = doc
                .blocks
                .get(&parent_id)
                .ok_or(DocumentError::MissingParent {
                    block_id: id.as_u128(),
                    missing_parent_id: parent_id.as_u128(),
                })?;
            registry.validate_parent_child(
                parent_id.as_u128(),
                &parent_block.block_type,
                &block.block_type,
            )?;
        }

        // STR-002: Cycle and max nesting depth check
        verify_ancestry(doc, id)?;
    }

    // STR-003: Exact parity between derived `children_by_parent` and canonical `blocks`
    let expected_index = ChildrenIndex::rebuild_from(&doc.blocks);
    if doc.children_index != expected_index {
        return Err(DocumentError::IndexParityMismatch {
            detail: "children_by_parent differs from canonical rebuilt index".to_owned(),
        });
    }

    // Reachability check: if every block's ancestry reaches Root without cycle, every block is
    // visited exactly once in pre-order traversal.
    if doc.traverse_preorder().len() != doc.blocks.len() {
        return Err(DocumentError::IndexParityMismatch {
            detail: "preorder traversal count does not match active block count".to_owned(),
        });
    }

    Ok(())
}

fn verify_ancestry(doc: &Document, start_id: BlockId) -> Result<(), DocumentError> {
    let total = doc.blocks.len();
    let mut depth = 1usize;
    let mut steps = 0usize;
    let Some(start_block) = doc.blocks.get(&start_id) else {
        return Err(DocumentError::BlockNotFound {
            raw_id: start_id.as_u128(),
        });
    };
    let mut cursor = start_block.parent_id;

    // Floyd tortoise-hare + explicit step cap so cycles are always classified as `STR-CYCLE-DETECTED`
    // before triggering `STR-MAX-DEPTH`.
    let mut hare = cursor;

    while let ParentId::Block(pid) = cursor {
        if pid == start_id {
            return Err(DocumentError::CycleDetected {
                block_id: start_id.as_u128(),
                target_parent_id: pid.as_u128(),
            });
        }
        let parent = doc.blocks.get(&pid).ok_or(DocumentError::MissingParent {
            block_id: start_id.as_u128(),
            missing_parent_id: pid.as_u128(),
        })?;

        // Advance hare two steps to catch cycles whose loop does not include `start_id` within 32 steps.
        if let ParentId::Block(h1) = hare {
            if let Some(hb1) = doc.blocks.get(&h1) {
                if let ParentId::Block(h2) = hb1.parent_id {
                    if let Some(hb2) = doc.blocks.get(&h2) {
                        hare = hb2.parent_id;
                        if hare == parent.parent_id && matches!(hare, ParentId::Block(_)) {
                            return Err(DocumentError::CycleDetected {
                                block_id: start_id.as_u128(),
                                target_parent_id: pid.as_u128(),
                            });
                        }
                    } else {
                        hare = ParentId::Root;
                    }
                } else {
                    hare = ParentId::Root;
                }
            } else {
                hare = ParentId::Root;
            }
        }

        steps += 1;
        if steps > total {
            return Err(DocumentError::CycleDetected {
                block_id: start_id.as_u128(),
                target_parent_id: pid.as_u128(),
            });
        }
        depth += 1;
        cursor = parent.parent_id;
    }

    if depth > MAX_NESTING_DEPTH {
        return Err(DocumentError::MaxDepthExceeded {
            block_id: start_id.as_u128(),
            max_depth: MAX_NESTING_DEPTH,
        });
    }

    Ok(())
}

impl Document {
    /// Validates all structural, identity, ordering, schema, and rich-text invariants.
    pub fn validate(&self, registry: &BlockRegistry) -> Result<(), DocumentError> {
        validate_document(self, registry)
    }

    /// Validates invariants for only `touched_blocks` and `touched_parents` (`O(touched)`).
    pub fn validate_targeted(
        &self,
        touched_blocks: &[BlockId],
        touched_parents: &[ParentId],
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        validate_targeted(self, touched_blocks, touched_parents, registry)
    }
}
