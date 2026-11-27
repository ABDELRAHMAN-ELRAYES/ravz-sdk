//! Deterministic placeholder descriptors for unknown block kinds and unknown inline atoms (`§10.4`).

/// Reason a block rendered as a `ViewClass::Placeholder` (`REN-009`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum UnknownReason {
    /// Block kind is absent from `BlockRegistry` (preserved opaque block under `PreserveInert`).
    UnregisteredBlockKind,
    /// Custom block kind is registered in `BlockRegistry` without a `ViewSpec` in `ViewRegistry`.
    MissingViewSpec,
}

impl UnknownReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnregisteredBlockKind => "unregistered-block-kind",
            Self::MissingViewSpec => "missing-view-spec",
        }
    }
}

/// Metadata attached to a `ViewClass::Placeholder` node (`REN-009`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PlaceholderDescriptor {
    pub bounded_kind_label: String,
    pub reason: UnknownReason,
}

/// Metadata attached to an inline atom run (`InlineSegment::InlineNode`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UnknownAtomDescriptor {
    pub kind: String,
    pub is_known: bool,
    pub label: String,
}
