#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-doc` — Document engine: canonical UTF-8 rich text (`richtext`), normalized block store
//! (`model`), capability-based block `schema`, base-62 fractional `ordering`, structural `ops`,
//! atomic transaction `kernel`, `invariants`, bounds-checked `serialize` codec, and `migrate`.

pub mod invariants;
pub mod kernel;
pub mod migrate;
pub mod model;
pub mod ops;
pub mod ordering;
pub mod richtext;
pub mod schema;
pub mod serialize;
pub mod storage_port;

pub use invariants::{
    decode_document_with_mode, validate_document, validate_targeted, LoadMode, QuarantinedBlock,
    RecoveryDiagnostic, RecoveryReport,
};
pub use migrate::{MigrationPipeline, SchemaMigrator};
pub use model::block::{Block, BlockTypeId, MediaRef, NewBlock, PropertyMap, PropertyValue};
pub use model::document::{
    Document, DocumentMetadata, CURRENT_DOCUMENT_SCHEMA_VERSION, MAX_NESTING_DEPTH,
};
pub use model::error::DocumentError;
pub use model::ids::{BlockId, DocumentId, IdGenerator, ParentId, SeededIdGenerator};
pub use model::index::ChildrenIndex;
pub use model::snapshot::DocumentSnapshot;
pub use ops::transforms::{ChildConversionPolicy, DeletePolicy};
pub use ordering::{PositionKey, MAX_POSITION_KEY_LEN};
pub use richtext::FiniteF64;
pub use schema::{
    builtin, BlockDefinition, BlockRegistry, ChildConstraint, InlineNodeValidator,
    PropertyValidator, TextCapability, UnknownBlockPolicy,
};
pub use serialize::{
    compute_document_fingerprint, decode_document, decode_document_with_options, encode_document,
    encode_document_with_limits, parse_json_bounded, sha256_bytes, sha256_hex,
    verify_document_fingerprint, CodecLimits, Fingerprint, JsonValue,
};
pub use storage_port::{
    rebuild_document, DocumentStorage, OpRecord, SnapshotRecord, StorageError, StorageVersion,
    StoredDocument,
};

#[cfg(test)]
mod tests;
