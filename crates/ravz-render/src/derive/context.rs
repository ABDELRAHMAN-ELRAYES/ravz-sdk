//! Ancestor-chain context (`nesting_depth`, `list_ancestor_depth`) and incremental dependency
//! closure (`§7.1`, `ADR R10`).

use std::collections::BTreeSet;

use ravz_doc::kernel::ChangeSet;
use ravz_doc::{BlockId, Document, ParentId};

use crate::derive::list::{
    block_list_info, derive_list_item_local, derive_list_runs_for_siblings, ListItemDerived,
};
use crate::derive::table::{derive_container_table_pos, TablePos};
use crate::error::RenderError;
use crate::views::{TableSemanticsKind, ViewRegistry};

/// Derived context for a single block computed without materializing sibling render nodes (`§13.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BlockDerivedContext {
    /// 1-based nesting depth (`1` for root blocks).
    pub nesting_depth: u16,
    /// Number of list-item ancestors strictly above this block.
    pub list_ancestor_depth: u16,
    /// Derived list ordinal/marker and set coordinates if this block is a list item.
    pub list_item: Option<ListItemDerived>,
    /// Derived container-table coordinates if this block is a container table row/cell.
    pub container_table_pos: Option<TablePos>,
}

/// Computes [`BlockDerivedContext`] for `block_id` iteratively in `O(depth + local_list_run)`.
pub fn compute_block_context(
    doc: &Document,
    views: &ViewRegistry,
    block_id: BlockId,
    max_depth: usize,
) -> Result<BlockDerivedContext, RenderError> {
    let (nesting_depth, list_ancestor_depth) =
        compute_depths_for_block(doc, views, block_id, max_depth)?;
    let list_item = derive_list_item_local(doc, views, block_id, list_ancestor_depth);
    let (container_table_pos, _) = derive_container_table_pos(doc, views, block_id);
    Ok(BlockDerivedContext {
        nesting_depth,
        list_ancestor_depth,
        list_item,
        container_table_pos,
    })
}

/// Computes `(nesting_depth, list_ancestor_depth)` for `block_id` iteratively (`1` = root).
pub fn compute_depths_for_block(
    doc: &Document,
    views: &ViewRegistry,
    block_id: BlockId,
    max_depth: usize,
) -> Result<(u16, u16), RenderError> {
    let Some(start_block) = doc.block(block_id) else {
        return Err(RenderError::InvalidArgument {
            detail: format!("block {} not found in document", block_id),
        });
    };
    let mut depth = 1usize;
    let mut list_ancestors = 0u16;
    let mut current = start_block.parent_id;
    let mut steps = 0usize;

    while let ParentId::Block(pid) = current {
        steps += 1;
        depth += 1;
        if depth > max_depth || steps > doc.block_count() {
            return Err(RenderError::LimitExceeded {
                code: ravz_doc::codes::REN_020,
                limit_name: "max_depth",
                limit: max_depth,
                actual: depth,
            });
        }
        let Some(pblock) = doc.block(pid) else {
            break;
        };
        if views
            .get(&pblock.block_type)
            .and_then(|s| s.list_family)
            .is_some()
        {
            list_ancestors = list_ancestors.saturating_add(1);
        }
        current = pblock.parent_id;
    }

    Ok((u16::try_from(depth).unwrap_or(u16::MAX), list_ancestors))
}

