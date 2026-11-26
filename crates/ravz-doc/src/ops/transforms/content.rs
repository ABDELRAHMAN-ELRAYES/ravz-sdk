use crate::richtext::RichText;

use crate::model::block::{Block, BlockTypeId, PropertyMap, PropertyValue};
use crate::model::document::Document;
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, ParentId};
use crate::schema::{BlockRegistry, TextCapability};

use super::{ChildConversionPolicy, DeletePolicy};

impl Document {
    /// Converts `block_id` to `new_type` while preserving its stable `BlockId`.
    pub fn change_block_type(
        &mut self,
        block_id: BlockId,
        new_type: BlockTypeId,
        new_properties: Option<PropertyMap>,
        child_policy: ChildConversionPolicy,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        let current = self
            .blocks
            .get(&block_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: block_id.as_u128(),
            })?
            .clone();

        let Some(cur_def) = registry.get(&current.block_type) else {
            if registry.unknown_block_policy() == crate::schema::UnknownBlockPolicy::PreserveInert
                && !current.block_type.as_str().starts_with("core.")
            {
                return Err(DocumentError::OpaqueBlockEdit {
                    block_id: block_id.as_u128(),
                    type_id: current.block_type.as_str().to_owned(),
                });
            }
            return Err(DocumentError::UnknownBlockType {
                type_id: current.block_type.as_str().to_owned(),
            });
        };
        let new_def = registry
            .get(&new_type)
            .ok_or_else(|| DocumentError::UnknownBlockType {
                type_id: new_type.as_str().to_owned(),
            })?;

        if current.block_type != new_type && !cur_def.convertible_to.contains(&new_type) {
            return Err(DocumentError::ConversionDisallowed {
                from_type: current.block_type.as_str().to_owned(),
                to_type: new_type.as_str().to_owned(),
            });
        }

        // Check parent accepts `new_type`.
        if let ParentId::Block(pid) = current.parent_id {
            let parent_block = self.blocks.get(&pid).ok_or(DocumentError::MissingParent {
                block_id: block_id.as_u128(),
                missing_parent_id: pid.as_u128(),
            })?;
            let parent_def = registry.get(&parent_block.block_type).ok_or_else(|| {
                DocumentError::UnknownBlockType {
                    type_id: parent_block.block_type.as_str().to_owned(),
                }
            })?;
            parent_def.validate_child_type(pid.as_u128(), &new_type)?;
        }

        // Adapt text content per target `TextCapability`.
        let adapted_content = match new_def.text_capability {
            TextCapability::RichText => {
                let mut rt = current.content.clone();
                rt.normalize();
                rt
            }
            TextCapability::PlainText => current.content.into_plain_text_runs(),
            TextCapability::None => RichText::empty(),
        };

        let resolved_props =
            new_properties.unwrap_or_else(|| new_def.validator.default_properties());

        let candidate = Block {
            id: block_id,
            block_type: new_type.clone(),
            parent_id: current.parent_id,
            position: current.position.clone(),
            content: adapted_content,
            properties: resolved_props,
        };
        registry.validate_block(&candidate)?;

        // Validate / plan child handling before mutating.
        let direct_children: Vec<BlockId> = self.children_of(ParentId::Block(block_id)).to_vec();
        let mut incompatible_children = Vec::new();
        for &cid in &direct_children {
            if let Some(ch) = self.blocks.get(&cid) {
                if new_def
                    .validate_child_type(block_id.as_u128(), &ch.block_type)
                    .is_err()
                {
                    incompatible_children.push(cid);
                }
            }
        }

