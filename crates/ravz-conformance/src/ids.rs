use ravz_doc::{BlockId, DocumentId, IdGenerator};

/// Monotonic sequential [`IdGenerator`] (`1, 2, 3, ...`) for deterministic unit tests,
/// property suites, and conformance vectors.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeterministicIdGenerator {
    next_block: u128,
    next_doc: u128,
}

impl Default for DeterministicIdGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl DeterministicIdGenerator {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            next_block: 1,
            next_doc: 1,
        }
    }

    #[must_use]
    pub const fn starting_at(first_doc: u128, first_block: u128) -> Self {
        Self {
            next_block: if first_block == 0 { 1 } else { first_block },
            next_doc: if first_doc == 0 { 1 } else { first_doc },
        }
    }

    #[must_use]
    pub fn peek_next_block_id(&self) -> BlockId {
        BlockId::new(self.next_block).unwrap_or(BlockId::MIN)
    }

    pub fn reset(&mut self) {
        self.next_block = 1;
        self.next_doc = 1;
    }
}

impl IdGenerator for DeterministicIdGenerator {
    fn next_block_id(&mut self) -> BlockId {
        let current = self.next_block;
        self.next_block = self.next_block.saturating_add(1);
        BlockId::new(current).unwrap_or(BlockId::MIN)
    }

    fn next_document_id(&mut self) -> DocumentId {
        let current = self.next_doc;
        self.next_doc = self.next_doc.saturating_add(1);
        DocumentId::new(current).unwrap_or(DocumentId::MIN)
    }
}
