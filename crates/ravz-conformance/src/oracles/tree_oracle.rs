use std::collections::BTreeSet;

use ravz_doc::richtext::RichText;
use ravz_doc::{
    BlockId, BlockRegistry, BlockTypeId, ChildConversionPolicy, DeletePolicy, Document, DocumentId,
    NewBlock, ParentId, PropertyMap, TextCapability, MAX_NESTING_DEPTH,
};

/// Deliberately naive nested-tree node (`Vec<NaiveNode>` children, zero `HashMap`, zero `PositionKey`).
///
/// Serves as an independent reference oracle to verify `ravz-doc`'s normalized block
/// store, derived `ChildrenIndex`, and fractional `PositionKey` rebalancing.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NaiveNode {
    pub id: BlockId,
    pub block_type: BlockTypeId,
    pub content: RichText,
    pub properties: PropertyMap,
    pub children: Vec<NaiveNode>,
}

/// Independent nested-tree reference model of a block document.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NaiveTreeOracle {
    pub id: DocumentId,
    pub roots: Vec<NaiveNode>,
    pub deleted_ids: BTreeSet<BlockId>,
}

impl NaiveTreeOracle {
    #[must_use]
    pub const fn new(id: DocumentId) -> Self {
        Self {
            id,
            roots: Vec::new(),
            deleted_ids: BTreeSet::new(),
        }
    }

    #[must_use]
    pub fn block_count(&self) -> usize {
        count_nodes(&self.roots)
    }

    #[must_use]
    pub fn traverse_preorder(&self) -> Vec<BlockId> {
        let mut out = Vec::new();
        collect_preorder(&self.roots, &mut out);
        out
    }

    /// Inserts `node` under `parent` immediately after `after_sibling` (`None` = index 0).
    pub fn insert_node(
        &mut self,
        parent: ParentId,
        after_sibling: Option<BlockId>,
        node: NaiveNode,
    ) -> bool {
        let siblings = match parent {
            ParentId::Root => &mut self.roots,
            ParentId::Block(pid) => {
                let Some(parent_node) = find_node_mut(&mut self.roots, pid) else {
                    return false;
                };
                &mut parent_node.children
            }
        };

        let idx = match after_sibling {
            None => 0,
            Some(sib_id) => {
                let Some(pos) = siblings.iter().position(|n| n.id == sib_id) else {
                    return false;
                };
                pos + 1
            }
        };
        siblings.insert(idx, node);
        true
    }

    /// Removes `block_id` under `DeletePolicy::Cascade` or `DeletePolicy::ReparentChildren`.
    pub fn remove_node(&mut self, block_id: BlockId, policy: DeletePolicy) -> bool {
        remove_in_list(&mut self.roots, block_id, policy, &mut self.deleted_ids)
    }

    /// Moves `block_id` (and its subtree) under `new_parent` immediately after `after_sibling`.
    pub fn move_node(
        &mut self,
        block_id: BlockId,
        new_parent: ParentId,
        after_sibling: Option<BlockId>,
    ) -> bool {
        if after_sibling == Some(block_id) {
            if self.parent_of(block_id) == Some(new_parent) {
                return true;
            }
            return false;
        }
        let Some(extracted) = extract_node(&mut self.roots, block_id) else {
            return false;
        };
        self.insert_node(new_parent, after_sibling, extracted)
    }

    /// Splits `block_id` at `byte_offset`, inserting `new_id` right after `block_id`.
    pub fn split_node(
        &mut self,
        block_id: BlockId,
        byte_offset: usize,
        new_id: BlockId,
        new_type: BlockTypeId,
        new_props: PropertyMap,
        plain_text_new: bool,
    ) -> bool {
        split_in_list(
            &mut self.roots,
            block_id,
            byte_offset,
            new_id,
            new_type,
            new_props,
            plain_text_new,
        )
    }

    /// Merges adjacent `source_id` into `target_id`.
    pub fn merge_nodes(&mut self, target_id: BlockId, source_id: BlockId) -> bool {
        merge_in_list(&mut self.roots, target_id, source_id, &mut self.deleted_ids)
    }

    /// Changes `block_id`'s type, content, properties, and applies `child_policy`.
    pub fn change_node_type(
        &mut self,
        block_id: BlockId,
        new_type: BlockTypeId,
        adapted_content: RichText,
        new_props: PropertyMap,
        child_policy: ChildConversionPolicy,
        has_incompatible_children: bool,
    ) -> bool {
        change_type_in_list(
            &mut self.roots,
            block_id,
            new_type,
            adapted_content,
            new_props,
            child_policy,
            has_incompatible_children,
            &mut self.deleted_ids,
        )
    }

