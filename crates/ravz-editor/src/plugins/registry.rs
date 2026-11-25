use ravz_doc::kernel::{Operation, Selection, TransactionPlan};
use ravz_doc::{BlockId, BlockRegistry, BlockTypeId, Document, IdGenerator, PropertyMap};

use crate::plugins::declarative::{DeclarativeExtension, ExtensionManifest};
use crate::plugins::error::ExtensionError;
use crate::plugins::extension::Extension;

/// Ordered registry of platform-independent [`Extension`]s.
///
/// Sealed once editor initialization completes (`EXT-REG-SEALED`).
#[derive(Default, Debug)]
pub struct ExtensionRegistry {
    extensions: Vec<Box<dyn Extension>>,
    sealed: bool,
}

impl ExtensionRegistry {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            extensions: Vec::new(),
            sealed: false,
        }
    }

    #[must_use]
    pub const fn is_sealed(&self) -> bool {
        self.sealed
    }

    /// Seals this registry against further mutations (`EXT-REG-SEALED`).
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    /// Registers an [`Extension`], enforcing seal (`EXT-REG-SEALED`), duplicate IDs (`EXT-DUPLICATE-ID`),
    /// reserved `core.*` prefix (`EXT-REG-RESERVED-PREFIX`), and schema conflicts before updating `block_registry`.
    pub fn register(
        &mut self,
        ext: Box<dyn Extension>,
        block_registry: &mut BlockRegistry,
    ) -> Result<(), ExtensionError> {
        if self.sealed || block_registry.is_sealed() {
            return Err(ExtensionError::RegistrySealed);
        }
        let ext_id = ext.id().to_owned();
        if self.extensions.iter().any(|e| e.id() == ext_id) {
            return Err(ExtensionError::DuplicateExtensionId { id: ext_id });
        }

        // Check command namespace reservations & duplicates before registering blocks
        for cmd in ext.custom_command_names() {
            if cmd.starts_with("core.") {
                return Err(ExtensionError::ReservedPrefix { id: cmd });
            }
            if self.has_custom_command(&cmd) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "command",
                    id: cmd,
                });
            }
        }

        let before_types: Vec<BlockTypeId> = block_registry
            .definitions()
            .map(|(k, _)| k.clone())
            .collect();
        let mut temp_reg = BlockRegistry::empty();
        ext.register_blocks(&mut temp_reg)
            .map_err(|cause| ExtensionError::RegistrationFailed {
                id: ext_id.clone(),
                cause,
            })?;

        for (tid, _) in temp_reg.definitions() {
            if tid.as_str().starts_with("core.") {
                return Err(ExtensionError::ReservedPrefix {
                    id: tid.as_str().to_owned(),
                });
            }
            if before_types.iter().any(|existing| existing == tid) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "block",
                    id: tid.as_str().to_owned(),
                });
            }
        }

        ext.register_blocks(block_registry)
            .map_err(|cause| ExtensionError::RegistrationFailed { id: ext_id, cause })?;
        self.extensions.push(ext);
        Ok(())
    }

    /// Registers an [`ExtensionManifest`] declaratively across both [`BlockRegistry`] and self.
    pub fn register_manifest(
        &mut self,
        manifest: ExtensionManifest,
        block_registry: &mut BlockRegistry,
    ) -> Result<(), ExtensionError> {
        if self.sealed || block_registry.is_sealed() {
            return Err(ExtensionError::RegistrySealed);
        }
        manifest.validate()?;
        for blk in &manifest.blocks {
            if block_registry.contains(&blk.type_id) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "block",
                    id: blk.type_id.as_str().to_owned(),
                });
            }
        }
        for inl in &manifest.inlines {
            if block_registry.has_inline_validator(&inl.kind) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "inline_node",
                    id: inl.kind.clone(),
                });
            }
        }
        for cmd in &manifest.commands {
            if self.has_custom_command(&cmd.id) {
                return Err(ExtensionError::DuplicateSymbol {
                    symbol_kind: "command",
                    id: cmd.id.clone(),
                });
            }
        }
        let decl = DeclarativeExtension::from_manifest(manifest)?;
        decl.register_blocks(block_registry).map_err(|cause| {
            ExtensionError::RegistrationFailed {
                id: decl.id().to_owned(),
                cause,
            }
        })?;
        self.extensions.push(Box::new(decl));
        Ok(())
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.extensions.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }

    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.extensions.iter().any(|e| e.id() == id)
    }

    #[must_use]
    pub fn custom_command_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for ext in &self.extensions {
            names.extend(ext.custom_command_names());
        }
        names
    }

    #[must_use]
    pub fn has_custom_command(&self, name: &str) -> bool {
        self.extensions
            .iter()
            .any(|e| e.custom_command_names().iter().any(|n| n == name))
    }

    #[must_use]
    pub fn can_execute_custom_command(
        &self,
        name: &str,
        doc: &Document,
        selection: &Selection,
    ) -> Option<bool> {
        for ext in &self.extensions {
            if ext.custom_command_names().iter().any(|n| n == name) {
                return Some(ext.can_execute_custom_command(name, doc, selection));
            }
        }
        None
    }

    pub fn plan_custom_command(
        &self,
        name: &str,
        doc: &Document,
        selection: &Selection,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Option<Result<TransactionPlan, String>> {
        for ext in &self.extensions {
            if let Some(res) = ext.plan_custom_command(name, doc, selection, args, id_gen) {
                return Some(res);
            }
        }
        None
    }

    /// Collects normalization operations deterministically in extension registration order.
    #[must_use]
    pub fn collect_normalizations(
        &self,
        doc: &Document,
        touched_blocks: &[BlockId],
    ) -> Vec<Operation> {
        let mut ops = Vec::new();
        for ext in &self.extensions {
            ops.extend(ext.normalize_transaction(doc, touched_blocks));
        }
        ops
    }
}
