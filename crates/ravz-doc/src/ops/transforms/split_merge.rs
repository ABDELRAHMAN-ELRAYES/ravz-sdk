use crate::model::block::{Block, BlockTypeId, PropertyValue};
use crate::model::document::Document;
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, IdGenerator, ParentId};
use crate::ordering::PositionKey;
use crate::schema::{builtin, BlockRegistry, TextCapability};

impl Document {
    /// Splits a text-bearing block at a validated UTF-8 byte boundary (`TXT-002`), preserving
    /// overlapping marks on both halves and inserting the trailing half immediately after `block_id`.
    pub fn split_block(
        &mut self,
        block_id: BlockId,
        byte_offset: usize,
        new_block_id: Option<BlockId>,
        new_type_override: Option<BlockTypeId>,
        registry: &BlockRegistry,
        id_gen: &mut dyn IdGenerator,
    ) -> Result<BlockId, DocumentError> {
        let orig = self
            .blocks
            .get(&block_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: block_id.as_u128(),
            })?;
        let Some(orig_def) = registry.get(&orig.block_type) else {
            if registry.unknown_block_policy() == crate::schema::UnknownBlockPolicy::PreserveInert
                && !orig.block_type.as_str().starts_with("core.")
            {
                return Err(DocumentError::OpaqueBlockEdit {
                    block_id: block_id.as_u128(),
                    type_id: orig.block_type.as_str().to_owned(),
                });
            }
            return Err(DocumentError::UnknownBlockType {
                type_id: orig.block_type.as_str().to_owned(),
            });
        };

        if orig_def.text_capability == TextCapability::None {
            return Err(DocumentError::TextCapabilityViolation {
                type_id: orig.block_type.as_str().to_owned(),
                reason: "cannot split a block with TextCapability::None",
            });
        }

        let target_new_type = new_type_override.unwrap_or_else(|| orig.block_type.clone());
        let new_def =
            registry
                .get(&target_new_type)
                .ok_or_else(|| DocumentError::UnknownBlockType {
                    type_id: target_new_type.as_str().to_owned(),
                })?;
        if new_def.text_capability == TextCapability::None {
            return Err(DocumentError::TextCapabilityViolation {
                type_id: target_new_type.as_str().to_owned(),
                reason: "split trailing block type must support text",
            });
        }

        let parent = orig.parent_id;
        if let ParentId::Block(pid) = parent {
            let parent_block = self.blocks.get(&pid).ok_or(DocumentError::MissingParent {
                block_id: block_id.as_u128(),
                missing_parent_id: pid.as_u128(),
            })?;
            let parent_def = registry.get(&parent_block.block_type).ok_or_else(|| {
                DocumentError::UnknownBlockType {
                    type_id: parent_block.block_type.as_str().to_owned(),
                }
            })?;
            parent_def.validate_child_type(pid.as_u128(), &target_new_type)?;
        }

        let (left_rt, mut right_rt) = orig.content.split_at(byte_offset)?;
        if new_def.text_capability == TextCapability::PlainText {
            right_rt = right_rt.into_plain_text_runs();
        }

        let minted_id = match new_block_id {
            Some(id) => id,
            None => id_gen.next_block_id(),
        };
        if minted_id.as_u128() == 0 {
            return Err(DocumentError::ZeroReservedId { kind: "BlockId" });
        }
        if self.blocks.contains_key(&minted_id) || self.deleted_block_ids.contains(&minted_id) {
            return Err(DocumentError::DuplicateBlockId {
                raw_id: minted_id.as_u128(),
            });
        }

        let new_props = if target_new_type == orig.block_type {
            let mut cloned = orig.properties.clone();
            if target_new_type.as_str() == builtin::TODO_ITEM {
                cloned.insert("checked".to_owned(), PropertyValue::Bool(false));
            }
            cloned
        } else {
            new_def.validator.default_properties()
        };

        let candidate_new = Block {
            id: minted_id,
            block_type: target_new_type,
            parent_id: parent,
            position: PositionKey::initial(),
            content: right_rt,
            properties: new_props,
        };
        registry.validate_block(&candidate_new)?;

