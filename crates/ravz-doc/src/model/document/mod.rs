//! Canonical normalized block document container, positioning, and raw mutation primitives.

mod positioning;
mod raw_mutation;

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::block::{Block, BlockTypeId, PropertyMap, PropertyValue};
use crate::model::error::DocumentError;
use crate::model::ids::{BlockId, DocumentId, IdGenerator, ParentId};
use crate::model::index::ChildrenIndex;

/// Current canonical document envelope schema version (`contracts/versions.json`).
pub const CURRENT_DOCUMENT_SCHEMA_VERSION: u32 = 1;

/// Default maximum permitted block nesting depth (`STR-002`: `1` = root block, `<= 32`).
pub const MAX_NESTING_DEPTH: usize = 32;

/// Document-level metadata (application-defined non-rendering attributes such as title or tags).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct DocumentMetadata {
    pub attributes: BTreeMap<String, PropertyValue>,
}

/// Canonical normalized block document (`ADR-D01`).
///
/// - `blocks`: Single authoritative source of truth for block existence, `parent_id`, and `position`.
/// - `children_index`: Derived ordered index, deterministically rebuildable via [`Self::rebuild_indexes`].
/// - `deleted_block_ids`: Non-reuse guard preventing deleted IDs from ever being re-inserted (`ID-002`).
#[derive(Clone, Debug)]
pub struct Document {
    pub id: DocumentId,
    pub schema_version: u32,
    pub metadata: DocumentMetadata,
    pub(crate) blocks: HashMap<BlockId, Block>,
    pub(crate) children_index: ChildrenIndex,
    pub(crate) deleted_block_ids: HashSet<BlockId>,
    pub(crate) required_extensions: Vec<String>,
    pub(crate) envelope_extras: PropertyMap,
    pub(crate) block_extras: BTreeMap<BlockId, PropertyMap>,
}

impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.schema_version == other.schema_version
            && self.metadata == other.metadata
            && self.blocks == other.blocks
            && self.children_index == other.children_index
            && self.required_extensions == other.required_extensions
            && self.envelope_extras == other.envelope_extras
            && self.block_extras == other.block_extras
    }
}

impl Eq for Document {}

impl Document {
    /// Creates an empty [`Document`] with a validated `DocumentId`.
    #[must_use]
    pub fn new(id: DocumentId) -> Self {
        Self {
            id,
            schema_version: CURRENT_DOCUMENT_SCHEMA_VERSION,
            metadata: DocumentMetadata::default(),
            blocks: HashMap::new(),
            children_index: ChildrenIndex::new(),
            deleted_block_ids: HashSet::new(),
            required_extensions: Vec::new(),
            envelope_extras: PropertyMap::new(),
            block_extras: BTreeMap::new(),
        }
    }

    /// Creates an empty [`Document`] minting its ID from `id_gen`.
    pub fn with_generator(id_gen: &mut dyn IdGenerator) -> Self {
        Self::new(id_gen.next_document_id())
    }

    /// O(1) lookup of a block by [`BlockId`].
    #[must_use]
    pub fn block(&self, id: BlockId) -> Option<&Block> {
        self.blocks.get(&id)
    }

    /// Returns the total number of active blocks in the document.
    #[must_use]
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Returns ordered root-level [`BlockId`]s (`ParentId::Root`).
    #[must_use]
    pub fn root_block_ids(&self) -> &[BlockId] {
        self.children_index.children_of(ParentId::Root)
    }

    /// O(1) lookup of ordered direct children for `parent`.
    #[must_use]
    pub fn children_of(&self, parent: ParentId) -> &[BlockId] {
        self.children_index.children_of(parent)
    }

    /// Read-only view of the canonical block map.
    #[must_use]
    pub fn blocks(&self) -> &HashMap<BlockId, Block> {
        &self.blocks
    }

    /// Read-only view of the derived `children_by_parent` index.
    #[must_use]
    pub fn children_index(&self) -> &ChildrenIndex {
        &self.children_index
    }

    /// Read-only view of retired/deleted [`BlockId`]s guarded against reuse (`ID-002`).
    #[must_use]
    pub fn deleted_block_ids(&self) -> &HashSet<BlockId> {
        &self.deleted_block_ids
    }

    /// Checks whether `id` was previously deleted in this document session.
    #[must_use]
    pub fn was_block_deleted(&self, id: BlockId) -> bool {
        self.deleted_block_ids.contains(&id)
    }

    /// Returns sorted list of extension namespaces required to interpret this document.
    #[must_use]
    pub fn required_extensions(&self) -> &[String] {
        &self.required_extensions
    }

