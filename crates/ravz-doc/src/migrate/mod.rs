use std::collections::BTreeMap;
use std::fmt;

use crate::base::CancellationHook;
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
    /// Returns `SER-UNSUPPORTED-VERSION` if `version > CURRENT_DOCUMENT_SCHEMA_VERSION`, or if a
    /// required migration step (including `0 -> 1` when `version == 0`) is not registered.
    pub fn upgrade_to_current(
        &self,
        version: u32,
        envelope: JsonValue,
    ) -> Result<JsonValue, DocumentError> {
        self.upgrade_to_current_with_cancel(version, envelope, None)
    }

    /// Upgrades `envelope` from `version` to [`CURRENT_DOCUMENT_SCHEMA_VERSION`], polling `cancel`
    /// before each step and verifying step output `schemaVersion` progression.
    pub fn upgrade_to_current_with_cancel(
        &self,
        mut version: u32,
        mut envelope: JsonValue,
        cancel: Option<&dyn CancellationHook>,
    ) -> Result<JsonValue, DocumentError> {
        if version > CURRENT_DOCUMENT_SCHEMA_VERSION {
            return Err(DocumentError::UnsupportedSchemaVersion { version });
        }
        if version == 0 && !self.steps.contains_key(&0) {
            return Err(DocumentError::UnsupportedSchemaVersion { version: 0 });
        }
        while version < CURRENT_DOCUMENT_SCHEMA_VERSION {
            if let Some(hook) = cancel {
                if hook.is_cancelled() {
                    return Err(DocumentError::Cancelled { phase: "migration" });
                }
            }
            let step = self
                .steps
                .get(&version)
                .ok_or(DocumentError::UnsupportedSchemaVersion { version })?;
            let next_env = step.migrate(envelope)?;
            let next_ver = next_env
                .as_object()
                .and_then(|o| o.get("schemaVersion"))
                .and_then(JsonValue::as_i64)
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| DocumentError::MigrationFailed {
                    from_version: version,
                    reason: "migrated envelope missing valid integer 'schemaVersion'".to_owned(),
                })?;
            if next_ver != version + 1 {
                return Err(DocumentError::MigrationFailed {
                    from_version: version,
                    reason: format!(
                        "expected migrated schemaVersion {}, got {}",
                        version + 1,
                        next_ver
                    ),
                });
            }
            envelope = next_env;
            version += 1;
        }
        Ok(envelope)
    }
}
