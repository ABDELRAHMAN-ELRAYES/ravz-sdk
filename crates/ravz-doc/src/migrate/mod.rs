use std::collections::BTreeMap;
use std::fmt;

use crate::model::document::CURRENT_DOCUMENT_SCHEMA_VERSION;
use crate::model::error::DocumentError;
use crate::serialize::JsonValue;

/// Single deterministic migration step upgrading a JSON document envelope from `from_version`
/// to `from_version + 1`.
pub trait SchemaMigrator: Send + Sync + fmt::Debug {
    fn source_version(&self) -> u32;
    fn migrate(&self, envelope: JsonValue) -> Result<JsonValue, DocumentError>;
}

/// Ordered migration pipeline upgrading historical serialized envelopes to
/// [`CURRENT_DOCUMENT_SCHEMA_VERSION`] (`SER-002`).
#[derive(Default, Debug)]
pub struct MigrationPipeline {
    steps: BTreeMap<u32, Box<dyn SchemaMigrator>>,
}

impl MigrationPipeline {
    #[must_use]
    pub fn new() -> Self {
        Self {
            steps: BTreeMap::new(),
        }
    }

    /// Registers a migration step from `migrator.source_version()` to `source_version + 1`.
    pub fn register(&mut self, migrator: Box<dyn SchemaMigrator>) {
        self.steps.insert(migrator.source_version(), migrator);
    }

    /// Upgrades `envelope` from `version` to [`CURRENT_DOCUMENT_SCHEMA_VERSION`].
    ///
    /// Returns `SER-UNSUPPORTED-VERSION` if `version == 0`, if `version > CURRENT_DOCUMENT_SCHEMA_VERSION`,
    /// or if a required intermediate migration step is not registered.
    pub fn upgrade_to_current(
        &self,
        mut version: u32,
        mut envelope: JsonValue,
    ) -> Result<JsonValue, DocumentError> {
        if version == 0 || version > CURRENT_DOCUMENT_SCHEMA_VERSION {
            return Err(DocumentError::UnsupportedSchemaVersion { version });
        }
        while version < CURRENT_DOCUMENT_SCHEMA_VERSION {
            let step = self
                .steps
                .get(&version)
                .ok_or(DocumentError::UnsupportedSchemaVersion { version })?;
            envelope = step.migrate(envelope)?;
            version += 1;
        }
        Ok(envelope)
    }
}
