use std::fmt;

use crate::richtext::RichTextError;

/// Stable error taxonomy for `ravz-doc` (`ID-*`, `STR-*`, `ORD-*`, `SCH-*`, `TXT-*`, `SER-*`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DocumentError {
    /// `ID-ZERO-RESERVED`: `BlockId(0)` or `DocumentId(0)` is forbidden.
    ZeroReservedId { kind: &'static str },
    /// `ID-DUPLICATE-BLOCK`: `BlockId` already exists or was previously deleted in this document.
    DuplicateBlockId { raw_id: u128 },
    /// `ID-NOT-FOUND`: Referenced `BlockId` does not exist in the document.
    BlockNotFound { raw_id: u128 },
    /// `ID-INVALID-FORMAT`: Serialized ID string could not be parsed.
    InvalidIdFormat { value: String, reason: &'static str },

    /// `STR-MISSING-PARENT`: `parent_id` points to a non-existent block.
    MissingParent {
        block_id: u128,
        missing_parent_id: u128,
    },
    /// `STR-CYCLE-DETECTED`: Self-parenting or ancestor cycle detected.
    CycleDetected {
        block_id: u128,
        target_parent_id: u128,
    },
    /// `STR-MAX-DEPTH`: Nesting exceeds `MAX_NESTING_DEPTH`.
    MaxDepthExceeded { block_id: u128, max_depth: usize },
    /// `STR-INDEX-PARITY`: Derived `children_by_parent` index is out of sync with `blocks`.
    IndexParityMismatch { detail: String },
    /// `STR-INCOMPATIBLE-MERGE`: Blocks cannot be merged (not siblings, non-adjacent, or incompatible capabilities).
    IncompatibleMerge {
        target_id: u128,
        source_id: u128,
        reason: &'static str,
    },

    /// `ORD-INVALID-KEY`: PositionKey is empty, exceeds `MAX_POSITION_KEY_LEN`, or contains non-base62 bytes.
    InvalidPositionKey { key: String, reason: &'static str },

    /// `SCH-UNKNOWN-BLOCK-TYPE`: Block type is not registered in `BlockRegistry`.
    UnknownBlockType { type_id: String },
    /// `SCH-CHILDREN-DISALLOWED`: Target parent's schema forbids child blocks.
    ChildrenDisallowed {
        parent_id: u128,
        parent_type: String,
    },
    /// `SCH-INVALID-CHILD-TYPE`: Target parent's schema rejects this child block type.
    InvalidChildType {
        parent_type: String,
        child_type: String,
    },
    /// `SCH-INVALID-PROPERTY`: Block properties failed type-specific schema validation.
    InvalidProperty {
        type_id: String,
        property: String,
        reason: &'static str,
    },
    /// `SCH-TEXT-CAPABILITY`: Block content violates its registered `TextCapability`.
    TextCapabilityViolation {
        type_id: String,
        reason: &'static str,
    },
    /// `SCH-CONVERSION-DISALLOWED`: Block type conversion is not permitted by registry rules.
    ConversionDisallowed { from_type: String, to_type: String },
    /// `SCH-OPAQUE-BLOCK-EDIT`: Direct text edit or conversion of an unregistered preserved block is forbidden.
    OpaqueBlockEdit { block_id: u128, type_id: String },
    /// `SCH-INVALID-SCHEMA`: Registry schema definition failed self-validation.
    InvalidSchema { reason: String },

    /// `TXT-*`: Rich-text or Unicode/URL validation failure.
    RichText(RichTextError),

    /// `SER-LIMIT-EXCEEDED`: Payload size, block count, text size, or JSON nesting depth exceeded `CodecLimits`.
    SerializationLimitExceeded {
        limit_name: &'static str,
        limit: usize,
    },
    /// `SER-UNSUPPORTED-VERSION`: Document envelope `schemaVersion` is unsupported.
    UnsupportedSchemaVersion { version: u32 },
    /// `SER-MALFORMED-JSON`: Syntax or structural error while parsing JSON payload.
    MalformedJson { offset: usize, reason: String },
    /// `SER-CANCELLED`: Long-running load, migration, or integrity check was cooperatively cancelled.
    Cancelled { phase: &'static str },
    /// `SER-UNSUPPORTED-EXTENSION`: Envelope `requiredExtensions` lists an extension absent from `BlockRegistry`.
    UnsupportedExtension { extension: String },
    /// `MIG-PRECONDITION-FAILED`: Migration step rejected input envelope or produced invalid version.
    MigrationFailed { from_version: u32, reason: String },
}

impl DocumentError {
    /// Returns the canonical stable string error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ZeroReservedId { .. } => "ID-ZERO-RESERVED",
            Self::DuplicateBlockId { .. } => "ID-DUPLICATE-BLOCK",
            Self::BlockNotFound { .. } => "ID-NOT-FOUND",
            Self::InvalidIdFormat { .. } => "ID-INVALID-FORMAT",
            Self::MissingParent { .. } => "STR-MISSING-PARENT",
            Self::CycleDetected { .. } => "STR-CYCLE-DETECTED",
            Self::MaxDepthExceeded { .. } => "STR-MAX-DEPTH",
            Self::IndexParityMismatch { .. } => "STR-INDEX-PARITY",
            Self::IncompatibleMerge { .. } => "STR-INCOMPATIBLE-MERGE",
            Self::InvalidPositionKey { .. } => "ORD-INVALID-KEY",
            Self::UnknownBlockType { .. } => "SCH-UNKNOWN-BLOCK-TYPE",
            Self::ChildrenDisallowed { .. } => "SCH-CHILDREN-DISALLOWED",
            Self::InvalidChildType { .. } => "SCH-INVALID-CHILD-TYPE",
            Self::InvalidProperty { .. } => "SCH-INVALID-PROPERTY",
            Self::TextCapabilityViolation { .. } => "SCH-TEXT-CAPABILITY",
            Self::ConversionDisallowed { .. } => "SCH-CONVERSION-DISALLOWED",
            Self::OpaqueBlockEdit { .. } => "SCH-OPAQUE-BLOCK-EDIT",
            Self::InvalidSchema { .. } => "SCH-INVALID-SCHEMA",
            Self::RichText(err) => err.code(),
            Self::SerializationLimitExceeded { .. } => "SER-LIMIT-EXCEEDED",
            Self::UnsupportedSchemaVersion { .. } => "SER-UNSUPPORTED-VERSION",
            Self::MalformedJson { .. } => "SER-MALFORMED-JSON",
            Self::Cancelled { .. } => "SER-CANCELLED",
            Self::UnsupportedExtension { .. } => "SER-UNSUPPORTED-EXTENSION",
            Self::MigrationFailed { .. } => "MIG-PRECONDITION-FAILED",
        }
    }
}

impl From<RichTextError> for DocumentError {
    fn from(value: RichTextError) -> Self {
        Self::RichText(value)
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroReservedId { kind } => {
                write!(f, "[{}] {} cannot be 0", self.code(), kind)
            }
            Self::DuplicateBlockId { raw_id } => write!(
                f,
                "[{}] block ID {:032x} already exists or was previously deleted",
                self.code(),
                raw_id
            ),
            Self::BlockNotFound { raw_id } => {
                write!(f, "[{}] block ID {:032x} not found", self.code(), raw_id)
            }
            Self::InvalidIdFormat { value, reason } => {
                write!(f, "[{}] invalid ID {:?}: {}", self.code(), value, reason)
            }
            Self::MissingParent {
                block_id,
                missing_parent_id,
            } => write!(
                f,
                "[{}] block {:032x} references missing parent {:032x}",
                self.code(),
                block_id,
                missing_parent_id
            ),
            Self::CycleDetected {
                block_id,
                target_parent_id,
            } => write!(
                f,
                "[{}] cycle detected placing block {:032x} under {:032x}",
                self.code(),
                block_id,
                target_parent_id
            ),
            Self::MaxDepthExceeded {
                block_id,
                max_depth,
            } => write!(
                f,
                "[{}] block {:032x} exceeds max nesting depth {}",
                self.code(),
                block_id,
                max_depth
            ),
            Self::IndexParityMismatch { detail } => {
                write!(f, "[{}] index mismatch: {}", self.code(), detail)
            }
            Self::IncompatibleMerge {
                target_id,
                source_id,
                reason,
            } => write!(
                f,
                "[{}] cannot merge {:032x} into {:032x}: {}",
                self.code(),
                source_id,
                target_id,
                reason
            ),
            Self::InvalidPositionKey { key, reason } => {
                write!(
                    f,
                    "[{}] invalid position key {:?}: {}",
                    self.code(),
                    key,
                    reason
                )
            }
            Self::UnknownBlockType { type_id } => {
                write!(f, "[{}] unknown block type {:?}", self.code(), type_id)
            }
            Self::ChildrenDisallowed {
                parent_id,
                parent_type,
            } => write!(
                f,
                "[{}] parent {:032x} ({}) disallows children",
                self.code(),
                parent_id,
                parent_type
            ),
            Self::InvalidChildType {
                parent_type,
                child_type,
            } => write!(
                f,
                "[{}] parent type {:?} does not accept child type {:?}",
                self.code(),
                parent_type,
                child_type
            ),
            Self::InvalidProperty {
                type_id,
                property,
                reason,
            } => write!(
                f,
                "[{}] invalid property {:?} on {:?}: {}",
                self.code(),
                property,
                type_id,
                reason
            ),
            Self::TextCapabilityViolation { type_id, reason } => write!(
                f,
                "[{}] text capability violation on {:?}: {}",
                self.code(),
                type_id,
                reason
            ),
            Self::ConversionDisallowed { from_type, to_type } => write!(
                f,
                "[{}] conversion from {:?} to {:?} is disallowed",
                self.code(),
                from_type,
                to_type
            ),
            Self::OpaqueBlockEdit { block_id, type_id } => write!(
                f,
                "[{}] cannot directly edit or convert opaque preserved block {:032x} ({:?})",
                self.code(),
                block_id,
                type_id
            ),
            Self::InvalidSchema { reason } => {
                write!(f, "[{}] invalid schema definition: {}", self.code(), reason)
            }
            Self::RichText(err) => fmt::Display::fmt(err, f),
            Self::SerializationLimitExceeded { limit_name, limit } => write!(
                f,
                "[{}] codec limit {} exceeded (max={})",
                self.code(),
                limit_name,
                limit
            ),
            Self::UnsupportedSchemaVersion { version } => write!(
                f,
                "[{}] unsupported document schemaVersion {}",
                self.code(),
                version
            ),
            Self::MalformedJson { offset, reason } => write!(
                f,
                "[{}] malformed JSON at byte {}: {}",
                self.code(),
                offset,
                reason
            ),
            Self::Cancelled { phase } => {
                write!(f, "[{}] operation cancelled during {}", self.code(), phase)
            }
            Self::UnsupportedExtension { extension } => write!(
                f,
                "[{}] required extension {:?} is not registered",
                self.code(),
                extension
            ),
            Self::MigrationFailed {
                from_version,
                reason,
            } => write!(
                f,
                "[{}] migration from schemaVersion {} failed: {}",
                self.code(),
                from_version,
                reason
            ),
        }
    }
}

impl std::error::Error for DocumentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::RichText(err) => Some(err),
            _ => None,
        }
    }
}
