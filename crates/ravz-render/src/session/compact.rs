//! Multi-`ChangeSet` coalescing/compaction (`§9.6`) and canonical-byte economy reset rule (`§9.9`).

use std::collections::BTreeSet;

use ravz_doc::kernel::{ChangeSet, TransactionKind};
use ravz_doc::{BlockId, ParentId};

use crate::patch::{
    encode_decoration_patch_json, encode_patch_op_json, DecorationPatchOp, PatchOp,
};
use crate::tree::build::encode_render_tree_canonical;
use crate::tree::RenderTree;

/// Summary of `k` consecutive [`ChangeSet`]s compacted across one frame/update (`§9.3`, `§9.6`).
///
/// Create-then-delete cancels completely (`inserted` & `deleted` both drop `id`), moves of moves
/// collapse to the final placement, and `DocumentReplace` flags an immediate full reset.
#[derive(Clone, Default, Debug)]
pub struct CompactedChanges {
    pub has_document_replace: bool,
    pub inserted_blocks: BTreeSet<BlockId>,
    pub updated_blocks: BTreeSet<BlockId>,
    pub deleted_blocks: BTreeSet<BlockId>,
    pub moved_blocks: BTreeSet<BlockId>,
    pub affected_parents: BTreeSet<ParentId>,
}

impl CompactedChanges {
    #[must_use]
    pub fn from_changesets(changes: &[&ChangeSet]) -> Self {
        let mut out = Self::default();
        for cs in changes {
            if cs.kind == TransactionKind::DocumentReplace {
                out.has_document_replace = true;
            }
            for &id in &cs.inserted_blocks {
                out.deleted_blocks.remove(&id);
                out.inserted_blocks.insert(id);
            }
            for &id in &cs.updated_blocks {
                if !out.inserted_blocks.contains(&id) && !out.deleted_blocks.contains(&id) {
                    out.updated_blocks.insert(id);
                }
            }
            for &id in &cs.moved_blocks {
                if !out.inserted_blocks.contains(&id) && !out.deleted_blocks.contains(&id) {
                    out.moved_blocks.insert(id);
                }
            }
            for &id in &cs.deleted_blocks {
                if out.inserted_blocks.remove(&id) {
                    // Created then deleted within the same coalesced batch -> zero net operation!
                    out.updated_blocks.remove(&id);
                    out.moved_blocks.remove(&id);
                } else {
                    out.updated_blocks.remove(&id);
                    out.moved_blocks.remove(&id);
                    out.deleted_blocks.insert(id);
                }
            }
            for &pid in &cs.affected_parents {
                out.affected_parents.insert(pid);
            }
        }
        out
    }

    #[must_use]
    pub fn has_any_structural_or_content_change(&self) -> bool {
        self.has_document_replace
            || !self.inserted_blocks.is_empty()
            || !self.updated_blocks.is_empty()
            || !self.deleted_blocks.is_empty()
            || !self.moved_blocks.is_empty()
            || !self.affected_parents.is_empty()
    }
}

/// Deterministic economy rule (`§9.9`, `ADR R02`):
///
/// Compares the exact canonical JSON byte length of the incremental operations against the
/// canonical JSON byte length of `next_tree`. When incremental operations are non-empty and
/// `incremental_bytes >= reset_tree_bytes` (tie-break favors `reset`), emits a `Reset` instead.
#[must_use]
pub fn should_emit_economy_reset(
    content_ops: &[PatchOp],
    decoration_ops: &[DecorationPatchOp],
    next_tree: &RenderTree,
) -> bool {
    if content_ops.is_empty() {
        return false;
    }
    let mut patch_buf = String::new();
    for op in content_ops {
        encode_patch_op_json(&mut patch_buf, op);
    }
    for dop in decoration_ops {
        encode_decoration_patch_json(&mut patch_buf, dop);
    }
    // Exact O(1) lower-bound short-circuit: every serialized `BlockNode` encodes at least ~190 bytes
    // of mandatory JSON keys (`id`, `kind`, `class`, `role`, `childrenLayout`, `nestingDepth`, ...).
    // When `patch_buf.len() < next_tree.root.len() * 160`, `patch_buf.len() >= tree_json.len()` is
    // mathematically impossible, avoiding O(N) full-tree serialization on localized edits.
    if patch_buf.len() < next_tree.root.len().saturating_mul(160) {
        return false;
    }
    let tree_json = encode_render_tree_canonical(next_tree);
    patch_buf.len() >= tree_json.len()
}
