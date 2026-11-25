use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::{InlineAttrValue, InlineSegment, RichText};
use ravz_doc::{
    BlockDefinition, BlockRegistry, Document, DocumentError, IdGenerator, NewBlock, ParentId,
    PropertyMap, PropertyValue, TextCapability,
};

use crate::plugins::constraints::{DeclarativeInlineValidator, DeclarativePropertyValidator};
use crate::plugins::error::ExtensionError;
use crate::plugins::extension::Extension;

use super::{DeclarativeCommandAction, ExtensionManifest};

/// Adapter bundling a validated [`ExtensionManifest`] as a runtime [`Extension`].
#[derive(Clone, Debug)]
pub struct DeclarativeExtension {
    manifest_id: String,
    manifest: ExtensionManifest,
}

impl DeclarativeExtension {
    pub fn from_manifest(manifest: ExtensionManifest) -> Result<Self, ExtensionError> {
        manifest.validate()?;
        Ok(Self {
            manifest_id: "declarative.manifest".to_owned(),
            manifest,
        })
    }

    #[must_use]
    pub const fn manifest(&self) -> &ExtensionManifest {
        &self.manifest
    }
}

impl Extension for DeclarativeExtension {
    fn id(&self) -> &str {
        &self.manifest_id
    }

    fn register_blocks(&self, registry: &mut BlockRegistry) -> Result<(), DocumentError> {
        for blk in &self.manifest.blocks {
            registry.register(BlockDefinition {
                type_id: blk.type_id.clone(),
                text_capability: blk.text_capability,
                child_constraint: blk.child_constraint.clone(),
                convertible_to: blk.convertible_to.clone(),
                validator: Box::new(DeclarativePropertyValidator {
                    owner_type: blk.type_id.as_str().to_owned(),
                    fields: blk.properties.clone(),
                }),
            });
        }
        for inl in &self.manifest.inlines {
            registry.register_inline_validator(Box::new(DeclarativeInlineValidator {
                kind_name: inl.kind.clone(),
                attributes: inl.attributes.clone(),
            }));
        }
        Ok(())
    }

    fn custom_command_names(&self) -> Vec<String> {
        self.manifest
            .commands
            .iter()
            .map(|c| c.id.clone())
            .collect()
    }

    fn can_execute_custom_command(
        &self,
        name: &str,
        doc: &Document,
        selection: &Selection,
    ) -> bool {
        let Some(spec) = self.manifest.commands.iter().find(|c| c.id == name) else {
            return false;
        };
        match &spec.action {
            DeclarativeCommandAction::InsertBlockAfter { block_type, .. } => {
                let parent = match selection {
                    Selection::Collapsed(pos) => doc
                        .block(pos.block_id)
                        .map_or(ParentId::Root, |b| b.parent_id),
                    Selection::TextRange { focus, .. } => doc
                        .block(focus.block_id)
                        .map_or(ParentId::Root, |b| b.parent_id),
                    Selection::Block(ids) => ids
                        .last()
                        .and_then(|&id| doc.block(id))
                        .map_or(ParentId::Root, |b| b.parent_id),
                    Selection::None => ParentId::Root,
                };
                if let ParentId::Block(pid) = parent {
                    let Some(pb) = doc.block(pid) else {
                        return false;
                    };
                    if pb.block_type.as_str() == "core.toggle" {
                        return true;
                    }
                    if let Some(custom_parent) = self
                        .manifest
                        .blocks
                        .iter()
                        .find(|b| b.type_id == pb.block_type)
                    {
                        return custom_parent.child_constraint.allows_any_children()
                            && match &custom_parent.child_constraint {
                                ravz_doc::ChildConstraint::Disallowed => false,
                                ravz_doc::ChildConstraint::AnyRegistered => true,
                                ravz_doc::ChildConstraint::OnlyTypes(allowed) => {
                                    allowed.iter().any(|t| t == block_type)
                                }
                            };
                    }
                    return false;
                }
                true
            }
            DeclarativeCommandAction::InsertInlineNode { .. } => selection
                .focus_text_position()
                .and_then(|pos| doc.block(pos.block_id))
                .is_some(),
        }
    }

