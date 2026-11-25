use std::fmt;

use ravz_doc::DocumentError;

/// Stable error taxonomy for `ravz-editor` (`EXT-*`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ExtensionError {
    /// `EXT-DUPLICATE-ID`: An extension with the same `id()` is already registered.
    DuplicateExtensionId { id: String },
    /// `EXT-NORMALIZE-LOOP`: Transaction normalization exceeded `MAX_NORMALIZE_PASSES`.
    NormalizeLoopExceeded { max_passes: usize },
    /// `EXT-REGISTRATION-FAILED`: Extension failed to register blocks/schemas.
    RegistrationFailed { id: String, cause: DocumentError },
    /// `EXT-REG-RESERVED-PREFIX`: Custom block, inline node, or command uses reserved `core.*` prefix.
    ReservedPrefix { id: String },
    /// `EXT-REG-DUPLICATE`: Duplicate custom block type, inline kind, or command ID.
    DuplicateSymbol {
        symbol_kind: &'static str,
        id: String,
    },
    /// `EXT-REG-SEALED`: Extension or block registry was already sealed at editor creation.
    RegistrySealed,
    /// `EXT-REG-INVALID-SCHEMA`: Declarative schema definition or default constraint is invalid.
    InvalidSchema { id: String, reason: String },
    /// `EXT-ABI-BOUNDED`: Extension manifest exceeded structural or byte quota bounds.
    AbiBounded {
        limit_name: &'static str,
        limit: usize,
    },
    /// `EXT-ABI-VERSION-MISMATCH`: Unsupported `extensionAbiVersion`.
    AbiVersionMismatch { got: u32, expected: u32 },
}

impl ExtensionError {
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::DuplicateExtensionId { .. } => "EXT-DUPLICATE-ID",
            Self::NormalizeLoopExceeded { .. } => "EXT-NORMALIZE-LOOP",
            Self::RegistrationFailed { .. } => "EXT-REGISTRATION-FAILED",
            Self::ReservedPrefix { .. } => "EXT-REG-RESERVED-PREFIX",
            Self::DuplicateSymbol { .. } => "EXT-REG-DUPLICATE",
            Self::RegistrySealed => "EXT-REG-SEALED",
            Self::InvalidSchema { .. } => "EXT-REG-INVALID-SCHEMA",
            Self::AbiBounded { .. } => "EXT-ABI-BOUNDED",
            Self::AbiVersionMismatch { .. } => "EXT-ABI-VERSION-MISMATCH",
        }
    }
}

impl fmt::Display for ExtensionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateExtensionId { id } => write!(
                f,
                "[{}] extension {:?} is already registered",
                self.code(),
                id
            ),
            Self::NormalizeLoopExceeded { max_passes } => write!(
                f,
                "[{}] extension normalizer exceeded MAX_NORMALIZE_PASSES ({})",
                self.code(),
                max_passes
            ),
            Self::RegistrationFailed { id, cause } => write!(
                f,
                "[{}] extension {:?} registration failed: {}",
                self.code(),
                id,
                cause
            ),
            Self::ReservedPrefix { id } => write!(
                f,
                "[{}] identifier {:?} cannot use reserved 'core.' prefix",
                self.code(),
                id
            ),
            Self::DuplicateSymbol { symbol_kind, id } => write!(
                f,
                "[{}] duplicate custom {} {:?}",
                self.code(),
                symbol_kind,
                id
            ),
            Self::RegistrySealed => write!(
                f,
                "[{}] extension registry is sealed after editor creation",
                self.code()
            ),
            Self::InvalidSchema { id, reason } => write!(
                f,
                "[{}] invalid schema for {:?}: {}",
                self.code(),
                id,
                reason
            ),
            Self::AbiBounded { limit_name, limit } => write!(
                f,
                "[{}] extension manifest exceeded {} ({})",
                self.code(),
                limit_name,
                limit
            ),
            Self::AbiVersionMismatch { got, expected } => write!(
                f,
                "[{}] unsupported extensionAbiVersion {} (expected {})",
                self.code(),
                got,
                expected
            ),
        }
    }
}

impl std::error::Error for ExtensionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::RegistrationFailed { cause, .. } => Some(cause),
            _ => None,
        }
    }
}
