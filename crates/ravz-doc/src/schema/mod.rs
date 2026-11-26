//! Capability-based [`BlockRegistry`], built-in block type IDs, and schema validation.

mod builtins;
mod validators;

use std::collections::BTreeMap;
use std::fmt;

use crate::richtext::{InlineAttrs, InlineSegment};

use crate::model::block::{Block, BlockTypeId, PropertyMap};
use crate::model::error::DocumentError;

pub use builtins::builtin;

/// Declares how a block type handles inline content (`ADR-D04`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextCapability {
    /// Block cannot hold any text or inline segments (`core.divider`, `core.image`, `core.file`).
    None,
    /// Block holds plain UTF-8 text only with zero inline marks or inline nodes (`core.code`).
    PlainText,
    /// Block holds full normalized [`crate::richtext::RichText`] runs, marks, and inline nodes.
    RichText,
}

/// Declares whether a block type accepts nested child blocks (`SCH-002`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ChildConstraint {
    /// Leaf block; any child insertion/move fails with `SCH-CHILDREN-DISALLOWED`.
    Disallowed,
    /// Container accepting any registered block type (`core.toggle`).
    AnyRegistered,
    /// Container accepting only listed child [`BlockTypeId`]s; others fail with `SCH-INVALID-CHILD-TYPE`.
    OnlyTypes(Vec<BlockTypeId>),
}

impl ChildConstraint {
    #[must_use]
    pub const fn allows_any_children(&self) -> bool {
        !matches!(self, Self::Disallowed)
    }
}

/// Runtime validator and default-property provider for a [`BlockDefinition`].
pub trait PropertyValidator: Send + Sync + fmt::Debug {
    fn default_properties(&self) -> PropertyMap;
    fn validate(&self, props: &PropertyMap) -> Result<(), DocumentError>;
}

/// Capability-based schema definition for a registered block type.
#[derive(Debug)]
pub struct BlockDefinition {
    pub type_id: BlockTypeId,
    pub text_capability: TextCapability,
    pub child_constraint: ChildConstraint,
    /// Block types this block may convert into via `change_block_type`.
    /// Empty means convertible only to `convertible_to` targets; `allow_any_text_conversion`
    /// handles standard text-block conversions.
    pub convertible_to: Vec<BlockTypeId>,
    pub validator: Box<dyn PropertyValidator>,
}

impl BlockDefinition {
    /// Checks whether this parent definition allows a child of `child_type` (`parent_raw_id` used for error reporting).
    pub fn validate_child_type(
        &self,
        parent_raw_id: u128,
        child_type: &BlockTypeId,
    ) -> Result<(), DocumentError> {
        match &self.child_constraint {
            ChildConstraint::Disallowed => Err(DocumentError::ChildrenDisallowed {
                parent_id: parent_raw_id,
                parent_type: self.type_id.as_str().to_owned(),
            }),
            ChildConstraint::AnyRegistered => Ok(()),
            ChildConstraint::OnlyTypes(allowed) => {
                if allowed.iter().any(|t| t == child_type) {
                    Ok(())
                } else {
                    Err(DocumentError::InvalidChildType {
                        parent_type: self.type_id.as_str().to_owned(),
                        child_type: child_type.as_str().to_owned(),
                    })
                }
            }
        }
    }
}

/// Policy governing unregistered block types during validation and deserialization.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum UnknownBlockPolicy {
    /// Reject any block type absent from [`BlockRegistry`] (`SCH-UNKNOWN-BLOCK-TYPE`).
    #[default]
    Reject,
    /// Allow non-`core.*` unregistered custom blocks as inert preserved nodes during load & editing.
    PreserveInert,
}

/// Hook for validating attributes on custom inline atoms (`InlineSegment::InlineNode`).
pub trait InlineNodeValidator: Send + Sync + fmt::Debug {
    fn kind(&self) -> &str;
    fn validate_attrs(&self, attrs: &InlineAttrs) -> Result<(), DocumentError>;
}

/// Registry owning all built-in and developer-registered [`BlockDefinition`]s (`ADR-D04`).
#[derive(Debug)]
pub struct BlockRegistry {
    definitions: BTreeMap<BlockTypeId, BlockDefinition>,
    inline_validators: BTreeMap<String, Box<dyn InlineNodeValidator>>,
    unknown_block_policy: UnknownBlockPolicy,
    sealed: bool,
}

impl Default for BlockRegistry {
    fn default() -> Self {
        Self::with_builtins()
    }
}

