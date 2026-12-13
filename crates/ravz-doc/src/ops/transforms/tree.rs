use crate::model::block::{Block, NewBlock};
use crate::model::document::{Document, MAX_NESTING_DEPTH};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, IdGenerator, ParentId};
use crate::ordering::PositionKey;
use crate::schema::BlockRegistry;

use super::DeletePolicy;

impl Document {
    /// Inserts a new block under `parent` immediately after `after_sibling` (`None` = prepend at start).
    ///
    /// Preconditions are validated before any state or ID mutation; on error, `self` is unchanged.
    pub fn insert_block(
        &mut self,
        parent: ParentId,
        after_sibling: Option<BlockId>,
        new_block: NewBlock,
        registry: &BlockRegistry,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<BlockId, DocumentError> {
        let def =
            registry
                .get(&new_block.block_type)
                .ok_or_else(|| DocumentError::UnknownBlockType {
                    type_id: new_block.block_type.as_str().to_owned(),
                })?;

        // Validate parent existence, child acceptance, and nesting depth.
        let parent_depth = match parent {
            ParentId::Root => 0usize,
            ParentId::Block(pid) => {
                let parent_block = self.blocks.get(&pid).ok_or(DocumentError::MissingParent {
                    block_id: new_block.id.map_or(0, BlockId::as_u128),
                    missing_parent_id: pid.as_u128(),
                })?;
                let parent_def = registry.get(&parent_block.block_type).ok_or_else(|| {
                    DocumentError::UnknownBlockType {
                        type_id: parent_block.block_type.as_str().to_owned(),
                    }
                })?;
                parent_def.validate_child_type(pid.as_u128(), &new_block.block_type)?;
                self.nesting_depth(pid)?
            }
        };

        // Validate `after_sibling` belongs to `parent` before minting or mutating.
        if let Some(sib_id) = after_sibling {
            if !self
                .blocks
                .get(&sib_id)
                .is_some_and(|b| b.parent_id == parent)
            {
                return Err(DocumentError::BlockNotFound {
                    raw_id: sib_id.as_u128(),
                });
            }
        }

        // Resolve and check non-reuse of `BlockId`.
        let block_id = match new_block.id {
            Some(explicit_id) => explicit_id,
            None => id_gen.next_block_id(),
        };
        if block_id.as_u128() == 0 {
            return Err(DocumentError::ZeroReservedId { kind: "BlockId" });
        }
        if self.blocks.contains_key(&block_id) || self.deleted_block_ids.contains(&block_id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: block_id.as_u128(),
            });
        }

        if parent_depth + 1 > MAX_NESTING_DEPTH {
            return Err(DocumentError::MaxDepthExceeded {
                block_id: block_id.as_u128(),
                max_depth: MAX_NESTING_DEPTH,
            });
        }

        let mut content = new_block.content;
        content.normalize();

        let properties = new_block
            .properties
            .unwrap_or_else(|| def.validator.default_properties());

        // Validate candidate block schema, properties, URLs, and text capability before mutating `self`.
        let temp_block = Block {
            id: block_id,
            block_type: new_block.block_type,
            parent_id: parent,
            position: PositionKey::initial(),
            content,
            properties,
        };
        registry.validate_block(&temp_block)?;

        let position = self.allocate_position_under(parent, after_sibling)?;
        let final_block = Block {
            position,
            ..temp_block
        };

