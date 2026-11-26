use std::collections::HashMap;

use crate::{Block, BlockId, Document, ParentId, PropertyMap};

/// Localized per-transaction rollback journal (`TX-001`, `TX-002`).
///
/// Records first-touch pre-mutation state for ONLY the blocks, parent buckets, and deleted-ID
/// flags touched during a transaction—never cloning the entire `Document`.
#[derive(Default, Debug)]
pub struct RollbackJournal {
    blocks: HashMap<BlockId, Option<Block>>,
    block_extras: HashMap<BlockId, Option<PropertyMap>>,
    parents: HashMap<ParentId, Option<Vec<BlockId>>>,
    deleted_flags: HashMap<BlockId, bool>,
    metadata: Option<PropertyMap>,
}

impl RollbackJournal {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Captures the pre-tx document metadata on first touch.
    pub fn record_metadata(&mut self, doc: &Document) {
        if self.metadata.is_none() {
            self.metadata = Some(doc.metadata.attributes.clone());
        }
    }

    /// Captures the pre-tx [`Block`] slot (or `None` if absent) on first touch.
    pub fn record_block(&mut self, doc: &Document, id: BlockId) {
        self.blocks
            .entry(id)
            .or_insert_with(|| doc.block(id).cloned());
        self.block_extras
            .entry(id)
            .or_insert_with(|| doc.snapshot_block_extras(id));
        self.record_deleted_flag(doc, id);
    }

    /// Records that `id` was absent (and not retired) prior to the current operation.
    pub fn record_newly_inserted(&mut self, id: BlockId) {
        self.blocks.entry(id).or_insert(None);
        self.block_extras.entry(id).or_insert(None);
        self.deleted_flags.entry(id).or_insert(false);
    }

    /// Captures the pre-tx child ID vector of `parent` on first touch (`O(siblings)`).
    pub fn record_parent(&mut self, doc: &Document, parent: ParentId) {
        self.parents
            .entry(parent)
            .or_insert_with(|| doc.snapshot_parent_children(parent));
    }

    /// Captures `parent`'s child ID vector AND every direct child block of `parent`
    /// (invoked when a localized sibling rebalance may mutate sibling `PositionKey`s).
    pub fn record_parent_and_siblings(&mut self, doc: &Document, parent: ParentId) {
        self.record_parent(doc, parent);
        let child_ids: Vec<BlockId> = doc.children_of(parent).to_vec();
        for cid in child_ids {
            self.record_block(doc, cid);
        }
    }

    /// Captures every block and parent bucket in `root_id`'s subtree prior to cascade/reparent.
    pub fn record_subtree(&mut self, doc: &Document, root_id: BlockId) {
        let subtree_ids = doc.collect_subtree_ids_preorder(root_id);
        for id in subtree_ids {
            self.record_block(doc, id);
            self.record_parent(doc, ParentId::Block(id));
        }
    }

    /// Captures whether `id` was in `doc.deleted_block_ids` on first touch.
    pub fn record_deleted_flag(&mut self, doc: &Document, id: BlockId) {
        self.deleted_flags
            .entry(id)
            .or_insert_with(|| doc.was_block_deleted(id));
    }

    /// Replays all captured pre-mutation entries back onto `doc`, restoring `doc` bit-for-bit.
    pub fn rollback(self, doc: &mut Document) {
        for (id, prev_block) in self.blocks {
            doc.restore_block_raw(id, prev_block);
        }
        for (id, prev_extras) in self.block_extras {
            doc.restore_block_extras_raw(id, prev_extras);
        }
        for (parent, prev_children) in self.parents {
            doc.restore_parent_children_raw(parent, prev_children);
        }
        for (id, was_deleted) in self.deleted_flags {
            doc.set_deleted_flag_raw(id, was_deleted);
        }
        if let Some(prev_meta) = self.metadata {
            doc.metadata.attributes = prev_meta;
        }
    }
}