impl BlockRegistry {
    /// Creates an empty [`BlockRegistry`] without built-in blocks.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            definitions: BTreeMap::new(),
            inline_validators: BTreeMap::new(),
            unknown_block_policy: UnknownBlockPolicy::Reject,
            sealed: false,
        }
    }

    /// Creates a [`BlockRegistry`] pre-populated with all 12 built-in block definitions.
    #[must_use]
    pub fn with_builtins() -> Self {
        let mut reg = Self::empty();
        builtins::register_builtins(&mut reg);
        reg
    }

    #[must_use]
    pub const fn unknown_block_policy(&self) -> UnknownBlockPolicy {
        self.unknown_block_policy
    }

    pub fn set_unknown_block_policy(&mut self, policy: UnknownBlockPolicy) {
        self.unknown_block_policy = policy;
    }

    #[must_use]
    pub const fn is_sealed(&self) -> bool {
        self.sealed
    }

    /// Seals this registry against further block or inline schema additions (`EXT-REG-SEALED`).
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    /// Registers a custom [`BlockDefinition`] enforcing `<namespace>.<name>` naming,
    /// rejecting reserved `core.*` names, duplicate IDs, and sealed registries.
    pub fn register_custom(&mut self, definition: BlockDefinition) -> Result<(), DocumentError> {
        if self.sealed {
            return Err(DocumentError::InvalidSchema {
                reason: "cannot register custom block into a sealed BlockRegistry".to_owned(),
            });
        }
        let raw = definition.type_id.as_str();
        validate_custom_namespace_id(raw)?;
        if self.definitions.contains_key(&definition.type_id) {
            return Err(DocumentError::InvalidSchema {
                reason: format!("duplicate block type registration {raw:?}"),
            });
        }
        let defaults = definition.validator.default_properties();
        definition.validator.validate(&defaults)?;
        self.definitions
            .insert(definition.type_id.clone(), definition);
        Ok(())
    }

    /// Self-validates all registered definitions in [`BlockRegistry`] (`SCH-INVALID-SCHEMA`):
    /// checks default properties against their own validators and verifies no `OnlyTypes` or
    /// `convertible_to` rule references an unregistered block type.
    pub fn validate_schema(&self) -> Result<(), DocumentError> {
        for (type_id, def) in &self.definitions {
            let defaults = def.validator.default_properties();
            def.validator
                .validate(&defaults)
                .map_err(|err| DocumentError::InvalidSchema {
                    reason: format!(
                        "default properties for {:?} failed validator: {}",
                        type_id.as_str(),
                        err
                    ),
                })?;

            if let ChildConstraint::OnlyTypes(allowed) = &def.child_constraint {
                for child_type in allowed {
                    if !self.definitions.contains_key(child_type) {
                        return Err(DocumentError::InvalidSchema {
                            reason: format!(
                                "block {:?} child_constraint references unregistered type {:?}",
                                type_id.as_str(),
                                child_type.as_str()
                            ),
                        });
                    }
                }
            }

            for target in &def.convertible_to {
                if !self.definitions.contains_key(target) {
                    return Err(DocumentError::InvalidSchema {
                        reason: format!(
                            "block {:?} convertible_to references unregistered type {:?}",
                            type_id.as_str(),
                            target.as_str()
                        ),
                    });
                }
            }
        }
        Ok(())
    }

    /// Checks whether `namespace` (e.g. `"vendor.callout"` or `"vendor"`) is satisfied by any
    /// registered block definition or inline validator.
    #[must_use]
    pub fn supports_extension(&self, ext: &str) -> bool {
        let prefix = format!("{ext}.");
        self.definitions
            .keys()
            .any(|k| k.as_str() == ext || k.as_str().starts_with(&prefix))
            || self
                .inline_validators
                .keys()
                .any(|k| k == ext || k.starts_with(&prefix))
    }

    /// Registers a custom or built-in [`BlockDefinition`]. Replaces any prior definition with the same ID.
    pub fn register(&mut self, definition: BlockDefinition) {
        self.definitions
            .insert(definition.type_id.clone(), definition);
    }

    /// Registers an [`InlineNodeValidator`] for a custom `InlineSegment::InlineNode` kind.
    pub fn register_inline_validator(&mut self, validator: Box<dyn InlineNodeValidator>) {
        self.inline_validators
            .insert(validator.kind().to_owned(), validator);
    }

    #[must_use]
    pub fn has_inline_validator(&self, kind: &str) -> bool {
        self.inline_validators.contains_key(kind)
    }

    /// Validates child acceptance under a parent block, honoring [`UnknownBlockPolicy`].
    pub fn validate_parent_child(
        &self,
        parent_raw_id: u128,
        parent_type: &BlockTypeId,
        child_type: &BlockTypeId,
    ) -> Result<(), DocumentError> {
        if let Some(def) = self.get(parent_type) {
            return def.validate_child_type(parent_raw_id, child_type);
        }
        if self.unknown_block_policy == UnknownBlockPolicy::PreserveInert
            && !parent_type.as_str().starts_with("core.")
        {
            return Ok(());
        }
        Err(DocumentError::UnknownBlockType {
            type_id: parent_type.as_str().to_owned(),
        })
    }

    #[must_use]
    pub fn get(&self, type_id: &BlockTypeId) -> Option<&BlockDefinition> {
        self.definitions.get(type_id)
    }

    #[must_use]
    pub fn contains(&self, type_id: &BlockTypeId) -> bool {
        self.definitions.contains_key(type_id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.definitions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.definitions.is_empty()
    }

    pub fn definitions(&self) -> impl Iterator<Item = (&BlockTypeId, &BlockDefinition)> {
        self.definitions.iter()
    }

    /// Validates custom inline atom attributes if an [`InlineNodeValidator`] is registered for `kind`.
    pub fn validate_inline_node(
        &self,
        kind: &str,
        attrs: &InlineAttrs,
    ) -> Result<(), DocumentError> {
        if let Some(validator) = self.inline_validators.get(kind) {
            validator.validate_attrs(attrs)?;
        }
        Ok(())
    }

    /// Validates a [`Block`]'s type existence, `TextCapability`, `RichText` normalization/URLs,
    /// inline-node attributes, and type-specific properties (`SCH-001`, `TXT-001`, `TXT-005`).
    pub fn validate_block(&self, block: &Block) -> Result<(), DocumentError> {
        block.content.validate()?;
        if !block.content.is_normalized() {
            return Err(DocumentError::TextCapabilityViolation {
                type_id: block.block_type.as_str().to_owned(),
                reason: "block RichText runs are not canonically normalized",
            });
        }

        let Some(def) = self.get(&block.block_type) else {
            if self.unknown_block_policy == UnknownBlockPolicy::PreserveInert
                && !block.block_type.as_str().starts_with("core.")
            {
                for seg in block.content.segments() {
                    if let InlineSegment::InlineNode { kind, attrs, .. } = seg {
                        self.validate_inline_node(kind, attrs)?;
                    }
                }
                return Ok(());
            }
            return Err(DocumentError::UnknownBlockType {
                type_id: block.block_type.as_str().to_owned(),
            });
        };

        match def.text_capability {
            TextCapability::None => {
                if !block.content.is_empty() {
                    return Err(DocumentError::TextCapabilityViolation {
                        type_id: block.block_type.as_str().to_owned(),
                        reason:
                            "block schema has TextCapability::None and cannot hold text content",
                    });
                }
            }
            TextCapability::PlainText => {
                if !block.content.is_plain_text_compatible() {
                    return Err(DocumentError::TextCapabilityViolation {
                        type_id: block.block_type.as_str().to_owned(),
                        reason:
                            "block schema has TextCapability::PlainText and forbids marks or inline nodes",
                    });
                }
            }
            TextCapability::RichText => {}
        }

        for seg in block.content.segments() {
            if let InlineSegment::InlineNode { kind, attrs, .. } = seg {
                self.validate_inline_node(kind, attrs)?;
            }
        }

        def.validator.validate(&block.properties)
    }
}

fn validate_custom_namespace_id(raw: &str) -> Result<(), DocumentError> {
    if raw.starts_with("core.") {
        return Err(DocumentError::InvalidSchema {
            reason: format!("custom schema identifier {raw:?} cannot use reserved 'core.' prefix"),
        });
    }
    let Some((ns, name)) = raw.split_once('.') else {
        return Err(DocumentError::InvalidSchema {
            reason: format!(
                "custom schema identifier {raw:?} must be namespaced as '<vendor>.<name>'"
            ),
        });
    };
    if ns.is_empty() || name.is_empty() {
        return Err(DocumentError::InvalidSchema {
            reason: format!("custom schema identifier {raw:?} has empty namespace or name"),
        });
    }
    Ok(())
}