    /// Replaces `properties` on `block_id`.
    pub fn set_properties(&mut self, block_id: BlockId, props: PropertyMap) -> bool {
        if let Some(node) = find_node_mut(&mut self.roots, block_id) {
            node.properties = props;
            true
        } else {
            false
        }
    }

    #[must_use]
    pub fn parent_of(&self, target: BlockId) -> Option<ParentId> {
        find_parent(&self.roots, ParentId::Root, target)
    }

    /// Asserts full structural, ordering, content, property, and deleted-ID equivalence between
    /// this naive nested tree and `doc`.
    pub fn assert_equivalent(&self, doc: &Document, registry: &BlockRegistry) {
        doc.validate(registry)
            .expect("Document::validate failed during oracle check");
        assert_eq!(self.id, doc.id, "DocumentId mismatch");
        assert_eq!(
            self.block_count(),
            doc.block_count(),
            "active block count mismatch"
        );
        assert_eq!(
            self.traverse_preorder(),
            doc.traverse_preorder(),
            "preorder traversal mismatch"
        );

        let expected_roots: Vec<BlockId> = self.roots.iter().map(|n| n.id).collect();
        assert_eq!(
            expected_roots.as_slice(),
            doc.root_block_ids(),
            "root_block_ids mismatch"
        );

        verify_subtree_against_doc(&self.roots, ParentId::Root, doc);

        let doc_deleted: BTreeSet<BlockId> = doc.deleted_block_ids().iter().copied().collect();
        assert_eq!(self.deleted_ids, doc_deleted, "deleted_block_ids mismatch");
    }
}

fn verify_subtree_against_doc(nodes: &[NaiveNode], expected_parent: ParentId, doc: &Document) {
    let expected_ids: Vec<BlockId> = nodes.iter().map(|n| n.id).collect();
    assert_eq!(
        expected_ids.as_slice(),
        doc.children_of(expected_parent),
        "children_of({expected_parent:?}) mismatch"
    );

    for node in nodes {
        let block = doc
            .block(node.id)
            .unwrap_or_else(|| panic!("missing block {} in Document", node.id));
        assert_eq!(block.parent_id, expected_parent, "parent_id mismatch");
        assert_eq!(block.block_type, node.block_type, "block_type mismatch");
        assert_eq!(block.content, node.content, "content mismatch");
        assert_eq!(block.properties, node.properties, "properties mismatch");
        verify_subtree_against_doc(&node.children, ParentId::Block(node.id), doc);
    }
}

fn count_nodes(nodes: &[NaiveNode]) -> usize {
    nodes.iter().map(|n| 1 + count_nodes(&n.children)).sum()
}

fn collect_preorder(nodes: &[NaiveNode], out: &mut Vec<BlockId>) {
    for n in nodes {
        out.push(n.id);
        collect_preorder(&n.children, out);
    }
}

fn collect_deleted_subtree(node: &NaiveNode, deleted: &mut BTreeSet<BlockId>) {
    deleted.insert(node.id);
    for ch in &node.children {
        collect_deleted_subtree(ch, deleted);
    }
}

fn find_node_mut(nodes: &mut [NaiveNode], target: BlockId) -> Option<&mut NaiveNode> {
    for node in nodes {
        if node.id == target {
            return Some(node);
        }
        if let Some(found) = find_node_mut(&mut node.children, target) {
            return Some(found);
        }
    }
    None
}

fn find_parent(nodes: &[NaiveNode], current_parent: ParentId, target: BlockId) -> Option<ParentId> {
    for node in nodes {
        if node.id == target {
            return Some(current_parent);
        }
        if let Some(found) = find_parent(&node.children, ParentId::Block(node.id), target) {
            return Some(found);
        }
    }
    None
}

fn extract_node(nodes: &mut Vec<NaiveNode>, target: BlockId) -> Option<NaiveNode> {
    if let Some(idx) = nodes.iter().position(|n| n.id == target) {
        return Some(nodes.remove(idx));
    }
    for node in nodes {
        if let Some(extracted) = extract_node(&mut node.children, target) {
            return Some(extracted);
        }
    }
    None
}