/// Computes the complete **dependency closure** of blocks in `next_doc` whose derived attributes
/// (`marker`, `pos_in_set`, `set_size`, `nesting_depth`, `table_pos`) changed across `changes`
/// even if the block itself was not directly mutated (`§7.1`, `REN-005`, `REN-013`).
///
/// Key scaling guarantee: pure text/mark edits (`inserted_blocks`, `deleted_blocks`, `moved_blocks`,
/// `affected_parents` all empty and no kind/`start` property changes) examine **only** the edited
/// block (`O(touched)` independent of document size!).
#[must_use]
pub fn compute_dependency_closure(
    prev_doc: &Document,
    next_doc: &Document,
    views: &ViewRegistry,
    changes: &[&ChangeSet],
) -> BTreeSet<BlockId> {
    let mut closure_dirty = BTreeSet::new();
    let mut candidate_parents = BTreeSet::new();
    let mut subtree_roots_needing_depth_check = BTreeSet::new();

    for cs in changes {
        for &pid in &cs.affected_parents {
            candidate_parents.insert(pid);
        }
        for &id in &cs.inserted_blocks {
            if let Some(b) = next_doc.block(id) {
                candidate_parents.insert(b.parent_id);
            }
        }
        for &id in &cs.deleted_blocks {
            if let Some(b) = prev_doc.block(id) {
                candidate_parents.insert(b.parent_id);
            }
        }
        for &id in &cs.moved_blocks {
            if let Some(b) = prev_doc.block(id) {
                candidate_parents.insert(b.parent_id);
            }
            if let Some(b) = next_doc.block(id) {
                candidate_parents.insert(b.parent_id);
                subtree_roots_needing_depth_check.insert(id);
            }
        }
        for &id in &cs.updated_blocks {
            let prev_b = prev_doc.block(id);
            let next_b = next_doc.block(id);
            if let (Some(pb), Some(nb)) = (prev_b, next_b) {
                let kind_changed = pb.block_type != nb.block_type;
                let list_info_changed =
                    block_list_info(prev_doc, views, id) != block_list_info(next_doc, views, id);
                if kind_changed || list_info_changed {
                    candidate_parents.insert(nb.parent_id);
                    // Kind change to/from a list item changes list_ancestor_depth for descendants!
                    let prev_is_list = views
                        .get(&pb.block_type)
                        .and_then(|s| s.list_family)
                        .is_some();
                    let next_is_list = views
                        .get(&nb.block_type)
                        .and_then(|s| s.list_family)
                        .is_some();
                    if prev_is_list != next_is_list {
                        subtree_roots_needing_depth_check.insert(id);
                    }
                }
                // ContainerTable header flag change affects child rows/cells
                if views.get(&nb.block_type).and_then(|s| s.table_semantics)
                    == Some(TableSemanticsKind::ContainerTable)
                    && pb.properties != nb.properties
                {
                    candidate_parents.insert(ParentId::Block(id));
                    for &row_id in next_doc.children_of(ParentId::Block(id)) {
                        candidate_parents.insert(ParentId::Block(row_id));
                    }
                }
            }
        }
    }

    // 1. Expand moved or list-retagged subtrees whose descendants' nesting_depth or marker.style changed.
    for root_id in subtree_roots_needing_depth_check {
        for desc_id in next_doc.collect_subtree_ids_preorder(root_id) {
            if prev_doc.block(desc_id).is_some() {
                let prev_depths =
                    compute_depths_for_block(prev_doc, views, desc_id, usize::MAX).ok();
                let next_depths =
                    compute_depths_for_block(next_doc, views, desc_id, usize::MAX).ok();
                if prev_depths != next_depths {
                    closure_dirty.insert(desc_id);
                    // If list_ancestor_depth changed on a parent, its list children also changed marker style.
                    candidate_parents.insert(ParentId::Block(desc_id));
                }
            }
        }
    }

    // 2. For every candidate parent, compare derived list items and container-table coords before vs after.
    for parent in candidate_parents {
        let next_list_anc = match parent {
            ParentId::Root => 0,
            ParentId::Block(pid) => {
                if next_doc.block(pid).is_none() {
                    continue;
                }
                let (_, anc) =
                    compute_depths_for_block(next_doc, views, pid, usize::MAX).unwrap_or((1, 0));
                let self_is_list = next_doc
                    .block(pid)
                    .and_then(|b| views.get(&b.block_type))
                    .and_then(|s| s.list_family)
                    .is_some();
                if self_is_list {
                    anc.saturating_add(1)
                } else {
                    anc
                }
            }
        };
        let prev_list_anc = match parent {
            ParentId::Root => 0,
            ParentId::Block(pid) => {
                if prev_doc.block(pid).is_none() {
                    next_list_anc
                } else {
                    let (_, anc) = compute_depths_for_block(prev_doc, views, pid, usize::MAX)
                        .unwrap_or((1, 0));
                    let self_is_list = prev_doc
                        .block(pid)
                        .and_then(|b| views.get(&b.block_type))
                        .and_then(|s| s.list_family)
                        .is_some();
                    if self_is_list {
                        anc.saturating_add(1)
                    } else {
                        anc
                    }
                }
            }
        };

        let prev_runs = derive_list_runs_for_siblings(prev_doc, views, parent, prev_list_anc);
        let next_runs = derive_list_runs_for_siblings(next_doc, views, parent, next_list_anc);

        for &child_id in next_doc.children_of(parent) {
            if prev_doc.block(child_id).is_none() {
                continue;
            }
            if prev_runs.get(&child_id) != next_runs.get(&child_id) {
                closure_dirty.insert(child_id);
            }
            let (prev_tbl, _) = derive_container_table_pos(prev_doc, views, child_id);
            let (next_tbl, _) = derive_container_table_pos(next_doc, views, child_id);
            if prev_tbl != next_tbl {
                closure_dirty.insert(child_id);
                // If a ContainerRow changed row_index/row_count, its child cells also changed TablePos!
                for &cell_id in next_doc.children_of(ParentId::Block(child_id)) {
                    if prev_doc.block(cell_id).is_some() {
                        closure_dirty.insert(cell_id);
                    }
                }
            }
        }
    }

    closure_dirty
}