    /// Sets `requiredExtensions`, normalizing into sorted deduplicated canonical order.
    pub fn set_required_extensions(&mut self, mut extensions: Vec<String>) {
        extensions.sort();
        extensions.dedup();
        self.required_extensions = extensions;
    }

    /// Preserved unknown top-level envelope fields from newer minor/extension writers.
    #[must_use]
    pub fn envelope_extras(&self) -> &PropertyMap {
        &self.envelope_extras
    }

    /// Replaces preserved unknown top-level envelope fields.
    pub fn set_envelope_extras(&mut self, extras: PropertyMap) {
        self.envelope_extras = extras;
    }

    /// Preserved unknown fields attached to `id`, if any.
    #[must_use]
    pub fn block_extras(&self, id: BlockId) -> Option<&PropertyMap> {
        self.block_extras.get(&id)
    }

    /// Sets or clears preserved unknown fields attached to `id`.
    pub fn set_block_extras(&mut self, id: BlockId, extras: PropertyMap) {
        if extras.is_empty() {
            self.block_extras.remove(&id);
        } else {
            self.block_extras.insert(id, extras);
        }
    }

    /// Rebuilds the derived `children_by_parent` index deterministically from canonical `blocks` (`STR-003`).
    pub fn rebuild_indexes(&mut self) {
        self.children_index = ChildrenIndex::rebuild_from(&self.blocks);
    }

    /// Returns all active [`BlockId`]s in deterministic pre-order depth-first document traversal.
    #[must_use]
    pub fn traverse_preorder(&self) -> Vec<BlockId> {
        let mut result = Vec::with_capacity(self.blocks.len());
        let mut stack: Vec<BlockId> = self.root_block_ids().iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            result.push(id);
            let children = self.children_of(ParentId::Block(id));
            for &child_id in children.iter().rev() {
                stack.push(child_id);
            }
        }
        result
    }

    /// Computes 1-based nesting depth of `id` (`1` for a root-level block) and detects cycles (`STR-002`).
    pub fn nesting_depth(&self, id: BlockId) -> Result<usize, DocumentError> {
        let mut depth = 1usize;
        let mut current = self
            .blocks
            .get(&id)
            .ok_or(DocumentError::BlockNotFound {
                raw_id: id.as_u128(),
            })?
            .parent_id;

        let mut visited = 0usize;
        while let ParentId::Block(parent_id) = current {
            if parent_id == id {
                return Err(DocumentError::CycleDetected {
                    block_id: id.as_u128(),
                    target_parent_id: parent_id.as_u128(),
                });
            }
            depth += 1;
            visited += 1;
            if depth > MAX_NESTING_DEPTH {
                if visited > self.blocks.len() {
                    return Err(DocumentError::CycleDetected {
                        block_id: id.as_u128(),
                        target_parent_id: parent_id.as_u128(),
                    });
                }
                return Err(DocumentError::MaxDepthExceeded {
                    block_id: id.as_u128(),
                    max_depth: MAX_NESTING_DEPTH,
                });
            }
            let parent = self
                .blocks
                .get(&parent_id)
                .ok_or(DocumentError::MissingParent {
                    block_id: id.as_u128(),
                    missing_parent_id: parent_id.as_u128(),
                })?;
            current = parent.parent_id;
        }
        Ok(depth)
    }

    /// Computes the maximum subtree height below `id` (`0` if `id` has no children).
    pub(crate) fn subtree_below_depth(&self, id: BlockId) -> usize {
        let mut max_rel = 0usize;
        let mut stack: Vec<(BlockId, usize)> = vec![(id, 0)];
        while let Some((curr, rel)) = stack.pop() {
            if rel > max_rel {
                max_rel = rel;
            }
            for &child in self.children_of(ParentId::Block(curr)) {
                stack.push((child, rel + 1));
            }
        }
        max_rel
    }

    /// Collects `root_id` and its entire subtree in pre-order (`O(subtree)`).
    #[must_use]
    pub fn collect_subtree_ids_preorder(&self, root_id: BlockId) -> Vec<BlockId> {
        let mut out = Vec::new();
        if !self.blocks.contains_key(&root_id) {
            return out;
        }
        let mut stack = vec![root_id];
        while let Some(curr) = stack.pop() {
            out.push(curr);
            let children = self.children_of(ParentId::Block(curr));
            for &ch in children.iter().rev() {
                stack.push(ch);
            }
        }
        out
    }

    /// Placeholder helper referencing `BlockTypeId` cleanly when needed.
    #[allow(dead_code)]
    fn _type_check_marker(&self, _t: &BlockTypeId) {}
}