fn remove_in_list(
    nodes: &mut Vec<NaiveNode>,
    target: BlockId,
    policy: DeletePolicy,
    deleted: &mut BTreeSet<BlockId>,
) -> bool {
    if let Some(idx) = nodes.iter().position(|n| n.id == target) {
        let removed = nodes.remove(idx);
        match policy {
            DeletePolicy::Cascade => {
                collect_deleted_subtree(&removed, deleted);
            }
            DeletePolicy::ReparentChildren => {
                deleted.insert(removed.id);
                for (offset, child) in removed.children.into_iter().enumerate() {
                    nodes.insert(idx + offset, child);
                }
            }
        }
        return true;
    }
    for node in nodes {
        if remove_in_list(&mut node.children, target, policy, deleted) {
            return true;
        }
    }
    false
}

fn split_in_list(
    nodes: &mut Vec<NaiveNode>,
    target: BlockId,
    byte_offset: usize,
    new_id: BlockId,
    new_type: BlockTypeId,
    new_props: PropertyMap,
    plain_text_new: bool,
) -> bool {
    if let Some(idx) = nodes.iter().position(|n| n.id == target) {
        let Ok((left, mut right)) = nodes[idx].content.split_at(byte_offset) else {
            return false;
        };
        if plain_text_new {
            right = right.into_plain_text_runs();
        }
        nodes[idx].content = left;
        nodes.insert(
            idx + 1,
            NaiveNode {
                id: new_id,
                block_type: new_type,
                content: right,
                properties: new_props,
                children: Vec::new(),
            },
        );
        return true;
    }
    for node in nodes {
        if split_in_list(
            &mut node.children,
            target,
            byte_offset,
            new_id,
            new_type.clone(),
            new_props.clone(),
            plain_text_new,
        ) {
            return true;
        }
    }
    false
}

