//! Foreign-origin history rebasing (`HIS-003` / Section 13.4).
//!
//! Maps user undo/redo [`HistoryEntry`] operations and selections across foreign (`Remote`)
//! [`PositionMap`] steps so `undo()` never reverses a remote peer's work. Operations whose target
//! blocks or text spans were deleted by the foreign change are dropped cleanly and reported.

use ravz_doc::kernel::{Bias, CoalesceHint, MappedPosition, Operation, PositionMap, TextPosition};
use ravz_doc::{BlockRegistry, Document, ParentId};

use crate::history::entry::HistoryEntry;
use crate::history::stack::HistoryStack;

/// Rebases every entry in `stack` (both `undo` and `redo`) through a foreign transaction's `map`,
/// returning the total number of individual operations dropped due to foreign deletion conflicts.
pub fn rebase_history_stack(
    stack: &mut HistoryStack,
    map: &PositionMap,
    doc: &Document,
    registry: &BlockRegistry,
) -> usize {
    if map.is_empty() {
        return 0;
    }

    let (undo_entries, redo_entries) = stack.take_entries_for_rebase();
    let mut dropped_ops = 0usize;

    let rebased_undo: Vec<HistoryEntry> = undo_entries
        .into_iter()
        .filter_map(|entry| rebase_entry(entry, map, doc, registry, &mut dropped_ops))
        .collect();
    let rebased_redo: Vec<HistoryEntry> = redo_entries
        .into_iter()
        .filter_map(|entry| rebase_entry(entry, map, doc, registry, &mut dropped_ops))
        .collect();

    stack.restore_rebased_entries(rebased_undo, rebased_redo);
    dropped_ops
}

fn rebase_entry(
    mut entry: HistoryEntry,
    map: &PositionMap,
    doc: &Document,
    registry: &BlockRegistry,
    dropped_ops: &mut usize,
) -> Option<HistoryEntry> {
    let mut new_forwards = Vec::with_capacity(entry.forward_ops.len());
    for op in entry.forward_ops {
        if let Some(rebased) = rebase_operation(op, map, doc) {
            new_forwards.push(rebased);
        } else {
            *dropped_ops += 1;
        }
    }

    let mut new_inverses = Vec::with_capacity(entry.inverse_ops.len());
    for op in entry.inverse_ops {
        if let Some(rebased) = rebase_operation(op, map, doc) {
            new_inverses.push(rebased);
        } else {
            *dropped_ops += 1;
        }
    }

    if new_forwards.is_empty() || new_inverses.is_empty() {
        return None;
    }

    entry.forward_ops = new_forwards;
    entry.inverse_ops = new_inverses;
    entry.selection_before = map.map_selection(&entry.selection_before, doc, registry);
    entry.selection_after = map.map_selection(&entry.selection_after, doc, registry);
    entry.coalesce_hint = CoalesceHint::None;
    entry.approx_bytes = HistoryEntry::compute_bytes(
        &entry.forward_ops,
        &entry.inverse_ops,
        &entry.selection_before,
        &entry.selection_after,
    );
    Some(entry)
}

