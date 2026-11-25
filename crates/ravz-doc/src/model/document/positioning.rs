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
        let try_compute = |doc: &Self| -> Result<Option<PositionKey>, DocumentError> {
            let siblings = doc.children_of(parent);
            match after_sibling {
                None => {
                    let first_key = siblings
                        .first()
                        .and_then(|id| doc.blocks.get(id))
                        .map(|b| &b.position);
                    Ok(PositionKey::between(None, first_key))
                }
                Some(sib_id) => {
                    let pos = siblings.iter().position(|&id| id == sib_id).ok_or(
                        DocumentError::BlockNotFound {
                            raw_id: sib_id.as_u128(),
                        },
                    )?;
                    let left_key = siblings
                        .get(pos)
                        .and_then(|id| doc.blocks.get(id))
                        .map(|b| &b.position);
                    let right_key = siblings
                        .get(pos + 1)
                        .and_then(|id| doc.blocks.get(id))
                        .map(|b| &b.position);
                    Ok(PositionKey::between(left_key, right_key))
                }
            }
        };

        if let Some(key) = try_compute(self)? {
            return Ok(key);
        }

        self.rebalance_children(parent);
        if let Some(key) = try_compute(self)? {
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
        let siblings = self.children_of(parent);
        match after_sibling {
            None => {
                let first_key = siblings
                    .first()
                    .and_then(|id| self.blocks.get(id))
                    .map(|b| &b.position);
                Ok(PositionKey::between(None, first_key).is_none())
            }
            Some(sib_id) => {
                let pos = siblings.iter().position(|&id| id == sib_id).ok_or(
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
                Ok(PositionKey::between(left_key, right_key).is_none())
            }
        }
    }
}