        self.blocks.insert(block_id, final_block);
        self.children_index
            .insert_sorted(parent, block_id, &self.blocks);
        Ok(block_id)
    }

    /// Removes `block_id` according to `policy`, returning all removed [`Block`]s in pre-order.
    pub fn remove_block(
        &mut self,
        block_id: BlockId,
        policy: DeletePolicy,
        registry: &BlockRegistry,
    ) -> Result<Vec<Block>, DocumentError> {
        let target = self
            .blocks
            .get(&block_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: block_id.as_u128(),
            })?
            .clone();

        match policy {
            DeletePolicy::Cascade => {
                let to_remove = self.collect_subtree_preorder(block_id);
                self.children_index
                    .remove_from_parent(target.parent_id, block_id);
                let mut removed = Vec::with_capacity(to_remove.len());
                for id in to_remove {
                    self.children_index
                        .remove_parent_bucket(ParentId::Block(id));
                    if let Some(b) = self.blocks.remove(&id) {
                        self.block_extras.remove(&id);
                        self.deleted_block_ids.insert(id);
                        removed.push(b);
                    }
                }
                Ok(removed)
            }
            DeletePolicy::ReparentChildren => {
                let direct_children: Vec<BlockId> =
                    self.children_of(ParentId::Block(block_id)).to_vec();

                // Pre-validate grandparent child constraints for every lifted child.
                if let ParentId::Block(gp_id) = target.parent_id {
                    let gp_block = self
                        .blocks
                        .get(&gp_id)
                        .ok_or(DocumentError::MissingParent {
                            block_id: block_id.as_u128(),
                            missing_parent_id: gp_id.as_u128(),
                        })?;
                    for &child_id in &direct_children {
                        if let Some(child_block) = self.blocks.get(&child_id) {
                            registry.validate_parent_child(
                                gp_id.as_u128(),
                                &gp_block.block_type,
                                &child_block.block_type,
                            )?;
                        }
                    }
                }

                // Locate sibling immediately before `block_id` under `target.parent_id`.
                let parent_siblings = self.children_of(target.parent_id);
                let idx_in_parent = parent_siblings
                    .iter()
                    .position(|&id| id == block_id)
                    .unwrap_or(0);
                let mut prev_sib = idx_in_parent
                    .checked_sub(1)
                    .and_then(|i| parent_siblings.get(i).copied());

                // Remove `block_id` first from parent index and block store.
                self.children_index
                    .remove_from_parent(target.parent_id, block_id);
                self.children_index
                    .remove_parent_bucket(ParentId::Block(block_id));
                let mut removed = Vec::with_capacity(1);
                if let Some(b) = self.blocks.remove(&block_id) {
                    self.block_extras.remove(&block_id);
                    self.deleted_block_ids.insert(block_id);
                    removed.push(b);
                }

                // Insert lifted children sequentially at `block_id`'s former slot.
                for child_id in direct_children {
                    let pos_key = self.allocate_position_under(target.parent_id, prev_sib)?;
                    if let Some(child_block) = self.blocks.get_mut(&child_id) {
                        child_block.parent_id = target.parent_id;
                        child_block.position = pos_key;
                    }
                    self.children_index
                        .insert_sorted(target.parent_id, child_id, &self.blocks);
                    prev_sib = Some(child_id);
                }

                Ok(removed)
            }
        }
    }

    /// Moves `block_id` (and its subtree) under `new_parent` immediately after `after_sibling`
    /// (`None` = prepend at start of `new_parent`).
    ///
    /// Rejects self-parenting, ancestor cycles (`STR-CYCLE-DETECTED`), disallowed target parents,
    /// and depth overflow before mutating any state.
    pub fn move_block(
        &mut self,
        block_id: BlockId,
        new_parent: ParentId,
        after_sibling: Option<BlockId>,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        let block = self
            .blocks
            .get(&block_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: block_id.as_u128(),
            })?;
        let old_parent = block.parent_id;
        let block_type = block.block_type.clone();

        // 1. Cycle & target parent existence + schema validation.
        let new_parent_depth = match new_parent {
            ParentId::Root => 0usize,
            ParentId::Block(np_id) => {
                if np_id == block_id {
                    return Err(DocumentError::CycleDetected {
                        block_id: block_id.as_u128(),
                        target_parent_id: np_id.as_u128(),
                    });
                }
                let np_block = self
                    .blocks
                    .get(&np_id)
                    .ok_or(DocumentError::MissingParent {
                        block_id: block_id.as_u128(),
                        missing_parent_id: np_id.as_u128(),
                    })?;

                // Walk ancestors of `np_id` to detect moving `block_id` into any of its descendants.
                let mut cursor = np_block.parent_id;
                while let ParentId::Block(anc_id) = cursor {
                    if anc_id == block_id {
                        return Err(DocumentError::CycleDetected {
                            block_id: block_id.as_u128(),
                            target_parent_id: np_id.as_u128(),
                        });
                    }
                    let anc = self
                        .blocks
                        .get(&anc_id)
                        .ok_or(DocumentError::MissingParent {
                            block_id: np_id.as_u128(),
                            missing_parent_id: anc_id.as_u128(),
                        })?;
                    cursor = anc.parent_id;
                }

                registry.validate_parent_child(
                    np_id.as_u128(),
                    &np_block.block_type,
                    &block_type,
                )?;
                self.nesting_depth(np_id)?
            }
        };

        // 2. Validate `after_sibling` under `new_parent`.
        if let Some(sib_id) = after_sibling {
            if sib_id == block_id {
                if old_parent == new_parent {
                    return Ok(());
                }
                return Err(DocumentError::BlockNotFound {
                    raw_id: sib_id.as_u128(),
                });
            }
            if !self
                .blocks
                .get(&sib_id)
                .is_some_and(|b| b.parent_id == new_parent)
            {
                return Err(DocumentError::BlockNotFound {
                    raw_id: sib_id.as_u128(),
                });
            }
        }

        // 3. Validate max nesting depth including the entire moved subtree.
        let subtree_height = self.subtree_below_depth(block_id);
        if new_parent_depth + 1 + subtree_height > MAX_NESTING_DEPTH {
            return Err(DocumentError::MaxDepthExceeded {
                block_id: block_id.as_u128(),
                max_depth: MAX_NESTING_DEPTH,
            });
        }

        // 4. Detach from `old_parent`, compute new `PositionKey` under `new_parent`, and re-insert.
        self.children_index.remove_from_parent(old_parent, block_id);
        let new_pos = self.allocate_position_under(new_parent, after_sibling)?;
        if let Some(b) = self.blocks.get_mut(&block_id) {
            b.parent_id = new_parent;
            b.position = new_pos;
        }
        self.children_index
            .insert_sorted(new_parent, block_id, &self.blocks);
        Ok(())
    }

    pub(super) fn collect_subtree_preorder(&self, root_id: BlockId) -> Vec<BlockId> {
        let mut out = Vec::new();
        let mut stack = vec![root_id];
        while let Some(curr) = stack.pop() {
            out.push(curr);
            let children = self.children_of(ParentId::Block(curr));
            for &ch in children.iter().rev() {
                stack.push(ch);
            }
        }
        out
    }
}
