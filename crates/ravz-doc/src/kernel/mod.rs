//! Kernel — Localized journaled atomic transaction executor (`O(ops_in_tx)`),
//! `PositionMap`, and granular `ChangeSet` builder.

pub mod changeset;
pub mod error;
pub mod executor;
pub mod journal;
pub mod mapping;
pub mod selection;

pub use crate::ops::operation::{
    CoalesceHint, DeletedSubtree, ExecutedOp, Operation, TransactionPlan, MAX_OPS_PER_TX,
};
pub use crate::richtext::{Mark, MarkKind, MarkSet, RichText};
pub use changeset::{
    ChangeSet, ChangeSetBuilder, MarkChangeDescriptor, TextEditDescriptor, TransactionKind,
    TransactionOrigin,
};
pub use error::TransactionError;
pub use executor::{TransactionExecutor, TransactionOutcome};
pub use journal::RollbackJournal;
pub use mapping::{compute_delete_fallback, Bias, MappedPosition, PositionMap, PositionStep};
pub use selection::{Selection, SelectionDirection, TextPosition};
