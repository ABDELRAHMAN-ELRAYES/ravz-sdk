use crate::richtext::RichText;

use crate::model::block::{Block, PropertyMap};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, ParentId};
use crate::ordering::PositionKey;
use crate::schema::BlockRegistry;

use super::{Document, MAX_NESTING_DEPTH};

impl Document {
    /// Snapshots only `parent`'s direct child ID list (`O(siblings)`).
    #[must_use]
    pub fn snapshot_parent_children(&self, parent: ParentId) -> Option<Vec<BlockId>> {
        self.children_index.snapshot_parent(parent)
    }

    /// Raw journal rollback primitive: restores a single block slot without touching other blocks.
    pub fn restore_block_raw(&mut self, id: BlockId, record: Option<Block>) {
        match record {
            Some(b) => {
                self.blocks.insert(id, b);
            }
            None => {
                self.blocks.remove(&id);
            }
        }
    }

    /// Raw journal rollback primitive: restores a single parent's child list.
    pub fn restore_parent_children_raw(
        &mut self,
        parent: ParentId,
        children: Option<Vec<BlockId>>,
    ) {
        self.children_index.set_parent_children(parent, children);
    }

    /// Raw journal rollback primitive: restores membership in `deleted_block_ids`.
    pub fn set_deleted_flag_raw(&mut self, id: BlockId, deleted: bool) {
        if deleted {
            self.deleted_block_ids.insert(id);
        } else {
            self.deleted_block_ids.remove(&id);
        }
    }

    /// Raw journal rollback primitive: snapshots preserved `block_extras` for `id`.
    #[must_use]
    pub fn snapshot_block_extras(&self, id: BlockId) -> Option<PropertyMap> {
        self.block_extras.get(&id).cloned()
    }

    /// Raw journal rollback primitive: restores preserved `block_extras` for `id`.
    pub fn restore_block_extras_raw(&mut self, id: BlockId, extras: Option<PropertyMap>) {
        match extras {
            Some(map) if !map.is_empty() => {
                self.block_extras.insert(id, map);
            }
            _ => {
                self.block_extras.remove(&id);
            }
        }
    }

