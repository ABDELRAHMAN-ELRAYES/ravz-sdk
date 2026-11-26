//! Pure persistence port (`DocumentStorage` trait + deterministic `rebuild_document`, ADR D10).
//!
//! Defines the contract hosts implement to persist canonical snapshots and resolved operation logs.
//! `ravz-doc` never performs file, database, or network I/O itself (`SYS-ADR-002`).

use std::fmt;

use crate::kernel::{TransactionExecutor, TransactionPlan};
use crate::model::document::Document;
use crate::model::error::DocumentError;
use crate::model::ids::{DocumentId, IdGenerator};
use crate::schema::BlockRegistry;
use crate::serialize::decode_document;

/// Opaque storage concurrency token owned by the host persistence backend (`ADR S06`).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct StorageVersion(pub String);

/// Classified persistence error returned by host [`DocumentStorage`] implementations.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StorageError {
    NotFound(DocumentId),
    Conflict {
        expected: Option<StorageVersion>,
        actual: StorageVersion,
    },
    Io(String),
    Corrupt(String),
    Unsupported(String),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "document {id} not found in storage"),
            Self::Conflict { expected, actual } => {
                write!(
                    f,
                    "storage version conflict: expected {expected:?}, actual {actual:?}"
                )
            }
            Self::Io(msg) => write!(f, "storage I/O error: {msg}"),
            Self::Corrupt(msg) => write!(f, "storage payload corrupt: {msg}"),
            Self::Unsupported(msg) => write!(f, "storage operation unsupported: {msg}"),
        }
    }
}

impl std::error::Error for StorageError {}

/// Single atomic, idempotent transaction log record keyed by host-assigned `tx_id`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OpRecord {
    pub tx_id: u64,
    pub plan: TransactionPlan,
}

/// Canonical serialized snapshot covering `covered_ops` prior operation records.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SnapshotRecord {
    pub document_json: String,
    pub covered_ops: usize,
}

/// Complete persisted representation loaded from a host [`DocumentStorage`] backend.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StoredDocument {
    pub snapshot: SnapshotRecord,
    pub pending_ops: Vec<OpRecord>,
    pub version: StorageVersion,
}

/// Synchronous persistence port implemented by host applications (or Phase 10 adapters).
///
/// Implementations must guarantee:
/// - `append_ops` is atomic and idempotent by `OpRecord::tx_id`.
/// - `append_ops` and `write_snapshot` enforce optimistic concurrency when `expected` is `Some`.
pub trait DocumentStorage {
    fn load(&self, doc_id: DocumentId) -> Result<StoredDocument, StorageError>;

    fn append_ops(
        &mut self,
        doc_id: DocumentId,
        ops: &[OpRecord],
        expected: Option<&StorageVersion>,
    ) -> Result<StorageVersion, StorageError>;

    fn write_snapshot(
        &mut self,
        doc_id: DocumentId,
        snapshot: SnapshotRecord,
        expected: Option<&StorageVersion>,
    ) -> Result<StorageVersion, StorageError>;
}

/// Deterministically reconstructs a validated [`Document`] from a persisted [`StoredDocument`] by
/// decoding its canonical snapshot and replaying all pending [`OpRecord`] transactions in order.
pub fn rebuild_document(
    stored: &StoredDocument,
    registry: &BlockRegistry,
    id_gen: &mut dyn IdGenerator,
) -> Result<Document, DocumentError> {
    let mut doc = decode_document(&stored.snapshot.document_json, registry)?;
    for (idx, record) in stored.pending_ops.iter().enumerate() {
        TransactionExecutor::execute(&mut doc, registry, id_gen, (idx as u64) + 1, &record.plan)
            .map_err(|tx_err| DocumentError::MalformedJson {
                offset: 0,
                reason: format!("failed replaying tx {}: {tx_err}", record.tx_id),
            })?;
    }
    Ok(doc)
}
