//! Structured error taxonomy for `ravz-render`, mapping every failure to a registered [`Code`].

use std::fmt;

use ravz_doc::{codes, Code};

use crate::config::OffsetUnit;

/// Total, panic-free error type returned across `ravz-render` operations.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RenderError {
    /// Resource limit exceeded (`REN-019`..`REN-028`).
    LimitExceeded {
        code: Code,
        limit_name: &'static str,
        limit: usize,
        actual: usize,
    },
    /// Cooperative cancellation hook fired (`SER-CANCELLED`).
    Cancelled,
    /// Offset out of bounds, mid-codepoint, mid-surrogate, or mid-atom (`REN-010`).
    InvalidOffset {
        unit: OffsetUnit,
        offset: u32,
        detail: String,
    },
    /// ViewRegistry failed schema consistency, duplicate, transform, or fallback validation (`REN-016`).
    InvalidViewRegistry { detail: String },
    /// SelectionView references a missing block or invalid offset (`REN-017`).
    InvalidSelection { detail: String },
    /// Patch sequence failed validation during `patch::apply` (`REN-004` / `PATCH_INVALID`).
    PatchInvalid { detail: String },
    /// Epoch gap, duplicate, or discontinuity requires a full `reset` (`REN-014` / `RESYNC_REQUIRED`).
    ResyncRequired {
        expected_epoch: u64,
        actual_epoch: u64,
        detail: String,
    },
    /// Geometry report or query carries an outdated or mismatched epoch (`REN-018` / `STALE_GEOMETRY`).
    StaleGeometry {
        expected_epoch: u64,
        actual_epoch: u64,
    },
    /// Geometry answer is unavailable for an unmeasured or unmaterialized block (`GEOMETRY_UNAVAILABLE`).
    GeometryUnavailable { block_raw_id: u128 },
    /// Invalid caller argument (`INVALID_ARGUMENT`).
    InvalidArgument { detail: String },
    /// Internal consistency guard tripped safely without panicking (`INTERNAL_RENDER_INVARIANT`).
    InternalInvariant { detail: String },
}

impl RenderError {
    /// Returns the registered SDK [`Code`] for this error (`contracts/errors/codes.json`).
    #[must_use]
    pub const fn code(&self) -> Code {
        match self {
            Self::LimitExceeded { code, .. } => *code,
            Self::Cancelled => codes::SER_CANCELLED,
            Self::InvalidOffset { .. } => codes::REN_010,
            Self::InvalidViewRegistry { .. } => codes::REN_016,
            Self::InvalidSelection { .. } => codes::REN_017,
            Self::PatchInvalid { .. } => codes::PATCH_INVALID,
            Self::ResyncRequired { .. } => codes::RESYNC_REQUIRED,
            Self::StaleGeometry { .. } => codes::STALE_GEOMETRY,
            Self::GeometryUnavailable { .. } => codes::GEOMETRY_UNAVAILABLE,
            Self::InvalidArgument { .. } => codes::INVALID_ARGUMENT,
            Self::InternalInvariant { .. } => codes::INTERNAL_RENDER_INVARIANT,
        }
    }

    /// Returns the secondary `REN-*` invariant code when a runtime error corresponds to a `REN` law.
    #[must_use]
    pub const fn invariant_code(&self) -> Code {
        match self {
            Self::PatchInvalid { .. } => codes::REN_004,
            Self::ResyncRequired { .. } => codes::REN_014,
            Self::StaleGeometry { .. } => codes::REN_018,
            other => other.code(),
        }
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LimitExceeded {
                code,
                limit_name,
                limit,
                actual,
            } => write!(
                f,
                "{}: render limit '{}' exceeded (actual {}, limit {})",
                code, limit_name, actual, limit
            ),
            Self::Cancelled => write!(f, "{}: render operation cancelled", codes::SER_CANCELLED),
            Self::InvalidOffset {
                unit,
                offset,
                detail,
            } => write!(
                f,
                "{}: invalid {} offset {}: {}",
                codes::REN_010,
                unit.as_str(),
                offset,
                detail
            ),
            Self::InvalidViewRegistry { detail } => {
                write!(f, "{}: invalid view registry: {}", codes::REN_016, detail)
            }
            Self::InvalidSelection { detail } => {
                write!(f, "{}: invalid selection view: {}", codes::REN_017, detail)
            }
            Self::PatchInvalid { detail } => {
                write!(f, "{}: invalid patch: {}", codes::PATCH_INVALID, detail)
            }
            Self::ResyncRequired {
                expected_epoch,
                actual_epoch,
                detail,
            } => write!(
                f,
                "{}: resync required (expected epoch {}, got {}): {}",
                codes::RESYNC_REQUIRED,
                expected_epoch,
                actual_epoch,
                detail
            ),
            Self::StaleGeometry {
                expected_epoch,
                actual_epoch,
            } => write!(
                f,
                "{}: stale geometry (expected epoch {}, got {})",
                codes::STALE_GEOMETRY,
                expected_epoch,
                actual_epoch
            ),
            Self::GeometryUnavailable { block_raw_id } => write!(
                f,
                "{}: geometry unavailable for block {}",
                codes::GEOMETRY_UNAVAILABLE,
                block_raw_id
            ),
            Self::InvalidArgument { detail } => {
                write!(f, "{}: {}", codes::INVALID_ARGUMENT, detail)
            }
            Self::InternalInvariant { detail } => {
                write!(f, "{}: {}", codes::INTERNAL_RENDER_INVARIANT, detail)
            }
        }
    }
}

impl std::error::Error for RenderError {}