        // Commit left half and insert right half immediately after `block_id`.
        if let Some(orig_mut) = self.blocks.get_mut(&block_id) {
            orig_mut.content = left_rt;
        }
        let pos = self.allocate_position_under(parent, Some(block_id))?;
        let inserted = Block {
            position: pos,
            ..candidate_new
        };
        self.blocks.insert(minted_id, inserted);
        self.children_index
            .insert_sorted(parent, minted_id, &self.blocks);
        Ok(minted_id)
    }

    /// Merges adjacent compatible sibling `source_id` into `target_id`, concatenating and
    /// normalizing their `RichText` content and retiring `source_id`.
    pub fn merge_blocks(
        &mut self,
        target_id: BlockId,
        source_id: BlockId,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        if target_id == source_id {
            return Err(DocumentError::IncompatibleMerge {
                target_id: target_id.as_u128(),
                source_id: source_id.as_u128(),
                reason: "cannot merge a block with itself",
            });
        }

        let target = self
            .blocks
            .get(&target_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: target_id.as_u128(),
            })?;
        let source = self
            .blocks
            .get(&source_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: source_id.as_u128(),
            })?;

        if target.parent_id != source.parent_id {
            return Err(DocumentError::IncompatibleMerge {
                target_id: target_id.as_u128(),
                source_id: source_id.as_u128(),
                reason: "blocks do not share the same parent",
            });
        }

        let siblings = self.children_of(target.parent_id);
        let target_pos = siblings.iter().position(|&id| id == target_id);
        let is_immediately_adjacent =
            target_pos.is_some_and(|idx| siblings.get(idx + 1) == Some(&source_id));
        if !is_immediately_adjacent {
            return Err(DocumentError::IncompatibleMerge {
                target_id: target_id.as_u128(),
                source_id: source_id.as_u128(),
                reason: "source block must be the immediate next sibling after target block",
            });
        }

        let Some(target_def) = registry.get(&target.block_type) else {
            if registry.unknown_block_policy() == crate::schema::UnknownBlockPolicy::PreserveInert
                && !target.block_type.as_str().starts_with("core.")
            {
                return Err(DocumentError::OpaqueBlockEdit {
                    block_id: target_id.as_u128(),
                    type_id: target.block_type.as_str().to_owned(),
                });
            }
            return Err(DocumentError::UnknownBlockType {
                type_id: target.block_type.as_str().to_owned(),
            });
        };
        let Some(source_def) = registry.get(&source.block_type) else {
            if registry.unknown_block_policy() == crate::schema::UnknownBlockPolicy::PreserveInert
                && !source.block_type.as_str().starts_with("core.")
            {
                return Err(DocumentError::OpaqueBlockEdit {
                    block_id: source_id.as_u128(),
                    type_id: source.block_type.as_str().to_owned(),
                });
            }
            return Err(DocumentError::UnknownBlockType {
                type_id: source.block_type.as_str().to_owned(),
            });
        };

        if target_def.text_capability == TextCapability::None
            || source_def.text_capability == TextCapability::None
        {
            return Err(DocumentError::IncompatibleMerge {
                target_id: target_id.as_u128(),
                source_id: source_id.as_u128(),
                reason: "cannot merge blocks with TextCapability::None",
            });
        }

        if target_def.text_capability == TextCapability::PlainText
            && !source.content.is_plain_text_compatible()
        {
            return Err(DocumentError::IncompatibleMerge {
                target_id: target_id.as_u128(),
                source_id: source_id.as_u128(),
                reason: "plain-text target cannot merge source containing inline marks or nodes",
            });
        }

        // Verify any children of `source` can be adopted by `target`.
        let source_children: Vec<BlockId> = self.children_of(ParentId::Block(source_id)).to_vec();
        for &child_id in &source_children {
            if let Some(child) = self.blocks.get(&child_id) {
                target_def
                    .validate_child_type(target_id.as_u128(), &child.block_type)
                    .map_err(|_| DocumentError::IncompatibleMerge {
                        target_id: target_id.as_u128(),
                        source_id: source_id.as_u128(),
                        reason: "target block schema cannot adopt source block's children",
                    })?;
            }
        }

        let mut merged_content = target.content.clone();
        merged_content.append(&source.content);
        let parent = target.parent_id;

        if let Some(target_mut) = self.blocks.get_mut(&target_id) {
            target_mut.content = merged_content;
        }

        // Adopt `source_children` at the end of `target`'s children in order.
        let mut last_target_child = self.children_of(ParentId::Block(target_id)).last().copied();
        for child_id in source_children {
            self.children_index
                .remove_from_parent(ParentId::Block(source_id), child_id);
            let new_key =
                self.allocate_position_under(ParentId::Block(target_id), last_target_child)?;
            if let Some(ch) = self.blocks.get_mut(&child_id) {
                ch.parent_id = ParentId::Block(target_id);
                ch.position = new_key;
            }
            self.children_index
                .insert_sorted(ParentId::Block(target_id), child_id, &self.blocks);
            last_target_child = Some(child_id);
        }

        // Remove `source_id`.
        self.children_index.remove_from_parent(parent, source_id);
        self.children_index
            .remove_parent_bucket(ParentId::Block(source_id));
        self.blocks.remove(&source_id);
        self.block_extras.remove(&source_id);
        self.deleted_block_ids.insert(source_id);
        Ok(())
    }
}
