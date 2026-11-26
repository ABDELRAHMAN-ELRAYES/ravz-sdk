//! Cheap, immutable, `Send + Sync` document snapshot handle for downstream readers and renderers.

use std::sync::Arc;

use crate::model::block::Block;
use crate::model::document::{Document, DocumentMetadata};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, DocumentId, ParentId};
use crate::serialize::{compute_document_fingerprint, Fingerprint};

/// Immutable, thread-safe (`Send + Sync`) snapshot of a [`Document`] at a point in time.
///
/// Cloning a `DocumentSnapshot` is `O(1)` (`Arc::clone`), and subsequent mutations on the source
/// `Document` can never be observed through an existing snapshot.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DocumentSnapshot {
    inner: Arc<Document>,
}

// Compile-time proof that `DocumentSnapshot` is `Send + Sync` and `Document` is `Send`.
const _: fn() = || {
    fn assert_send<T: Send>() {}
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send::<Document>();
    assert_send_sync::<DocumentSnapshot>();
};

impl DocumentSnapshot {
    /// Captures an immutable snapshot of `doc`.
    #[must_use]
    pub fn capture(doc: &Document) -> Self {
        Self {
            inner: Arc::new(doc.clone()),
        }
    }

    #[must_use]
    pub fn id(&self) -> DocumentId {
        self.inner.id
    }

    #[must_use]
    pub fn schema_version(&self) -> u32 {
        self.inner.schema_version
    }

    #[must_use]
    pub fn metadata(&self) -> &DocumentMetadata {
        &self.inner.metadata
    }

    #[must_use]
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.inner.block(id)
    }

    #[must_use]
    pub fn children_of(&self, parent: ParentId) -> &[BlockId] {
        self.inner.children_of(parent)
    }

    #[must_use]
    pub fn traverse_preorder(&self) -> Vec<BlockId> {
        self.inner.traverse_preorder()
    }

    #[must_use]
    pub fn block_count(&self) -> usize {
        self.inner.block_count()
    }

    /// Computes the deterministic SHA-256 content fingerprint of this immutable snapshot.
    pub fn fingerprint(&self) -> Result<Fingerprint, DocumentError> {
        compute_document_fingerprint(&self.inner)
    }

    /// Read-only reference to the underlying immutable [`Document`].
    #[must_use]
    pub fn as_document(&self) -> &Document {
        &self.inner
    }
}