        if !incompatible_children.is_empty() {
            match child_policy {
                ChildConversionPolicy::RejectIfDisallowed => {
                    if let Some(&first_bad) = incompatible_children.first() {
                        if let Some(ch) = self.blocks.get(&first_bad) {
                            new_def.validate_child_type(block_id.as_u128(), &ch.block_type)?;
                        }
                    }
                }
                ChildConversionPolicy::LiftToParent => {
                    if let ParentId::Block(gp_id) = current.parent_id {
                        let gp = self
                            .blocks
                            .get(&gp_id)
                            .ok_or(DocumentError::MissingParent {
                                block_id: block_id.as_u128(),
                                missing_parent_id: gp_id.as_u128(),
                            })?;
                        let gp_def = registry.get(&gp.block_type).ok_or_else(|| {
                            DocumentError::UnknownBlockType {
                                type_id: gp.block_type.as_str().to_owned(),
                            }
                        })?;
                        for &cid in &direct_children {
                            if let Some(ch) = self.blocks.get(&cid) {
                                gp_def.validate_child_type(gp_id.as_u128(), &ch.block_type)?;
                            }
                        }
                    }
                    // Lift all direct children right after `block_id` under `current.parent_id`.
                    let mut prev_sib = Some(block_id);
                    for cid in direct_children {
                        self.children_index
                            .remove_from_parent(ParentId::Block(block_id), cid);
                        let lifted_key =
                            self.allocate_position_under(current.parent_id, prev_sib)?;
                        if let Some(ch) = self.blocks.get_mut(&cid) {
                            ch.parent_id = current.parent_id;
                            ch.position = lifted_key;
                        }
                        self.children_index
                            .insert_sorted(current.parent_id, cid, &self.blocks);
                        prev_sib = Some(cid);
                    }
                }
                ChildConversionPolicy::CascadeDelete => {
                    for cid in direct_children {
                        let _ = self.remove_block(cid, DeletePolicy::Cascade, registry)?;
                    }
                }
            }
        }

        // Preserve latest position of `block_id` in case `LiftToParent` triggered sibling rebalance!
        let preserved_pos = self
            .blocks
            .get(&block_id)
            .map_or(candidate.position.clone(), |b| b.position.clone());

        self.blocks.insert(
            block_id,
            Block {
                position: preserved_pos,
                ..candidate
            },
        );
        Ok(())
    }

    /// Patches properties on `block_id` (`PropertyValue::Null` removes optional keys) and validates
    /// against `PropertyValidator` before mutating (`SCH-INVALID-PROPERTY`).
    pub fn update_properties(
        &mut self,
        block_id: BlockId,
        patch: PropertyMap,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        let current = self
            .blocks
            .get(&block_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: block_id.as_u128(),
            })?;

        let mut updated_props = current.properties.clone();
        for (key, value) in patch {
            if value == PropertyValue::Null {
                updated_props.remove(&key);
            } else {
                updated_props.insert(key, value);
            }
        }

        let mut candidate = current.clone();
        candidate.properties = updated_props;
        registry.validate_block(&candidate)?;

        if let Some(block_mut) = self.blocks.get_mut(&block_id) {
            block_mut.properties = candidate.properties;
        }
        Ok(())
    }

    /// Replaces the `RichText` content of `block_id`, normalizing runs and validating against the
    /// block's `TextCapability` and URL rules before mutating.
    pub fn update_block_content(
        &mut self,
        block_id: BlockId,
        mut content: RichText,
        registry: &BlockRegistry,
    ) -> Result<(), DocumentError> {
        let current = self
            .blocks
            .get(&block_id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: block_id.as_u128(),
            })?;
        if registry.get(&current.block_type).is_none()
            && registry.unknown_block_policy() == crate::schema::UnknownBlockPolicy::PreserveInert
            && !current.block_type.as_str().starts_with("core.")
        {
            return Err(DocumentError::OpaqueBlockEdit {
                block_id: block_id.as_u128(),
                type_id: current.block_type.as_str().to_owned(),
            });
        }
        content.normalize();
        let mut candidate = current.clone();
        candidate.content = content;
        registry.validate_block(&candidate)?;

        if let Some(block_mut) = self.blocks.get_mut(&block_id) {
            block_mut.content = candidate.content;
        }
        Ok(())
    }

    /// Patches document-level metadata (`PropertyValue::Null` removes keys) and returns the old map.
    pub fn update_document_metadata(&mut self, patch: PropertyMap) -> PropertyMap {
        let old = self.metadata.attributes.clone();
        for (k, v) in patch {
            if v == PropertyValue::Null {
                self.metadata.attributes.remove(&k);
            } else {
                self.metadata.attributes.insert(k, v);
            }
        }
        old
    }

    /// Replaces document-level metadata completely, returning the previous map.
    pub fn replace_document_metadata(&mut self, attributes: PropertyMap) -> PropertyMap {
        std::mem::replace(&mut self.metadata.attributes, attributes)
    }

    /// Normalizes all blocks' `RichText` runs in place and deterministically rebuilds `children_index`.
    pub fn normalize(&mut self) {
        for block in self.blocks.values_mut() {
            block.content.normalize();
        }
        self.rebuild_indexes();
    }
}
