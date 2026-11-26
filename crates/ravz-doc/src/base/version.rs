use std::fmt;

use crate::model::document::CURRENT_DOCUMENT_SCHEMA_VERSION;
use crate::model::error::DocumentError;

/// Canonical wire/contract specification version (`contracts/manifest.json`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ContractVersion(u32);

impl ContractVersion {
    /// Minimum valid [`ContractVersion`] (`1`).
    pub const MIN: Self = Self(1);
    /// Current active [`ContractVersion`] (`1`).
    pub const CURRENT: Self = Self(1);

    /// Constructs a validated non-zero [`ContractVersion`].
    pub const fn new(raw: u32) -> Result<Self, DocumentError> {
        if raw == 0 {
            Err(DocumentError::UnsupportedSchemaVersion { version: 0 })
        } else {
            Ok(Self(raw))
        }
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

impl Default for ContractVersion {
    fn default() -> Self {
        Self::CURRENT
    }
}

impl fmt::Display for ContractVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Strongly typed document envelope schema version (`schemaVersion` in wire envelopes).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DocumentSchemaVersion(u32);

impl DocumentSchemaVersion {
    /// Minimum historical [`DocumentSchemaVersion`] (`1`; `0` is reserved for pre-v1 migration fixtures).
    pub const MIN: Self = Self(1);
    /// Current canonical [`DocumentSchemaVersion`].
    pub const CURRENT: Self = Self(CURRENT_DOCUMENT_SCHEMA_VERSION);

    /// Wraps a raw version number (including `0` for explicit migration pipelines).
    #[must_use]
    pub const fn from_raw(raw: u32) -> Self {
        Self(raw)
    }

    /// Constructs a strictly positive [`DocumentSchemaVersion`] (`>= 1`).
    pub const fn new(raw: u32) -> Result<Self, DocumentError> {
        if raw == 0 {
            Err(DocumentError::UnsupportedSchemaVersion { version: 0 })
        } else {
            Ok(Self(raw))
        }
    }

    #[must_use]
    pub const fn as_u32(self) -> u32 {
        self.0
    }
}

impl Default for DocumentSchemaVersion {
    fn default() -> Self {
        Self::CURRENT
    }
}

impl fmt::Display for DocumentSchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