    fn plan_custom_command(
        &self,
        name: &str,
        doc: &Document,
        selection: &Selection,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Option<Result<TransactionPlan, String>> {
        let spec = self.manifest.commands.iter().find(|c| c.id == name)?;
        match &spec.action {
            DeclarativeCommandAction::InsertBlockAfter {
                block_type,
                properties,
            } => {
                let (parent, after) = match selection {
                    Selection::Collapsed(pos) => {
                        let parent = doc
                            .block(pos.block_id)
                            .map_or(ParentId::Root, |b| b.parent_id);
                        (parent, Some(pos.block_id))
                    }
                    Selection::TextRange { focus, .. } => {
                        let parent = doc
                            .block(focus.block_id)
                            .map_or(ParentId::Root, |b| b.parent_id);
                        (parent, Some(focus.block_id))
                    }
                    Selection::Block(ids) => {
                        let last = ids.last().copied();
                        let parent = last
                            .and_then(|id| doc.block(id))
                            .map_or(ParentId::Root, |b| b.parent_id);
                        (parent, last)
                    }
                    Selection::None => (ParentId::Root, doc.root_block_ids().last().copied()),
                };
                let new_id = id_gen.next_block_id();
                let mut merged_props = PropertyMap::new();
                if let Some(blk_spec) = self
                    .manifest
                    .blocks
                    .iter()
                    .find(|b| &b.type_id == block_type)
                {
                    for field in &blk_spec.properties {
                        if let Some(def_val) = field.default_property_value() {
                            merged_props.insert(field.name.clone(), def_val);
                        }
                    }
                }
                if let Some(props) = properties {
                    for (k, v) in props {
                        merged_props.insert(k.clone(), v.clone());
                    }
                }
                for (k, v) in args {
                    merged_props.insert(k.clone(), v.clone());
                }
                let sel = match self
                    .manifest
                    .blocks
                    .iter()
                    .find(|b| &b.type_id == block_type)
                    .map(|b| b.text_capability)
                {
                    Some(TextCapability::None) => Selection::Block(vec![new_id]),
                    _ => Selection::Collapsed(TextPosition::new(new_id, 0)),
                };
                Some(Ok(TransactionPlan::new(vec![Operation::InsertBlock {
                    parent,
                    after_sibling: after,
                    block: NewBlock {
                        id: Some(new_id),
                        block_type: block_type.clone(),
                        content: RichText::empty(),
                        properties: if merged_props.is_empty() {
                            None
                        } else {
                            Some(merged_props)
                        },
                    },
                }])
                .with_selection(sel)
                .force_new_group()))
            }
            DeclarativeCommandAction::InsertInlineNode { kind, attrs } => {
                let Some(pos) = selection.focus_text_position() else {
                    return Some(Err(
                        "custom inline command requires an active text selection".to_owned(),
                    ));
                };
                let mut merged_attrs = attrs.clone();
                for (k, v) in args {
                    match v {
                        PropertyValue::Bool(b) => {
                            merged_attrs.insert(k.clone(), InlineAttrValue::Bool(*b));
                        }
                        PropertyValue::Int(n) => {
                            merged_attrs.insert(k.clone(), InlineAttrValue::Int(*n));
                        }
                        PropertyValue::Float(f) => {
                            merged_attrs.insert(k.clone(), InlineAttrValue::Float(*f));
                        }
                        PropertyValue::String(s) => {
                            merged_attrs.insert(k.clone(), InlineAttrValue::String(s.clone()));
                        }
                        _ => {}
                    }
                }
                let new_off = pos.offset + ravz_doc::richtext::INLINE_NODE_UTF8_LEN;
                Some(Ok(TransactionPlan::new(vec![
                    Operation::InsertInlineNode {
                        block_id: pos.block_id,
                        offset: pos.offset,
                        segment: InlineSegment::InlineNode {
                            kind: kind.clone(),
                            attrs: merged_attrs,
                            marks: ravz_doc::richtext::MarkSet::new(),
                        },
                    },
                ])
                .with_selection(Selection::Collapsed(TextPosition::new(
                    pos.block_id,
                    new_off,
                )))
                .force_new_group()))
            }
        }
    }
}