fn merge_in_list(
    nodes: &mut Vec<NaiveNode>,
    target_id: BlockId,
    source_id: BlockId,
    deleted: &mut BTreeSet<BlockId>,
) -> bool {
    if let Some(idx) = nodes.iter().position(|n| n.id == target_id) {
        if nodes.get(idx + 1).is_some_and(|n| n.id == source_id) {
            let source = nodes.remove(idx + 1);
            nodes[idx].content.append(&source.content);
            nodes[idx].children.extend(source.children);
            deleted.insert(source.id);
            return true;
        }
        return false;
    }
    for node in nodes {
        if merge_in_list(&mut node.children, target_id, source_id, deleted) {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn change_type_in_list(
    nodes: &mut Vec<NaiveNode>,
    target_id: BlockId,
    new_type: BlockTypeId,
    adapted_content: RichText,
    new_props: PropertyMap,
    child_policy: ChildConversionPolicy,
    has_incompatible_children: bool,
    deleted: &mut BTreeSet<BlockId>,
) -> bool {
    if let Some(idx) = nodes.iter().position(|n| n.id == target_id) {
        let mut lifted = Vec::new();
        if has_incompatible_children {
            match child_policy {
                ChildConversionPolicy::RejectIfDisallowed => return false,
                ChildConversionPolicy::LiftToParent => {
                    lifted = std::mem::take(&mut nodes[idx].children);
                }
                ChildConversionPolicy::CascadeDelete => {
                    for ch in std::mem::take(&mut nodes[idx].children) {
                        collect_deleted_subtree(&ch, deleted);
                    }
                }
            }
        }
        nodes[idx].block_type = new_type;
        nodes[idx].content = adapted_content;
        nodes[idx].properties = new_props;
        for (offset, ch) in lifted.into_iter().enumerate() {
            nodes.insert(idx + 1 + offset, ch);
        }
        return true;
    }
    for node in nodes {
        if change_type_in_list(
            &mut node.children,
            target_id,
            new_type.clone(),
            adapted_content.clone(),
            new_props.clone(),
            child_policy,
            has_incompatible_children,
            deleted,
        ) {
            return true;
        }
    }
    false
}

/// Synchronized command step used by property-based tests to drive `Document` and `NaiveTreeOracle`
/// side-by-side.
#[derive(Clone, Debug)]
pub enum ModelOp {
    Insert {
        parent: ParentId,
        after: Option<BlockId>,
        new_block: NewBlock,
    },
    Remove {
        id: BlockId,
        policy: DeletePolicy,
    },
    Move {
        id: BlockId,
        new_parent: ParentId,
        after: Option<BlockId>,
    },
    Split {
        id: BlockId,
        byte_offset: usize,
        new_type_override: Option<BlockTypeId>,
    },
    Merge {
        target: BlockId,
        source: BlockId,
    },
    ChangeType {
        id: BlockId,
        new_type: BlockTypeId,
        new_props: Option<PropertyMap>,
        policy: ChildConversionPolicy,
    },
    UpdateProperties {
        id: BlockId,
        patch: PropertyMap,
    },
}

/// Applies `op` to `doc` and (when `Ok`) mirrors the exact transition onto `oracle`, verifying
/// full structural & rollback invariants.
pub fn apply_and_verify_step(
    doc: &mut Document,
    oracle: &mut NaiveTreeOracle,
    op: &ModelOp,
    registry: &BlockRegistry,
    id_gen: &mut crate::ids::DeterministicIdGenerator,
) {
    let doc_snapshot = doc.clone();
    let gen_snapshot = id_gen.clone();

    match op {
        ModelOp::Insert {
            parent,
            after,
            new_block,
        } => match doc.insert_block(*parent, *after, new_block.clone(), registry, id_gen) {
            Ok(minted_id) => {
                let inserted = doc.block(minted_id).expect("inserted block exists");
                assert!(oracle.insert_node(
                    *parent,
                    *after,
                    NaiveNode {
                        id: minted_id,
                        block_type: inserted.block_type.clone(),
                        content: inserted.content.clone(),
                        properties: inserted.properties.clone(),
                        children: Vec::new(),
                    },
                ));
            }
            Err(_) => {
                assert_eq!(*doc, doc_snapshot, "failed insert mutated Document");
                *id_gen = gen_snapshot;
            }
        },
        ModelOp::Remove { id, policy } => match doc.remove_block(*id, *policy, registry) {
            Ok(_) => {
                assert!(oracle.remove_node(*id, *policy));
            }
            Err(_) => {
                assert_eq!(*doc, doc_snapshot, "failed remove mutated Document");
            }
        },
        ModelOp::Move {
            id,
            new_parent,
            after,
        } => match doc.move_block(*id, *new_parent, *after, registry) {
            Ok(()) => {
                assert!(oracle.move_node(*id, *new_parent, *after));
            }
            Err(_) => {
                assert_eq!(*doc, doc_snapshot, "failed move mutated Document");
            }
        },
        ModelOp::Split {
            id,
            byte_offset,
            new_type_override,
        } => match doc.split_block(
            *id,
            *byte_offset,
            None,
            new_type_override.clone(),
            registry,
            id_gen,
        ) {
            Ok(new_id) => {
                let created = doc.block(new_id).expect("split trailing block exists");
                let new_def = registry.get(&created.block_type).expect("registered");
                assert!(oracle.split_node(
                    *id,
                    *byte_offset,
                    new_id,
                    created.block_type.clone(),
                    created.properties.clone(),
                    new_def.text_capability == TextCapability::PlainText,
                ));
            }
            Err(_) => {
                assert_eq!(*doc, doc_snapshot, "failed split mutated Document");
                *id_gen = gen_snapshot;
            }
        },
        ModelOp::Merge { target, source } => match doc.merge_blocks(*target, *source, registry) {
            Ok(()) => {
                assert!(oracle.merge_nodes(*target, *source));
            }
            Err(_) => {
                assert_eq!(*doc, doc_snapshot, "failed merge mutated Document");
            }
        },
        ModelOp::ChangeType {
            id,
            new_type,
            new_props,
            policy,
        } => {
            let had_incompat = if let Some(new_def) = registry.get(new_type) {
                doc.children_of(ParentId::Block(*id)).iter().any(|&cid| {
                    doc.block(cid).is_some_and(|ch| {
                        new_def
                            .validate_child_type(id.as_u128(), &ch.block_type)
                            .is_err()
                    })
                })
            } else {
                false
            };

            match doc.change_block_type(*id, new_type.clone(), new_props.clone(), *policy, registry)
            {
                Ok(()) => {
                    let updated = doc.block(*id).expect("converted block exists");
                    assert!(oracle.change_node_type(
                        *id,
                        updated.block_type.clone(),
                        updated.content.clone(),
                        updated.properties.clone(),
                        *policy,
                        had_incompat,
                    ));
                }
                Err(_) => {
                    assert_eq!(*doc, doc_snapshot, "failed change_type mutated Document");
                }
            }
        }
        ModelOp::UpdateProperties { id, patch } => {
            match doc.update_properties(*id, patch.clone(), registry) {
                Ok(()) => {
                    let updated = doc.block(*id).expect("patched block exists");
                    assert!(oracle.set_properties(*id, updated.properties.clone()));
                }
                Err(_) => {
                    assert_eq!(
                        *doc, doc_snapshot,
                        "failed update_properties mutated Document"
                    );
                }
            }
        }
    }

    oracle.assert_equivalent(doc, registry);
    let _ = MAX_NESTING_DEPTH;
}

// ============================================================================
// Part 2 Oracles: FullCloneTxOracle & MarkerPositionOracle
// ============================================================================
