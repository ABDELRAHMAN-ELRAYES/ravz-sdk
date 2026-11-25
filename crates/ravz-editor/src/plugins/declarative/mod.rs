//! Declarative cross-FFI extension manifests, JSON parser, and runtime adapter (`ADR-X01`).

mod parser;
mod runtime;

use std::collections::BTreeSet;

use ravz_doc::richtext::InlineAttrs;
use ravz_doc::{BlockTypeId, ChildConstraint, PropertyMap, TextCapability};

use crate::plugins::constraints::{
    PropertyFieldSpec, EXTENSION_ABI_VERSION, MAX_CUSTOM_BLOCKS, MAX_CUSTOM_COMMANDS,
    MAX_CUSTOM_INLINES, MAX_PROPS_PER_SPEC,
};
use crate::plugins::error::ExtensionError;

pub use parser::parse_extension_manifest;
pub use runtime::DeclarativeExtension;

/// Declarative custom block schema registered across FFI (`ADR-X01`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustomBlockSpec {
    pub type_id: BlockTypeId,
    pub text_capability: TextCapability,
    pub child_constraint: ChildConstraint,
    pub convertible_to: Vec<BlockTypeId>,
    pub properties: Vec<PropertyFieldSpec>,
}

/// Declarative custom inline atom schema registered across FFI (`ADR-X04`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustomInlineSpec {
    pub kind: String,
    pub attributes: Vec<PropertyFieldSpec>,
}

/// Declarative action executed inside Rust when a registered custom command fires.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DeclarativeCommandAction {
    InsertBlockAfter {
        block_type: BlockTypeId,
        properties: Option<PropertyMap>,
    },
    InsertInlineNode {
        kind: String,
        attrs: InlineAttrs,
    },
}

/// Declarative custom command registered in [`ExtensionManifest`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CustomCommandSpec {
    pub id: String,
    pub action: DeclarativeCommandAction,
}

/// Bounded cross-FFI manifest bundle validated before sealing `BlockRegistry` and `ExtensionRegistry`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtensionManifest {
    pub abi_version: u32,
    pub blocks: Vec<CustomBlockSpec>,
    pub inlines: Vec<CustomInlineSpec>,
    pub commands: Vec<CustomCommandSpec>,
}

impl Default for ExtensionManifest {
    fn default() -> Self {
        Self {
            abi_version: EXTENSION_ABI_VERSION,
            blocks: Vec::new(),
            inlines: Vec::new(),
            commands: Vec::new(),
        }
    }
}

impl ExtensionManifest {
    /// Enforces ABI version, quotas (`EXT-ABI-BOUNDED`), `core.*` prefix reservations
    /// (`EXT-REG-RESERVED-PREFIX`), uniqueness (`EXT-REG-DUPLICATE`), and schema defaults (`EXT-REG-INVALID-SCHEMA`).
    pub fn validate(&self) -> Result<(), ExtensionError> {
        if self.abi_version != EXTENSION_ABI_VERSION {
            return Err(ExtensionError::AbiVersionMismatch {
                got: self.abi_version,
                expected: EXTENSION_ABI_VERSION,
            });
        }
        if self.blocks.len() > MAX_CUSTOM_BLOCKS {
            return Err(ExtensionError::AbiBounded {
                limit_name: "MAX_CUSTOM_BLOCKS",
                limit: MAX_CUSTOM_BLOCKS,
            });
        }
        if self.inlines.len() > MAX_CUSTOM_INLINES {
            return Err(ExtensionError::AbiBounded {
                limit_name: "MAX_CUSTOM_INLINES",
                limit: MAX_CUSTOM_INLINES,
            });
        }
        if self.commands.len() > MAX_CUSTOM_COMMANDS {
            return Err(ExtensionError::AbiBounded {
                limit_name: "MAX_CUSTOM_COMMANDS",
                limit: MAX_CUSTOM_COMMANDS,
            });
        }

        let mut seen_blocks = BTreeSet::new();
        for blk in &self.blocks {
            let tid = blk.type_id.as_str();
            if tid.starts_with("core.") {
                return Err(ExtensionError::ReservedPrefix { id: tid.to_owned() });
            }
            if !seen_blocks.insert(tid.to_owned()) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "block",
                    id: tid.to_owned(),
                });
            }
            if blk.properties.len() > MAX_PROPS_PER_SPEC {
                return Err(ExtensionError::AbiBounded {
                    limit_name: "MAX_PROPS_PER_SPEC",
                    limit: MAX_PROPS_PER_SPEC,
                });
            }
            let mut field_names = BTreeSet::new();
            for field in &blk.properties {
                if !field_names.insert(field.name.clone()) {
                    return Err(ExtensionError::InvalidSchema {
                        id: tid.to_owned(),
                        reason: format!("duplicate property field {:?}", field.name),
                    });
                }
                field.validate_definition(tid)?;
            }
        }

        let mut seen_inlines = BTreeSet::new();
        for inl in &self.inlines {
            if inl.kind.trim().is_empty() {
                return Err(ExtensionError::InvalidSchema {
                    id: inl.kind.clone(),
                    reason: "inline kind must not be empty".to_owned(),
                });
            }
            if inl.kind.starts_with("core.") {
                return Err(ExtensionError::ReservedPrefix {
                    id: inl.kind.clone(),
                });
            }
            if !seen_inlines.insert(inl.kind.clone()) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "inline_node",
                    id: inl.kind.clone(),
                });
            }
            if inl.attributes.len() > MAX_PROPS_PER_SPEC {
                return Err(ExtensionError::AbiBounded {
                    limit_name: "MAX_PROPS_PER_SPEC",
                    limit: MAX_PROPS_PER_SPEC,
                });
            }
            let mut attr_names = BTreeSet::new();
            for attr in &inl.attributes {
                if !attr_names.insert(attr.name.clone()) {
                    return Err(ExtensionError::InvalidSchema {
                        id: inl.kind.clone(),
                        reason: format!("duplicate attribute field {:?}", attr.name),
                    });
                }
                attr.validate_definition(&inl.kind)?;
            }
        }

        let mut seen_cmds = BTreeSet::new();
        for cmd in &self.commands {
            if cmd.id.trim().is_empty() {
                return Err(ExtensionError::InvalidSchema {
                    id: cmd.id.clone(),
                    reason: "command id must not be empty".to_owned(),
                });
            }
            if cmd.id.starts_with("core.") {
                return Err(ExtensionError::ReservedPrefix { id: cmd.id.clone() });
            }
            if !seen_cmds.insert(cmd.id.clone()) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "command",
                    id: cmd.id.clone(),
                });
            }
        }
        Ok(())
    }
}
