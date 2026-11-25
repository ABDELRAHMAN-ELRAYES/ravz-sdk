use ravz_doc::kernel::{CoalesceHint, Operation, Selection};
use ravz_doc::BlockId;

/// Single grouped undo/redo entry storing exact forward and inverse [`Operation`] sequences.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HistoryEntry {
    pub group_id: u64,
    pub created_at_ms: u64,
    pub last_timestamp_ms: u64,
    pub block_scope: Option<BlockId>,
    pub coalesce_hint: CoalesceHint,
    /// Forward operations in chronological execution order (replayed on Redo).
    pub forward_ops: Vec<Operation>,
    /// Inverse operations in exact LIFO execution order (replayed sequentially on Undo).
    pub inverse_ops: Vec<Operation>,
    pub selection_before: Selection,
    pub selection_after: Selection,
    pub approx_bytes: usize,
}

impl HistoryEntry {
    #[must_use]
    pub fn compute_bytes(
        forward_ops: &[Operation],
        inverse_ops: &[Operation],
        selection_before: &Selection,
        selection_after: &Selection,
    ) -> usize {
        96 + forward_ops
            .iter()
            .map(Operation::approx_bytes)
            .sum::<usize>()
            + inverse_ops
                .iter()
                .map(Operation::approx_bytes)
                .sum::<usize>()
            + selection_before.approx_bytes()
            + selection_after.approx_bytes()
    }
}