    /// Inserts an already-positioned [`Block`] (used for journal rollback and inverse undo/redo).
    ///
    /// When `unretire_if_deleted` is `true`, removes `block.id` from `deleted_block_ids` if present;
    /// otherwise rejects previously deleted IDs with `ID-DUPLICATE-BLOCK`.
    pub fn insert_positioned_block(
        &mut self,
        mut block: Block,
        unretire_if_deleted: bool,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        if block.id.as_u128() == 0 {
            return Err(DocumentError::ZeroReservedId { kind: "BlockId" });
        }
        if self.blocks.contains_key(&block.id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: block.id.as_u128(),
            });
        }
        if !unretire_if_deleted && self.deleted_block_ids.contains(&block.id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: block.id.as_u128(),
            });
        }

        PositionKey::validate_str(block.position.as_str())?;
        block.content.normalize();
        registry.validate_block(&block)?;

        let parent_depth = match block.parent_id {
            ParentId::Root => 0usize,
            ParentId::Block(pid) => {
                if pid == block.id {
                    return Err(DocumentError::CycleDetected {
                        block_id: block.id.as_u128(),
                        target_parent_id: pid.as_u128(),
                    });
                }
                let parent_block = self.blocks.get(&pid).ok_or(DocumentError::MissingParent {
                    block_id: block.id.as_u128(),
                    missing_parent_id: pid.as_u128(),
                })?;
                registry.validate_parent_child(
                    pid.as_u128(),
                    &parent_block.block_type,
                    &block.block_type,
                )?;
                self.nesting_depth(pid)?
            }
        };

        if parent_depth + 1 > MAX_NESTING_DEPTH {
            return Err(DocumentError::MaxDepthExceeded {
                block_id: block.id.as_u128(),
                max_depth: MAX_NESTING_DEPTH,
            });
        }

        if unretire_if_deleted {
            self.deleted_block_ids.remove(&block.id);
        }
        let id = block.id;
        let parent = block.parent_id;
        self.blocks.insert(id, block);
        self.children_index.insert_sorted(parent, id, &self.blocks);
        Ok(())
    }

    /// Moves `id` to an exact `(new_parent, new_position)` pair, returning the previous placement.
    pub fn set_block_placement_exact(
        &mut self,
        id: BlockId,
        new_parent: ParentId,
        new_position: PositionKey,
        registry: &BlockRegistry,
    ) -> Result<(ParentId, PositionKey), DocumentError> {
        PositionKey::validate_str(new_position.as_str())?;
        let block = self.blocks.get(&id).ok_or(DocumentError::BlockNotFound {
            raw_id: id.as_u128(),
        })?;
        let old_parent = block.parent_id;
        let old_position = block.position.clone();
        let block_type = block.block_type.clone();

        let new_parent_depth = match new_parent {
            ParentId::Root => 0usize,
            ParentId::Block(np_id) => {
                if np_id == id {
                    return Err(DocumentError::CycleDetected {
                        block_id: id.as_u128(),
                        target_parent_id: np_id.as_u128(),
                    });
                }
                let np_block = self
                    .blocks
                    .get(&np_id)
                    .ok_or(DocumentError::MissingParent {
                        block_id: id.as_u128(),
                        missing_parent_id: np_id.as_u128(),
                    })?;
                let mut cursor = np_block.parent_id;
                while let ParentId::Block(anc_id) = cursor {
                    if anc_id == id {
                        return Err(DocumentError::CycleDetected {
                            block_id: id.as_u128(),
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

        let subtree_height = self.subtree_below_depth(id);
        if new_parent_depth + 1 + subtree_height > MAX_NESTING_DEPTH {
            return Err(DocumentError::MaxDepthExceeded {
                block_id: id.as_u128(),
                max_depth: MAX_NESTING_DEPTH,
            });
        }

        self.children_index.remove_from_parent(old_parent, id);
        if let Some(b) = self.blocks.get_mut(&id) {
            b.parent_id = new_parent;
            b.position = new_position;
        }
        self.children_index
            .insert_sorted(new_parent, id, &self.blocks);
        Ok((old_parent, old_position))
    }

    /// Replaces the entire [`PropertyMap`] of `id` after schema validation, returning the old map.
    pub fn replace_properties_exact(
        &mut self,
        id: BlockId,
        properties: PropertyMap,
        registry: &BlockRegistry,
    ) -> Result<PropertyMap, DocumentError> {
        let current = self.blocks.get(&id).ok_or(DocumentError::BlockNotFound {
            raw_id: id.as_u128(),
        })?;
        let mut candidate = current.clone();
        candidate.properties = properties;
        registry.validate_block(&candidate)?;
        let old = std::mem::replace(
            &mut self
                .blocks
                .get_mut(&id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: id.as_u128(),
                })?
                .properties,
            candidate.properties,
        );
        Ok(old)
    }

    /// Replaces the [`RichText`] content of `id` after normalization and schema validation,
    /// returning the previous content.
    pub fn replace_block_content(
        &mut self,
        id: BlockId,
        mut content: RichText,
        registry: &BlockRegistry,
    ) -> Result<RichText, DocumentError> {
        let current = self.blocks.get(&id).ok_or(DocumentError::BlockNotFound {
            raw_id: id.as_u128(),
        })?;
        if registry.get(&current.block_type).is_none()
            && registry.unknown_block_policy() == crate::schema::UnknownBlockPolicy::PreserveInert
            && !current.block_type.as_str().starts_with("core.")
        {
            return Err(DocumentError::OpaqueBlockEdit {
                block_id: id.as_u128(),
                type_id: current.block_type.as_str().to_owned(),
            });
        }
        content.normalize();
        let mut candidate = current.clone();
        candidate.content = content;
        registry.validate_block(&candidate)?;
        let old = std::mem::replace(
            &mut self
                .blocks
                .get_mut(&id)
                .ok_or(DocumentError::BlockNotFound {
                    raw_id: id.as_u128(),
                })?
                .content,
            candidate.content,
        );
        Ok(old)
    }

    /// Reinstates a previously deleted block with its exact `Block` record and placement,
    /// removing `block.id` from `deleted_block_ids` (used by transaction undo/redo).
    pub fn restore_block_unretired(
        &mut self,
        block: Block,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        self.insert_positioned_block(block, true, registry)
    }
}
