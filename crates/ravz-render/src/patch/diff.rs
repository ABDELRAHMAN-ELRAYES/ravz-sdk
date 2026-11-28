//! `O(tree log siblings)` LIS-based tree diff (`diff_trees`, oracle & fallback) and decoration-set
//! delta generator (`diff_decorations`, `§9.3`, `ADR R02`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ravz_doc::{BlockId, ParentId};

use crate::config::OffsetUnit;
use crate::patch::apply::{apply_content_op, split_runs_at_utf8};
use crate::patch::op::{DecorationPatchOp, PatchOp, SiblingAnchor};
use crate::tree::{
    BlockNode, BlockNodeHandle, Content, ProjectedDecoration, ProjectedDecorationSet, RenderTree,
};
use crate::views::AttrKey;

struct IndexedTree<'a> {
    nodes: BTreeMap<BlockId, &'a BlockNodeHandle>,
    parent_of: BTreeMap<BlockId, ParentId>,
    children_of: BTreeMap<ParentId, Vec<BlockId>>,
    preorder: Vec<BlockId>,
}

impl<'a> IndexedTree<'a> {
    fn build(tree: &'a RenderTree) -> Self {
        let mut nodes = BTreeMap::new();
        let mut parent_of = BTreeMap::new();
        let mut children_of = BTreeMap::new();
        let mut preorder = Vec::new();

        children_of.insert(
            ParentId::Root,
            tree.root.iter().map(|h| h.id).collect::<Vec<_>>(),
        );

        let mut stack: Vec<(ParentId, &'a BlockNodeHandle)> = tree
            .root
            .iter()
            .rev()
            .map(|h| (ParentId::Root, h))
            .collect();

        while let Some((pid, handle)) = stack.pop() {
            let n = handle.as_ref();
            preorder.push(n.id);
            nodes.insert(n.id, handle);
            parent_of.insert(n.id, pid);
            if !n.children.is_empty() {
                children_of.insert(
                    ParentId::Block(n.id),
                    n.children.iter().map(|c| c.id).collect(),
                );
                for ch in n.children.iter().rev() {
                    stack.push((ParentId::Block(n.id), ch));
                }
            }
        }

        Self {
            nodes,
            parent_of,
            children_of,
            preorder,
        }
    }
}

/// Computes a canonical, minimal sequence of [`PatchOp`]s transforming `prev` into `next` (`§9.3`).
///
/// Serves both as the **oracle** verifying `RenderSession::update` and as the **fallback** when
/// consecutive `ChangeSet`s are unavailable.
#[must_use]
pub fn diff_trees(prev: &RenderTree, next: &RenderTree) -> Vec<PatchOp> {
    let idx_prev = IndexedTree::build(prev);
    let idx_next = IndexedTree::build(next);
    let unit = next.context.offset_unit;

    let deleted_set: BTreeSet<BlockId> = idx_prev
        .nodes
        .keys()
        .filter(|id| !idx_next.nodes.contains_key(id))
        .copied()
        .collect();

    let mut ops = Vec::new();
    let mut working_parent = idx_prev.parent_of.clone();
    let mut working_children = idx_prev.children_of.clone();

    // 1. Rescue any surviving block (`in prev && in next`) whose ancestor in `prev` is deleted!
    for &id in &idx_prev.preorder {
        if deleted_set.contains(&id) {
            continue;
        }
        if has_deleted_ancestor(id, &working_parent, &deleted_set) {
            ops.push(PatchOp::BlockMove {
                block_id: id,
                new_parent: ParentId::Root,
                anchor: SiblingAnchor::FirstChild,
            });
            if let Some(old_p) = working_parent.get(&id).copied() {
                if let Some(sibs) = working_children.get_mut(&old_p) {
                    sibs.retain(|x| *x != id);
                }
            }
            working_children
                .entry(ParentId::Root)
                .or_default()
                .insert(0, id);
            working_parent.insert(id, ParentId::Root);
        }
    }

    // 2. Emit `BlockRemove` for top-most deleted roots (whose working parent is not deleted).
    for &id in &idx_prev.preorder {
        if !deleted_set.contains(&id) {
            continue;
        }
        let parent_is_deleted = match working_parent.get(&id).copied() {
            Some(ParentId::Block(pid)) => deleted_set.contains(&pid),
            _ => false,
        };
        if !parent_is_deleted {
            ops.push(PatchOp::BlockRemove { block_id: id });
            if let Some(old_p) = working_parent.get(&id).copied() {
                if let Some(sibs) = working_children.get_mut(&old_p) {
                    sibs.retain(|x| *x != id);
                }
            }
        }
    }

    // 3. Top-down structural alignment across `next` parents using `O(m log m)` LIS stationary sets.
    let mut parent_queue = vec![ParentId::Root];
    let mut inserted_whole_subtree: BTreeSet<BlockId> = BTreeSet::new();

    let mut q_idx = 0usize;
    while q_idx < parent_queue.len() {
        let parent = parent_queue[q_idx];
        q_idx += 1;

        let next_sibs = idx_next
            .children_of
            .get(&parent)
            .map_or(&[][..], Vec::as_slice);
        if !next_sibs.is_empty() {
            let cur_sibs = working_children.get(&parent).cloned().unwrap_or_default();
            if cur_sibs != next_sibs {
                let stationary = compute_stationary_lis(&cur_sibs, next_sibs);
                for (i, &cid) in next_sibs.iter().enumerate() {
                    let desired_anchor = if i == 0 {
                        SiblingAnchor::FirstChild
                    } else {
                        SiblingAnchor::AfterSibling(next_sibs[i - 1])
                    };

                    if !idx_prev.nodes.contains_key(&cid) {
                        // Newly created block! If its entire subtree is newly created, insert whole subtree at once.
                        let next_handle = idx_next.nodes[&cid];
                        if subtree_is_all_new(next_handle, &idx_prev.nodes) {
                            ops.push(PatchOp::BlockInsert {
                                parent,
                                anchor: desired_anchor,
                                subtree: Arc::clone(next_handle),
                            });
                            mark_subtree_inserted(next_handle, &mut inserted_whole_subtree);
                            insert_into_working(
                                &mut working_children,
                                &mut working_parent,
                                parent,
                                i,
                                cid,
                            );
                            continue;
                        }
                        // Composite case: newly created parent contains moved existing descendant(s).
                        let mut shallow = next_handle.as_ref().clone();
                        shallow.children = Vec::new();
                        ops.push(PatchOp::BlockInsert {
                            parent,
                            anchor: desired_anchor,
                            subtree: Arc::new(shallow),
                        });
                        inserted_whole_subtree.insert(cid);
                        insert_into_working(
                            &mut working_children,
                            &mut working_parent,
                            parent,
                            i,
                            cid,
                        );
                    } else if !stationary.contains(&cid) {
                        ops.push(PatchOp::BlockMove {
                            block_id: cid,
                            new_parent: parent,
                            anchor: desired_anchor,
                        });
                        if let Some(old_p) = working_parent.get(&cid).copied() {
                            if let Some(sibs) = working_children.get_mut(&old_p) {
                                sibs.retain(|x| *x != cid);
                            }
                        }
                        insert_into_working(
                            &mut working_children,
                            &mut working_parent,
                            parent,
                            i,
                            cid,
                        );
                    }
                }
            }

            for &cid in next_sibs {
                let next_handle = idx_next.nodes[&cid];
                if !next_handle.children.is_empty()
                    && !(inserted_whole_subtree.contains(&cid)
                        && subtree_is_all_new(next_handle, &idx_prev.nodes))
                {
                    parent_queue.push(ParentId::Block(cid));
                }
            }
        }
    }

    // 4. Emit per-block metadata (`BlockRetag` / `BlockAttrs`) and content (`TextEdit` / `ContentReplace`) ops
    // in canonical `next` pre-order for surviving blocks!
    for &id in &idx_next.preorder {
        if inserted_whole_subtree.contains(&id) {
            continue;
        }
        let Some(&prev_h) = idx_prev.nodes.get(&id) else {
            continue;
        };
        let next_h = idx_next.nodes[&id];
        if Arc::ptr_eq(prev_h, next_h) {
            continue;
        }
        diff_single_block(prev_h.as_ref(), next_h.as_ref(), unit, &mut ops);
    }

    ops
}

/// Diffs block-local fields and content between `prev_node` and `next_node`, appending canonical ops.
pub(crate) fn diff_single_block(
    prev_node: &BlockNode,
    next_node: &BlockNode,
    unit: OffsetUnit,
    ops: &mut Vec<PatchOp>,
) {
    let retagged = prev_node.kind != next_node.kind
        || prev_node.class != next_node.class
        || prev_node.role != next_node.role
        || prev_node.children_layout != next_node.children_layout
        || prev_node.placeholder != next_node.placeholder;

    if retagged {
        ops.push(PatchOp::BlockRetag {
            block_id: next_node.id,
            kind: next_node.kind.clone(),
            class: next_node.class,
            role: next_node.role,
            children_layout: next_node.children_layout,
            nesting_depth: next_node.nesting_depth,
            editable: next_node.editable,
            attrs: next_node.attrs.clone(),
            marker: next_node.marker,
            table: next_node.table,
            table_grid: next_node.table_grid.clone(),
            island: next_node.island.clone(),
            placeholder: next_node.placeholder.clone(),
            semantics: next_node.semantics.clone(),
        });
    } else if prev_node.nesting_depth != next_node.nesting_depth
        || prev_node.editable != next_node.editable
        || prev_node.attrs != next_node.attrs
        || prev_node.marker != next_node.marker
        || prev_node.table != next_node.table
        || prev_node.table_grid != next_node.table_grid
        || prev_node.island != next_node.island
        || prev_node.semantics != next_node.semantics
    {
        let mut set_attrs = BTreeMap::new();
        let mut unset_attrs: Vec<AttrKey> = Vec::new();
        for (k, v) in &next_node.attrs {
            if prev_node.attrs.get(k) != Some(v) {
                set_attrs.insert(*k, v.clone());
            }
        }
        for k in prev_node.attrs.keys() {
            if !next_node.attrs.contains_key(k) {
                unset_attrs.push(*k);
            }
        }
        ops.push(PatchOp::BlockAttrs {
            block_id: next_node.id,
            nesting_depth: next_node.nesting_depth,
            editable: next_node.editable,
            set_attrs,
            unset_attrs,
            marker: next_node.marker,
            table: next_node.table,
            table_grid: next_node.table_grid.clone(),
            island: next_node.island.clone(),
            semantics: next_node.semantics.clone(),
        });
    }

    if prev_node.content != next_node.content {
        if let Some(compact_op) = synthesize_compact_content_op(
            next_node.id,
            &prev_node.content,
            &next_node.content,
            unit,
        ) {
            ops.push(compact_op);
        } else {
            ops.push(PatchOp::ContentReplace {
                block_id: next_node.id,
                content: next_node.content.clone(),
            });
        }
    }
}

/// Synthesizes a compact `TextEdit` (and verifies exact equivalence via `apply_content_op`) when
/// `prev_content` and `next_content` share the same `Plain` or `Rich` mode.
pub(crate) fn synthesize_compact_content_op(
    block_id: BlockId,
    prev_content: &Content,
    next_content: &Content,
    unit: OffsetUnit,
) -> Option<PatchOp> {
    match (prev_content, next_content) {
        (Content::Plain(old_s), Content::Plain(new_s)) => {
            let (u8_prefix, u8_old_end, u8_new_end) = common_char_prefix_suffix(old_s, new_s);
            let offset = unit.from_utf8(old_s, u8_prefix).ok()?;
            let end_old = unit.from_utf8(old_s, u8_old_end).ok()?;
            let deleted_len = end_old.checked_sub(offset)?;
            let inserted = &new_s[u8_prefix..u8_new_end];
            let inserted_runs = if inserted.is_empty() {
                Vec::new()
            } else {
                vec![crate::tree::Run::plain_text_segment(inserted)]
            };
            let candidate = PatchOp::TextEdit {
                block_id,
                offset,
                deleted_len,
                inserted_runs,
                unit,
            };
            if apply_content_op(prev_content, &candidate).ok().as_ref() == Some(next_content) {
                return Some(candidate);
            }
            None
        }
        (Content::Rich(_), Content::Rich(new_runs)) => {
            let old_plain = prev_content.to_canonical_text();
            let new_plain = next_content.to_canonical_text();
            // Find shared byte prefix/suffix over BOTH text and style runs!
            let (u8_prefix, u8_old_end, u8_new_end) =
                rich_common_prefix_suffix(prev_content, next_content, &old_plain, &new_plain)?;
            let offset = unit.from_utf8(&old_plain, u8_prefix).ok()?;
            let end_old = unit.from_utf8(&old_plain, u8_old_end).ok()?;
            let deleted_len = end_old.checked_sub(offset)?;

            let (_, after_prefix) = split_runs_at_utf8(new_runs, u8_prefix).ok()?;
            let (inserted_runs, _) =
                split_runs_at_utf8(&after_prefix, u8_new_end - u8_prefix).ok()?;

            let candidate = PatchOp::TextEdit {
                block_id,
                offset,
                deleted_len,
                inserted_runs,
                unit,
            };
            if apply_content_op(prev_content, &candidate).ok().as_ref() == Some(next_content) {
                return Some(candidate);
            }
            None
        }
        _ => None,
    }
}

fn common_char_prefix_suffix(a: &str, b: &str) -> (usize, usize, usize) {
    let mut prefix = 0usize;
    for ((_, ca), (_, cb)) in a.char_indices().zip(b.char_indices()) {
        if ca == cb {
            prefix += ca.len_utf8();
        } else {
            break;
        }
    }
    let mut a_end = a.len();
    let mut b_end = b.len();
    for (ca, cb) in a[prefix..].chars().rev().zip(b[prefix..].chars().rev()) {
        if ca == cb {
            a_end -= ca.len_utf8();
            b_end -= cb.len_utf8();
        } else {
            break;
        }
    }
    (prefix, a_end, b_end)
}

fn rich_common_prefix_suffix(
    prev_content: &Content,
    next_content: &Content,
    old_plain: &str,
    new_plain: &str,
) -> Option<(usize, usize, usize)> {
    let Content::Rich(old_runs) = prev_content else {
        return None;
    };
    let Content::Rich(new_runs) = next_content else {
        return None;
    };
    let (mut p_u8, mut old_end, mut new_end) = common_char_prefix_suffix(old_plain, new_plain);

    // Shrink `p_u8` back if styles/atoms in `[0..p_u8]` differ or if `p_u8` lands inside an atom.
    while p_u8 > 0 {
        if let (Ok((lp, _)), Ok((rp, _))) = (
            split_runs_at_utf8(old_runs, p_u8),
            split_runs_at_utf8(new_runs, p_u8),
        ) {
            if lp == rp {
                break;
            }
        }
        p_u8 -= 1;
        while p_u8 > 0 && !old_plain.is_char_boundary(p_u8) {
            p_u8 -= 1;
        }
    }

    // Expand `(old_end, new_end)` rightward if trailing styles/atoms differ or land mid-atom.
    while old_end < old_plain.len() && new_end < new_plain.len() {
        if let (Ok((_, ls)), Ok((_, rs))) = (
            split_runs_at_utf8(old_runs, old_end),
            split_runs_at_utf8(new_runs, new_end),
        ) {
            if ls == rs {
                break;
            }
        }
        old_end += 1;
        while old_end < old_plain.len() && !old_plain.is_char_boundary(old_end) {
            old_end += 1;
        }
        new_end += 1;
        while new_end < new_plain.len() && !new_plain.is_char_boundary(new_end) {
            new_end += 1;
        }
    }
    if old_end < old_plain.len() || new_end < new_plain.len() {
        let ls = split_runs_at_utf8(old_runs, old_end).ok().map(|(_, s)| s);
        let rs = split_runs_at_utf8(new_runs, new_end).ok().map(|(_, s)| s);
        if ls.is_none() || ls != rs {
            old_end = old_plain.len();
            new_end = new_plain.len();
        }
    }

    Some((p_u8, old_end, new_end))
}

fn has_deleted_ancestor(
    id: BlockId,
    parent_of: &BTreeMap<BlockId, ParentId>,
    deleted_set: &BTreeSet<BlockId>,
) -> bool {
    let mut cur = parent_of.get(&id).copied().unwrap_or(ParentId::Root);
    let mut steps = 0usize;
    while let ParentId::Block(pid) = cur {
        if deleted_set.contains(&pid) {
            return true;
        }
        steps += 1;
        if steps > parent_of.len() {
            break;
        }
        cur = parent_of.get(&pid).copied().unwrap_or(ParentId::Root);
    }
    false
}

fn subtree_is_all_new(
    root: &BlockNodeHandle,
    prev_nodes: &BTreeMap<BlockId, &BlockNodeHandle>,
) -> bool {
    let mut stack = vec![root];
    while let Some(h) = stack.pop() {
        if prev_nodes.contains_key(&h.id) {
            return false;
        }
        for ch in &h.children {
            stack.push(ch);
        }
    }
    true
}

fn mark_subtree_inserted(root: &BlockNodeHandle, set: &mut BTreeSet<BlockId>) {
    let mut stack = vec![root];
    while let Some(h) = stack.pop() {
        set.insert(h.id);
        for ch in &h.children {
            stack.push(ch);
        }
    }
}

fn insert_into_working(
    working_children: &mut BTreeMap<ParentId, Vec<BlockId>>,
    working_parent: &mut BTreeMap<BlockId, ParentId>,
    parent: ParentId,
    target_idx: usize,
    cid: BlockId,
) {
    let sibs = working_children.entry(parent).or_default();
    let idx = target_idx.min(sibs.len());
    sibs.insert(idx, cid);
    working_parent.insert(cid, parent);
}

/// Computes the Longest Increasing Subsequence (`O(m log m)`) of `cur_sibs` indices appearing in `next_sibs`.
pub(crate) fn compute_stationary_lis(
    cur_sibs: &[BlockId],
    next_sibs: &[BlockId],
) -> BTreeSet<BlockId> {
    if cur_sibs.is_empty() || next_sibs.is_empty() {
        return BTreeSet::new();
    }
    let mut cur_pos_map = BTreeMap::new();
    for (idx, &id) in cur_sibs.iter().enumerate() {
        cur_pos_map.insert(id, idx);
    }

    let mut matched: Vec<(BlockId, usize)> = Vec::new();
    for &id in next_sibs {
        if let Some(&pos) = cur_pos_map.get(&id) {
            matched.push((id, pos));
        }
    }
    if matched.is_empty() {
        return BTreeSet::new();
    }

    // Patience sorting LIS in O(k log k)
    let mut tails: Vec<usize> = Vec::new(); // indices into `matched`
    let mut prev_idx: Vec<Option<usize>> = vec![None; matched.len()];

    for i in 0..matched.len() {
        let val = matched[i].1;
        let pos = tails.partition_point(|&t_idx| matched[t_idx].1 < val);
        if pos > 0 {
            prev_idx[i] = Some(tails[pos - 1]);
        }
        if pos == tails.len() {
            tails.push(i);
        } else {
            tails[pos] = i;
        }
    }

    let mut out = BTreeSet::new();
    if let Some(&last) = tails.last() {
        let mut cur = Some(last);
        while let Some(idx) = cur {
            out.insert(matched[idx].0);
            cur = prev_idx[idx];
        }
    }
    out
}

/// Computes minimal decoration delta operations transforming `prev` into `next` (`§8.3`, `§9.3`).
#[must_use]
pub fn diff_decorations(
    prev: &ProjectedDecorationSet,
    next: &ProjectedDecorationSet,
) -> Vec<DecorationPatchOp> {
    if prev == next {
        return Vec::new();
    }
    if next.is_empty() && !prev.is_empty() {
        return vec![DecorationPatchOp::ClearAll];
    }

    let mut prev_by_id: BTreeMap<ravz_editor::plugins::DecorationId, &ProjectedDecoration> =
        BTreeMap::new();
    for list in prev.by_block().values() {
        for d in list {
            prev_by_id.insert(d.id, d);
        }
    }

    let mut next_by_id: BTreeMap<ravz_editor::plugins::DecorationId, &ProjectedDecoration> =
        BTreeMap::new();
    for list in next.by_block().values() {
        for d in list {
            next_by_id.insert(d.id, d);
        }
    }

    let mut ops = Vec::new();
    for (&id, &old_d) in &prev_by_id {
        match next_by_id.get(&id) {
            None => ops.push(DecorationPatchOp::Clear {
                block_id: old_d.target.block_id(),
                id,
            }),
            Some(&new_d) if new_d.target.block_id() != old_d.target.block_id() => {
                ops.push(DecorationPatchOp::Clear {
                    block_id: old_d.target.block_id(),
                    id,
                });
            }
            _ => {}
        }
    }

    for (&id, &new_d) in &next_by_id {
        if prev_by_id.get(&id).copied() != Some(new_d) {
            ops.push(DecorationPatchOp::Set(new_d.clone()));
        }
    }

    ops
}
