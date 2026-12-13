use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, ParentId};
use crate::ordering::PositionKey;

use super::Document;

impl Document {
    /// Rebalances direct children of `parent` in place, assigning evenly spaced fresh base-62
    /// [`PositionKey`]s without touching any other parent in the document (`ORD-003`).
    pub fn rebalance_children(&mut self, parent: ParentId) {
        let sibling_ids: Vec<BlockId> = self.children_of(parent).to_vec();
        if sibling_ids.is_empty() {
            return;
        }
        let fresh_keys = PositionKey::rebalance_keys(sibling_ids.len());
        for (id, key) in sibling_ids.into_iter().zip(fresh_keys) {
            if let Some(block) = self.blocks.get_mut(&id) {
                block.position = key;
            }
        }
        self.children_index.resort_parent(parent, &self.blocks);
    }

    /// Locates `sib_id` inside a sorted sibling slice using `O(log N)` binary search on
    /// `(PositionKey, BlockId)`, falling back to linear scan only if the index is unsorted.
    pub(crate) fn find_sibling_index(
        &self,
        siblings: &[BlockId],
        sib_id: BlockId,
    ) -> Option<usize> {
        if let Some(target) = self.blocks.get(&sib_id) {
            if let Ok(idx) =
                siblings.binary_search_by(|&other_id| match self.blocks.get(&other_id) {
                    Some(ob) => ob
                        .position
                        .cmp_with_tiebreak(other_id, &target.position, sib_id),
                    None => std::cmp::Ordering::Less,
                })
            {
                return Some(idx);
            }
        }
        siblings.iter().position(|&id| id == sib_id)
    }

    fn try_compute_position_under(
        &self,
        parent: ParentId,
        after_sibling: Option<BlockId>,
    ) -> Result<Option<PositionKey>, DocumentError> {
        let siblings = self.children_of(parent);
        match after_sibling {
            None => {
                let first_key = siblings
                    .first()
                    .and_then(|id| self.blocks.get(id))
                    .map(|b| &b.position);
                Ok(PositionKey::between(None, first_key))
            }
            Some(sib_id) => {
                let pos = self.find_sibling_index(siblings, sib_id).ok_or(
                    DocumentError::BlockNotFound {
                        raw_id: sib_id.as_u128(),
                    },
                )?;
                let left_key = siblings
                    .get(pos)
                    .and_then(|id| self.blocks.get(id))
                    .map(|b| &b.position);
                let right_key = siblings
                    .get(pos + 1)
                    .and_then(|id| self.blocks.get(id))
                    .map(|b| &b.position);
                Ok(PositionKey::between(left_key, right_key))
            }
        }
    }

    /// Computes a [`PositionKey`] for inserting under `parent` immediately after `after_sibling`
    /// (`None` = prepend at start; `Some(sib)` = insert right after `sib`).
    ///
    /// If `PositionKey::between` hits key length bounds or adjacent-key exhaustion, triggers a
    /// localized `rebalance_children(parent)` and retries deterministically (`ORD-003`).
    pub(crate) fn allocate_position_under(
        &mut self,
        parent: ParentId,
        after_sibling: Option<BlockId>,
    ) -> Result<PositionKey, DocumentError> {
        if let Some(key) = self.try_compute_position_under(parent, after_sibling)? {
            return Ok(key);
        }

        self.rebalance_children(parent);
        if let Some(key) = self.try_compute_position_under(parent, after_sibling)? {
            return Ok(key);
        }

        Ok(PositionKey::initial())
    }

    /// Checks whether inserting under `parent` after `after_sibling` would trigger a localized
    /// sibling rebalance (`ORD-003`), allowing `RollbackJournal` to snapshot sibling `PositionKey`s first.
    pub fn will_rebalance_on_insert(
        &self,
        parent: ParentId,
        after_sibling: Option<BlockId>,
    ) -> Result<bool, DocumentError> {
        Ok(self
            .try_compute_position_under(parent, after_sibling)?
            .is_none())
    }
}
