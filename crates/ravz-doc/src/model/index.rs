use std::collections::HashMap;

use crate::model::block::Block;
use crate::model::ids::{BlockId, ParentId};

/// Derived ordered parent-to-children index (`STR-003`).
///
/// Never persisted as dual canonical truth; deterministically rebuildable from `blocks`.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ChildrenIndex {
    by_parent: HashMap<ParentId, Vec<BlockId>>,
}

impl ChildrenIndex {
    #[must_use]
    pub fn new() -> Self {
        Self {
            by_parent: HashMap::new(),
        }
    }

    /// Deterministically rebuilds the entire child index from canonical `blocks` (`STR-003`).
    #[must_use]
    pub fn rebuild_from(blocks: &HashMap<BlockId, Block>) -> Self {
        let mut by_parent: HashMap<ParentId, Vec<BlockId>> = HashMap::new();
        for (&id, block) in blocks {
            by_parent.entry(block.parent_id).or_default().push(id);
        }
        for list in by_parent.values_mut() {
            sort_sibling_ids(list, blocks);
        }
        by_parent.retain(|_, list| !list.is_empty());
        Self { by_parent }
    }

    /// Returns ordered direct child [`BlockId`]s for `parent`.
    #[must_use]
    pub fn children_of(&self, parent: ParentId) -> &[BlockId] {
        self.by_parent.get(&parent).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn as_map(&self) -> &HashMap<ParentId, Vec<BlockId>> {
        &self.by_parent
    }

    /// Inserts `block_id` into `parent`'s sorted child list using `(PositionKey, BlockId)` order.
    pub fn insert_sorted(
        &mut self,
        parent: ParentId,
        block_id: BlockId,
        blocks: &HashMap<BlockId, Block>,
    ) {
        let list = self.by_parent.entry(parent).or_default();
        if let Some(target_block) = blocks.get(&block_id) {
            let pos = list
                .binary_search_by(|&existing_id| {
                    if let Some(existing) = blocks.get(&existing_id) {
                        existing.position.cmp_with_tiebreak(
                            existing_id,
                            &target_block.position,
                            block_id,
                        )
                    } else {
                        existing_id.cmp(&block_id)
                    }
                })
                .unwrap_or_else(|insert_at| insert_at);
            list.insert(pos, block_id);
        } else {
            list.push(block_id);
        }
    }

    /// Removes `block_id` from `parent`'s child list and prunes empty parent buckets.
    pub fn remove_from_parent(&mut self, parent: ParentId, block_id: BlockId) {
        let mut became_empty = false;
        if let Some(list) = self.by_parent.get_mut(&parent) {
            if let Some(pos) = list.iter().position(|&id| id == block_id) {
                list.remove(pos);
            }
            became_empty = list.is_empty();
        }
        if became_empty {
            self.by_parent.remove(&parent);
        }
    }

    /// Removes any bucket where `parent` itself was deleted.
    pub fn remove_parent_bucket(&mut self, parent: ParentId) {
        self.by_parent.remove(&parent);
    }

    /// Re-sorts only a single `parent`'s direct children in place.
    pub fn resort_parent(&mut self, parent: ParentId, blocks: &HashMap<BlockId, Block>) {
        if let Some(list) = self.by_parent.get_mut(&parent) {
            sort_sibling_ids(list, blocks);
        }
    }

    /// Snapshots only the child ID list for `parent` (`O(siblings)`).
    #[must_use]
    pub fn snapshot_parent(&self, parent: ParentId) -> Option<Vec<BlockId>> {
        self.by_parent.get(&parent).cloned()
    }

    /// Restores or removes the child ID list for `parent` in place (`O(siblings)`).
    pub fn set_parent_children(&mut self, parent: ParentId, children: Option<Vec<BlockId>>) {
        match children {
            Some(list) if !list.is_empty() => {
                self.by_parent.insert(parent, list);
            }
            _ => {
                self.by_parent.remove(&parent);
            }
        }
    }
}

pub(crate) fn sort_sibling_ids(ids: &mut [BlockId], blocks: &HashMap<BlockId, Block>) {
    ids.sort_by(|&a, &b| match (blocks.get(&a), blocks.get(&b)) {
        (Some(ba), Some(bb)) => ba.position.cmp_with_tiebreak(a, &bb.position, b),
        _ => a.cmp(&b),
    });
}
