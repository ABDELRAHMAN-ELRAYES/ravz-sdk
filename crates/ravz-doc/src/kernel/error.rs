use std::fmt;

use crate::richtext::RichTextError;
use crate::DocumentError;

/// Stable error taxonomy for `ravz-doc` (`TX-*`, `MAP-*`, and pass-through `ID-*`/`STR-*`/`ORD-*`/`SCH-*`/`TXT-*`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TransactionError {
    /// `TX-ATOMIC-ROLLBACK`: Transaction aborted and rolled back atomically.
    AtomicRollback { reason: String },
    /// `TX-LIMIT-EXCEEDED`: Transaction exceeded `MAX_OPS_PER_TX`.
    LimitExceeded {
        limit_name: &'static str,
        limit: usize,
    },
    /// `TX-EMPTY-PLAN`: Transaction plan contained zero operations.
    EmptyPlan,
    /// `TX-PRECONDITION-FAILED`: Operation precondition failed before mutation.
    PreconditionFailed { reason: &'static str },
    /// `MAP-INVALID-BOUNDARY`: Position mapping encountered an invalid UTF-8 boundary.
    InvalidBoundary { offset: usize, len: usize },
    /// `EXT-NORMALIZE-LOOP`: Bounded transaction normalizer exceeded `MAX_NORMALIZE_PASSES`.
    NormalizeLoopExceeded { max_passes: usize },
    /// Underlying `ravz-doc` error preserving its exact stable error code.
    Document(DocumentError),
    /// Underlying `ravz-doc` error preserving its exact stable error code.
    RichText(RichTextError),
}

impl TransactionError {
    /// Canonical stable string error code.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::AtomicRollback { .. } => "TX-ATOMIC-ROLLBACK",
            Self::LimitExceeded { .. } => "TX-LIMIT-EXCEEDED",
            Self::EmptyPlan => "TX-EMPTY-PLAN",
            Self::PreconditionFailed { .. } => "TX-PRECONDITION-FAILED",
            Self::InvalidBoundary { .. } => "MAP-INVALID-BOUNDARY",
            Self::NormalizeLoopExceeded { .. } => "EXT-NORMALIZE-LOOP",
            Self::Document(err) => err.code(),
            Self::RichText(err) => err.code(),
        }
    }
}

impl From<DocumentError> for TransactionError {
    fn from(value: DocumentError) -> Self {
        Self::Document(value)
    }
}

impl From<RichTextError> for TransactionError {
    fn from(value: RichTextError) -> Self {
        Self::RichText(value)
    }
}

impl fmt::Display for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AtomicRollback { reason } => {
                write!(f, "[{}] transaction rolled back: {}", self.code(), reason)
            }
            Self::LimitExceeded { limit_name, limit } => write!(
                f,
                "[{}] transaction limit {} exceeded (max={})",
                self.code(),
                limit_name,
                limit
            ),
            Self::EmptyPlan => write!(
                f,
                "[{}] transaction plan contains no operations",
                self.code()
            ),
            Self::PreconditionFailed { reason } => {
                write!(f, "[{}] precondition failed: {}", self.code(), reason)
            }
            Self::InvalidBoundary { offset, len } => write!(
                f,
                "[{}] mapped offset {} invalid for length {}",
                self.code(),
                offset,
                len
            ),
            Self::NormalizeLoopExceeded { max_passes } => write!(
                f,
                "[{}] extension normalizer exceeded max {} passes",
                self.code(),
                max_passes
            ),
            Self::Document(err) => fmt::Display::fmt(err, f),
            Self::RichText(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl std::error::Error for TransactionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Document(err) => Some(err),
            Self::RichText(err) => Some(err),
            _ => None,
        }
    }
}