/// Maps a single [`Operation`] across `map`, returning `None` if its target block or text range was
/// deleted by the foreign transaction.
#[must_use]
pub fn rebase_operation(op: Operation, map: &PositionMap, doc: &Document) -> Option<Operation> {
    match op {
        Operation::InsertText {
            block_id,
            offset,
            text,
            marks,
        } => {
            let MappedPosition::Alive(mp) =
                map.map_position(TextPosition::new(block_id, offset), Bias::Before, doc)
            else {
                return None;
            };
            Some(Operation::InsertText {
                block_id: mp.block_id,
                offset: mp.offset,
                text,
                marks,
            })
        }
        Operation::InsertRichSlice {
            block_id,
            offset,
            slice,
        } => {
            let MappedPosition::Alive(mp) =
                map.map_position(TextPosition::new(block_id, offset), Bias::Before, doc)
            else {
                return None;
            };
            Some(Operation::InsertRichSlice {
                block_id: mp.block_id,
                offset: mp.offset,
                slice,
            })
        }
        Operation::InsertInlineNode {
            block_id,
            offset,
            segment,
        } => {
            let MappedPosition::Alive(mp) =
                map.map_position(TextPosition::new(block_id, offset), Bias::Before, doc)
            else {
                return None;
            };
            Some(Operation::InsertInlineNode {
                block_id: mp.block_id,
                offset: mp.offset,
                segment,
            })
        }
        Operation::DeleteText {
            block_id,
            start,
            end,
        } => {
            let MappedPosition::Alive(ms) =
                map.map_position(TextPosition::new(block_id, start), Bias::After, doc)
            else {
                return None;
            };
            let MappedPosition::Alive(me) =
                map.map_position(TextPosition::new(block_id, end), Bias::Before, doc)
            else {
                return None;
            };
            if ms.block_id != me.block_id || ms.offset >= me.offset {
                return None;
            }
            Some(Operation::DeleteText {
                block_id: ms.block_id,
                start: ms.offset,
                end: me.offset,
            })
        }
        Operation::ReplaceRichRange {
            block_id,
            start,
            end,
            replacement,
        } => {
            let MappedPosition::Alive(ms) =
                map.map_position(TextPosition::new(block_id, start), Bias::After, doc)
            else {
                return None;
            };
            let MappedPosition::Alive(me) =
                map.map_position(TextPosition::new(block_id, end), Bias::Before, doc)
            else {
                return None;
            };
            if ms.block_id != me.block_id || ms.offset > me.offset {
                return None;
            }
            Some(Operation::ReplaceRichRange {
                block_id: ms.block_id,
                start: ms.offset,
                end: me.offset,
                replacement,
            })
        }
        Operation::ApplyMark {
            block_id,
            start,
            end,
            mark,
        } => {
            let MappedPosition::Alive(ms) =
                map.map_position(TextPosition::new(block_id, start), Bias::After, doc)
            else {
                return None;
            };
            let MappedPosition::Alive(me) =
                map.map_position(TextPosition::new(block_id, end), Bias::Before, doc)
            else {
                return None;
            };
            if ms.block_id != me.block_id || ms.offset >= me.offset {
                return None;
            }
            Some(Operation::ApplyMark {
                block_id: ms.block_id,
                start: ms.offset,
                end: me.offset,
                mark,
            })
        }
        Operation::RemoveMark {
            block_id,
            start,
            end,
            mark_kind,
        } => {
            let MappedPosition::Alive(ms) =
                map.map_position(TextPosition::new(block_id, start), Bias::After, doc)
            else {
                return None;
            };
            let MappedPosition::Alive(me) =
                map.map_position(TextPosition::new(block_id, end), Bias::Before, doc)
            else {
                return None;
            };
            if ms.block_id != me.block_id || ms.offset >= me.offset {
                return None;
            }
            Some(Operation::RemoveMark {
                block_id: ms.block_id,
                start: ms.offset,
                end: me.offset,
                mark_kind,
            })
        }
        Operation::SplitBlock {
            block_id,
            offset,
            new_block_id,
            new_block_type,
            new_properties,
            unretire_if_deleted,
        } => {
            let MappedPosition::Alive(mp) =
                map.map_position(TextPosition::new(block_id, offset), Bias::After, doc)
            else {
                return None;
            };
            Some(Operation::SplitBlock {
                block_id: mp.block_id,
                offset: mp.offset,
                new_block_id,
                new_block_type,
                new_properties,
                unretire_if_deleted,
            })
        }
        Operation::DeleteBlock { id, policy } => {
            if doc.block(id).is_none() && !doc.was_block_deleted(id) {
                return None;
            }
            Some(Operation::DeleteBlock { id, policy })
        }
        Operation::MoveBlock {
            id,
            new_parent,
            after_sibling,
        } => {
            doc.block(id)?;
            if let ParentId::Block(pid) = new_parent {
                doc.block(pid)?;
            }
            let valid_sib = after_sibling.filter(|sib| doc.block(*sib).is_some());
            Some(Operation::MoveBlock {
                id,
                new_parent,
                after_sibling: valid_sib,
            })
        }
        Operation::SetBlockPlacement {
            id,
            parent,
            position,
        } => {
            doc.block(id)?;
            if let ParentId::Block(pid) = parent {
                doc.block(pid)?;
            }
            Some(Operation::SetBlockPlacement {
                id,
                parent,
                position,
            })
        }
        Operation::MergeBlocks {
            target_id,
            source_id,
        } => {
            if doc.block(target_id).is_none() && doc.block(source_id).is_none() {
                return None;
            }
            Some(Operation::MergeBlocks {
                target_id,
                source_id,
            })
        }
        Operation::ChangeBlockType {
            id,
            new_type,
            new_properties,
            child_policy,
        } => {
            doc.block(id)?;
            Some(Operation::ChangeBlockType {
                id,
                new_type,
                new_properties,
                child_policy,
            })
        }
        Operation::UpdateProperties { id, patch } => {
            doc.block(id)?;
            Some(Operation::UpdateProperties { id, patch })
        }
        Operation::ReplaceProperties { id, properties } => {
            doc.block(id)?;
            Some(Operation::ReplaceProperties { id, properties })
        }
        Operation::InsertBlock {
            parent,
            after_sibling,
            block,
        } => {
            if let ParentId::Block(pid) = parent {
                doc.block(pid)?;
            }
            let valid_sib = after_sibling.filter(|sib| doc.block(*sib).is_some());
            Some(Operation::InsertBlock {
                parent,
                after_sibling: valid_sib,
                block,
            })
        }
        Operation::InsertPositionedBlock {
            block,
            unretire_if_deleted,
        } => {
            if let ParentId::Block(pid) = block.parent_id {
                doc.block(pid)?;
            }
            Some(Operation::InsertPositionedBlock {
                block,
                unretire_if_deleted,
            })
        }
        Operation::RestoreSubtree { subtree } => {
            if let Some(root) = subtree.blocks.first() {
                if let ParentId::Block(pid) = root.parent_id {
                    doc.block(pid)?;
                }
            }
            Some(Operation::RestoreSubtree { subtree })
        }
        Operation::RestoreBlockState {
            block,
            restored_children,
            reparented_children,
        } => {
            if let ParentId::Block(pid) = block.parent_id {
                doc.block(pid)?;
            }
            Some(Operation::RestoreBlockState {
                block,
                restored_children,
                reparented_children,
            })
        }
        Operation::UpdateDocumentMetadata { patch } => {
            Some(Operation::UpdateDocumentMetadata { patch })
        }
        Operation::ReplaceDocumentMetadata { attributes } => {
            Some(Operation::ReplaceDocumentMetadata { attributes })
        }
    }
}
