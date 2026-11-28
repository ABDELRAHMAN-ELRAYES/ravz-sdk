//! Total, atomic patch application (`patch::apply`) over [`RenderTree`] and [`ProjectedDecorationSet`]
//! (`§9.4`, `REN-004`, `PATCH_INVALID`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ravz_doc::{BlockId, ParentId};

use crate::config::OffsetUnit;
use crate::error::RenderError;
use crate::patch::op::{DecorationPatchOp, PatchOp, SiblingAnchor};
use crate::style::{InlineRole, StyleRef, StyleSet};
use crate::tree::{BlockNode, BlockNodeHandle, Content, ProjectedDecorationSet, RenderTree, Run};

/// Flat normalized map used internally during atomic patch validation/execution (`O(1)` lookup,
/// zero call-stack recursion, all-or-nothing commit onto `RenderTree`).
struct FlatTreeState {
    nodes: BTreeMap<BlockId, BlockNode>,
    parent_of: BTreeMap<BlockId, ParentId>,
    children_of: BTreeMap<ParentId, Vec<BlockId>>,
}

impl FlatTreeState {
    fn from_tree(tree: &RenderTree) -> Self {
        let mut nodes = BTreeMap::new();
        let mut parent_of = BTreeMap::new();
        let mut children_of: BTreeMap<ParentId, Vec<BlockId>> = BTreeMap::new();

        let root_ids: Vec<BlockId> = tree.root.iter().map(|h| h.id).collect();
        children_of.insert(ParentId::Root, root_ids);

        let mut stack: Vec<(ParentId, &BlockNodeHandle)> = tree
            .root
            .iter()
            .rev()
            .map(|h| (ParentId::Root, h))
            .collect();

        while let Some((pid, handle)) = stack.pop() {
            let n = handle.as_ref();
            parent_of.insert(n.id, pid);
            if !n.children.is_empty() {
                let cids: Vec<BlockId> = n.children.iter().map(|c| c.id).collect();
                children_of.insert(ParentId::Block(n.id), cids);
                for ch in n.children.iter().rev() {
                    stack.push((ParentId::Block(n.id), ch));
                }
            }
            let mut shallow = n.clone();
            shallow.children = Vec::new();
            nodes.insert(n.id, shallow);
        }

        Self {
            nodes,
            parent_of,
            children_of,
        }
    }

    fn into_tree(
        mut self,
        epoch: crate::session::RenderEpoch,
        context: crate::tree::TreeContext,
    ) -> RenderTree {
        // Post-order iterative rebuild of BlockNodeHandles.
        let root_ids = self.children_of.remove(&ParentId::Root).unwrap_or_default();
        let mut order: Vec<BlockId> = Vec::with_capacity(self.nodes.len());
        let mut stack: Vec<BlockId> = root_ids.iter().rev().copied().collect();
        while let Some(id) = stack.pop() {
            order.push(id);
            if let Some(cids) = self.children_of.get(&ParentId::Block(id)) {
                for &cid in cids.iter().rev() {
                    stack.push(cid);
                }
            }
        }

        let mut built: BTreeMap<BlockId, BlockNodeHandle> = BTreeMap::new();
        for id in order.into_iter().rev() {
            if let Some(mut node) = self.nodes.remove(&id) {
                if let Some(cids) = self.children_of.get(&ParentId::Block(id)) {
                    let mut ch_handles = Vec::with_capacity(cids.len());
                    for cid in cids {
                        if let Some(ch) = built.remove(cid) {
                            ch_handles.push(ch);
                        }
                    }
                    node.children = ch_handles;
                }
                built.insert(id, Arc::new(node));
            }
        }

        let mut root = Vec::with_capacity(root_ids.len());
        for rid in root_ids {
            if let Some(h) = built.remove(&rid) {
                root.push(h);
            }
        }

        RenderTree {
            epoch,
            root,
            context,
        }
    }

    fn validate_parent_exists(&self, parent: ParentId) -> Result<(), RenderError> {
        match parent {
            ParentId::Root => Ok(()),
            ParentId::Block(pid) => {
                if self.nodes.contains_key(&pid) {
                    Ok(())
                } else {
                    Err(RenderError::PatchInvalid {
                        detail: format!("target parent block {pid} does not exist"),
                    })
                }
            }
        }
    }

    fn insert_at_anchor(
        &mut self,
        parent: ParentId,
        anchor: SiblingAnchor,
        child_id: BlockId,
    ) -> Result<(), RenderError> {
        self.validate_parent_exists(parent)?;
        let siblings = self.children_of.entry(parent).or_default();
        match anchor {
            SiblingAnchor::FirstChild => {
                siblings.insert(0, child_id);
                Ok(())
            }
            SiblingAnchor::AfterSibling(sib_id) => {
                if sib_id == child_id {
                    return Err(RenderError::PatchInvalid {
                        detail: format!("block {child_id} cannot anchor after itself"),
                    });
                }
                let Some(pos) = siblings.iter().position(|&id| id == sib_id) else {
                    return Err(RenderError::PatchInvalid {
                        detail: format!("anchor sibling {sib_id} is not a child of {parent:?}"),
                    });
                };
                siblings.insert(pos + 1, child_id);
                Ok(())
            }
        }
    }

    fn is_descendant_or_self(&self, candidate: BlockId, ancestor: BlockId) -> bool {
        let mut cur = ParentId::Block(candidate);
        let mut guard = 0usize;
        while let ParentId::Block(id) = cur {
            if id == ancestor {
                return true;
            }
            guard += 1;
            if guard > self.nodes.len().saturating_add(1) {
                return true;
            }
            match self.parent_of.get(&id).copied() {
                Some(p) => cur = p,
                None => break,
            }
        }
        false
    }
}

/// Applies `ops` sequentially to `tree` **atomically** (`§9.4`, `REN-004`, `PATCH_INVALID`).
///
/// If any operation fails validation (missing node, duplicate ID, non-sibling anchor, cycle move,
/// unit mismatch, or out-of-range/mid-surrogate offset), `tree` is untouched and an error is returned.
pub fn apply_patches(
    tree: &RenderTree,
    ops: &[PatchOp],
    next_epoch: crate::session::RenderEpoch,
    next_context: Option<crate::tree::TreeContext>,
) -> Result<RenderTree, RenderError> {
    if ops.is_empty() {
        return Ok(RenderTree {
            epoch: next_epoch,
            root: tree.root.clone(),
            context: next_context.unwrap_or_else(|| tree.context.clone()),
        });
    }

    let expected_unit = next_context
        .as_ref()
        .map_or(tree.context.offset_unit, |c| c.offset_unit);
    let mut state = FlatTreeState::from_tree(tree);

    for op in ops {
        apply_single_op(&mut state, op, expected_unit)?;
    }

    let final_ctx = next_context.unwrap_or_else(|| tree.context.clone());
    Ok(state.into_tree(next_epoch, final_ctx))
}

fn apply_single_op(
    state: &mut FlatTreeState,
    op: &PatchOp,
    expected_unit: OffsetUnit,
) -> Result<(), RenderError> {
    match op {
        PatchOp::BlockInsert {
            parent,
            anchor,
            subtree,
        } => {
            state.validate_parent_exists(*parent)?;
            // Pre-check that NO node in `subtree` already exists in `state` or duplicates inside `subtree`.
            let mut seen_new = BTreeSet::new();
            let mut check_stack = vec![subtree];
            while let Some(h) = check_stack.pop() {
                if state.nodes.contains_key(&h.id) || !seen_new.insert(h.id) {
                    return Err(RenderError::PatchInvalid {
                        detail: format!("duplicate block ID {} in block.insert", h.id),
                    });
                }
                for ch in &h.children {
                    check_stack.push(ch);
                }
            }

            state.insert_at_anchor(*parent, *anchor, subtree.id)?;

            let mut load_stack = vec![(*parent, subtree)];
            while let Some((pid, h)) = load_stack.pop() {
                let n = h.as_ref();
                state.parent_of.insert(n.id, pid);
                if !n.children.is_empty() {
                    let cids: Vec<BlockId> = n.children.iter().map(|c| c.id).collect();
                    state.children_of.insert(ParentId::Block(n.id), cids);
                    for ch in n.children.iter().rev() {
                        load_stack.push((ParentId::Block(n.id), ch));
                    }
                }
                let mut shallow = n.clone();
                shallow.children = Vec::new();
                state.nodes.insert(n.id, shallow);
            }
            Ok(())
        }
        PatchOp::BlockRemove { block_id } => {
            let Some(old_parent) = state.parent_of.remove(block_id) else {
                return Err(RenderError::PatchInvalid {
                    detail: format!("block.remove target {block_id} does not exist"),
                });
            };
            if let Some(sibs) = state.children_of.get_mut(&old_parent) {
                sibs.retain(|id| id != block_id);
            }
            let mut rm_stack = vec![*block_id];
            while let Some(cur) = rm_stack.pop() {
                state.nodes.remove(&cur);
                state.parent_of.remove(&cur);
                if let Some(cids) = state.children_of.remove(&ParentId::Block(cur)) {
                    for cid in cids {
                        rm_stack.push(cid);
                    }
                }
            }
            Ok(())
        }
        PatchOp::BlockMove {
            block_id,
            new_parent,
            anchor,
        } => {
            let Some(old_parent) = state.parent_of.get(block_id).copied() else {
                return Err(RenderError::PatchInvalid {
                    detail: format!("block.move target {block_id} does not exist"),
                });
            };
            state.validate_parent_exists(*new_parent)?;
            if let ParentId::Block(np_id) = *new_parent {
                if state.is_descendant_or_self(np_id, *block_id) {
                    return Err(RenderError::PatchInvalid {
                        detail: format!(
                            "block.move cannot move {block_id} into itself or descendant {np_id}"
                        ),
                    });
                }
            }
            if let SiblingAnchor::AfterSibling(sib_id) = *anchor {
                if sib_id == *block_id {
                    return Err(RenderError::PatchInvalid {
                        detail: format!("block.move {block_id} cannot anchor after itself"),
                    });
                }
                let sibs_ok = state
                    .children_of
                    .get(new_parent)
                    .is_some_and(|s| s.contains(&sib_id));
                if !sibs_ok {
                    return Err(RenderError::PatchInvalid {
                        detail: format!(
                            "block.move anchor sibling {sib_id} is not a child of {new_parent:?}"
                        ),
                    });
                }
            }

            if let Some(old_sibs) = state.children_of.get_mut(&old_parent) {
                old_sibs.retain(|id| id != block_id);
            }
            state.insert_at_anchor(*new_parent, *anchor, *block_id)?;
            state.parent_of.insert(*block_id, *new_parent);
            Ok(())
        }
        PatchOp::BlockRetag {
            block_id,
            kind,
            class,
            role,
            children_layout,
            nesting_depth,
            editable,
            attrs,
            marker,
            table,
            table_grid,
            island,
            placeholder,
            semantics,
        } => {
            let Some(node) = state.nodes.get_mut(block_id) else {
                return Err(RenderError::PatchInvalid {
                    detail: format!("block.retag target {block_id} does not exist"),
                });
            };
            node.kind.clone_from(kind);
            node.class = *class;
            node.role = *role;
            node.children_layout = *children_layout;
            node.nesting_depth = *nesting_depth;
            node.editable = *editable;
            node.attrs.clone_from(attrs);
            node.marker = *marker;
            node.table = *table;
            node.table_grid.clone_from(table_grid);
            node.island.clone_from(island);
            node.placeholder.clone_from(placeholder);
            node.semantics.clone_from(semantics);
            Ok(())
        }
        PatchOp::BlockAttrs {
            block_id,
            nesting_depth,
            editable,
            set_attrs,
            unset_attrs,
            marker,
            table,
            table_grid,
            island,
            semantics,
        } => {
            let Some(node) = state.nodes.get_mut(block_id) else {
                return Err(RenderError::PatchInvalid {
                    detail: format!("block.attrs target {block_id} does not exist"),
                });
            };
            node.nesting_depth = *nesting_depth;
            node.editable = *editable;
            for k in unset_attrs {
                node.attrs.remove(k);
            }
            for (k, v) in set_attrs {
                node.attrs.insert(*k, v.clone());
            }
            node.marker = *marker;
            node.table = *table;
            node.table_grid.clone_from(table_grid);
            node.island.clone_from(island);
            node.semantics.clone_from(semantics);
            Ok(())
        }
        PatchOp::ContentReplace { block_id, content } => {
            let Some(node) = state.nodes.get_mut(block_id) else {
                return Err(RenderError::PatchInvalid {
                    detail: format!("content.replace target {block_id} does not exist"),
                });
            };
            if !content.is_canonical() {
                return Err(RenderError::PatchInvalid {
                    detail: format!("content.replace runs on {block_id} are not canonical"),
                });
            }
            node.content = content.clone();
            Ok(())
        }
        PatchOp::TextEdit { block_id, unit, .. } | PatchOp::TextRestyle { block_id, unit, .. } => {
            if *unit != expected_unit {
                return Err(RenderError::PatchInvalid {
                    detail: format!(
                        "patch offset unit {:?} mismatches tree offset unit {:?}",
                        unit, expected_unit
                    ),
                });
            }
            let Some(node) = state.nodes.get_mut(block_id) else {
                return Err(RenderError::PatchInvalid {
                    detail: format!("text patch target {block_id} does not exist"),
                });
            };
            node.content = apply_content_op(&node.content, op)?;
            Ok(())
        }
    }
}

/// Pure content-level patch evaluator used by both `patch::apply` and `RenderSession` verification.
pub fn apply_content_op(current: &Content, op: &PatchOp) -> Result<Content, RenderError> {
    match op {
        PatchOp::TextEdit {
            offset,
            deleted_len,
            inserted_runs,
            unit,
            ..
        } => {
            let end_unit =
                offset
                    .checked_add(*deleted_len)
                    .ok_or_else(|| RenderError::PatchInvalid {
                        detail: "text.edit offset + deleted_len overflows u32".to_owned(),
                    })?;
            match current {
                Content::None => Err(RenderError::PatchInvalid {
                    detail: "cannot apply text.edit to Content::None".to_owned(),
                }),
                Content::Plain(old_str) => {
                    if inserted_runs
                        .iter()
                        .any(|r| !r.styles.is_empty() || r.link.is_some() || r.atom.is_some())
                    {
                        return Err(RenderError::PatchInvalid {
                            detail: "cannot insert styled or atom runs into Content::Plain"
                                .to_owned(),
                        });
                    }
                    let u8_start =
                        unit.to_utf8(old_str, *offset)
                            .map_err(|e| RenderError::PatchInvalid {
                                detail: format!("text.edit start invalid: {e}"),
                            })?;
                    let u8_end =
                        unit.to_utf8(old_str, end_unit)
                            .map_err(|e| RenderError::PatchInvalid {
                                detail: format!("text.edit end invalid: {e}"),
                            })?;
                    let mut next = String::new();
                    next.push_str(&old_str[..u8_start]);
                    for r in inserted_runs {
                        next.push_str(&r.text);
                    }
                    next.push_str(&old_str[u8_end..]);
                    Ok(Content::Plain(Arc::from(next.as_str())))
                }
                Content::Rich(old_runs) => {
                    let plain = current.to_canonical_text();
                    let u8_start =
                        unit.to_utf8(&plain, *offset)
                            .map_err(|e| RenderError::PatchInvalid {
                                detail: format!("text.edit start invalid: {e}"),
                            })?;
                    let u8_end =
                        unit.to_utf8(&plain, end_unit)
                            .map_err(|e| RenderError::PatchInvalid {
                                detail: format!("text.edit end invalid: {e}"),
                            })?;
                    let (prefix, _) = split_runs_at_utf8(old_runs, u8_start)?;
                    let (_, suffix) = split_runs_at_utf8(old_runs, u8_end)?;
                    let mut combined =
                        Vec::with_capacity(prefix.len() + inserted_runs.len() + suffix.len());
                    combined.extend(prefix);
                    combined.extend(inserted_runs.iter().cloned());
                    combined.extend(suffix);
                    Ok(Content::Rich(normalize_runs(combined)))
                }
            }
        }
        PatchOp::TextRestyle {
            start,
            end,
            add_styles,
            add_link,
            remove_roles,
            unit,
            ..
        } => {
            if start > end {
                return Err(RenderError::PatchInvalid {
                    detail: format!("text.restyle inverted range {start}..{end}"),
                });
            }
            let Content::Rich(old_runs) = current else {
                return Err(RenderError::PatchInvalid {
                    detail: "text.restyle requires Content::Rich".to_owned(),
                });
            };
            let plain = current.to_canonical_text();
            let u8_start = unit
                .to_utf8(&plain, *start)
                .map_err(|e| RenderError::PatchInvalid {
                    detail: format!("text.restyle start invalid: {e}"),
                })?;
            let u8_end = unit
                .to_utf8(&plain, *end)
                .map_err(|e| RenderError::PatchInvalid {
                    detail: format!("text.restyle end invalid: {e}"),
                })?;
            if u8_start == u8_end {
                return Ok(current.clone());
            }
            let (prefix, rest) = split_runs_at_utf8(old_runs, u8_start)?;
            let (mut middle, suffix) = split_runs_at_utf8(&rest, u8_end - u8_start)?;

            for run in &mut middle {
                if run.is_hard_break {
                    continue;
                }
                for role in remove_roles {
                    run.styles.remove_role(*role);
                    if *role == InlineRole::Link {
                        run.link = None;
                    }
                }
                for sref in add_styles.as_slice() {
                    run.styles.insert(sref.clone());
                }
                if let Some(lnk) = add_link {
                    run.styles.insert(StyleRef::Link);
                    run.link = Some(lnk.clone());
                }
            }

            let mut combined = Vec::with_capacity(prefix.len() + middle.len() + suffix.len());
            combined.extend(prefix);
            combined.extend(middle);
            combined.extend(suffix);
            Ok(Content::Rich(normalize_runs(combined)))
        }
        PatchOp::ContentReplace { content, .. } => Ok(content.clone()),
        _ => Err(RenderError::PatchInvalid {
            detail: "non-content PatchOp passed to apply_content_op".to_owned(),
        }),
    }
}

pub(crate) fn split_runs_at_utf8(
    runs: &[Run],
    split_u8: usize,
) -> Result<(Vec<Run>, Vec<Run>), RenderError> {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut cur = 0usize;
    let mut split_done = split_u8 == 0;

    for r in runs {
        let len = r.text.len();
        let next = cur + len;
        if split_done {
            right.push(r.clone());
        } else if next <= split_u8 {
            left.push(r.clone());
            if next == split_u8 {
                split_done = true;
            }
        } else {
            // Split occurs strictly inside `r`: forbidden on atomic InlineNode runs!
            if r.atom.is_some() {
                return Err(RenderError::PatchInvalid {
                    detail: "cannot split inside atomic InlineNode run".to_owned(),
                });
            }
            let rel = split_u8 - cur;
            if !r.text.is_char_boundary(rel) {
                return Err(RenderError::PatchInvalid {
                    detail: "split offset falls mid-UTF8 scalar".to_owned(),
                });
            }
            left.push(Run {
                text: Arc::from(&r.text[..rel]),
                styles: r.styles.clone(),
                link: r.link.clone(),
                atom: None,
                is_hard_break: false,
            });
            right.push(Run {
                text: Arc::from(&r.text[rel..]),
                styles: r.styles.clone(),
                link: r.link.clone(),
                atom: None,
                is_hard_break: false,
            });
            split_done = true;
        }
        cur = next;
    }

    if !split_done {
        return Err(RenderError::PatchInvalid {
            detail: format!("split offset {split_u8} exceeds content length {cur}"),
        });
    }
    Ok((left, right))
}

pub(crate) fn normalize_runs(raw: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::with_capacity(raw.len());
    for mut r in raw {
        if r.text.is_empty() {
            continue;
        }
        r.styles = StyleSet::from_vec_canonical(r.styles.as_slice().to_vec());
        if let Some(prev) = out.last_mut() {
            if prev.can_merge_with(&r) {
                let mut s = String::with_capacity(prev.text.len() + r.text.len());
                s.push_str(&prev.text);
                s.push_str(&r.text);
                prev.text = Arc::from(s.as_str());
                continue;
            }
        }
        out.push(r);
    }
    out
}

/// Applies `ops` atomically to `decorations` (`§8.3`, `§9.4`).
pub fn apply_decoration_patches(
    decorations: &ProjectedDecorationSet,
    ops: &[DecorationPatchOp],
) -> Result<ProjectedDecorationSet, RenderError> {
    if ops.is_empty() {
        return Ok(decorations.clone());
    }
    let mut map = decorations.by_block().clone();
    let unit = decorations.unit;

    for op in ops {
        match op {
            DecorationPatchOp::ClearAll => map.clear(),
            DecorationPatchOp::Clear { block_id, id } => {
                if let Some(list) = map.get_mut(block_id) {
                    list.retain(|d| d.id != *id);
                    if list.is_empty() {
                        map.remove(block_id);
                    }
                }
            }
            DecorationPatchOp::Set(dec) => {
                if dec.unit != unit {
                    return Err(RenderError::PatchInvalid {
                        detail: format!(
                            "decoration.set unit {:?} mismatches decoration set unit {:?}",
                            dec.unit, unit
                        ),
                    });
                }
                let bid = dec.target.block_id();
                let list = map.entry(bid).or_default();
                list.retain(|existing| existing.id != dec.id);
                list.push(dec.clone());
                list.sort_by_key(|d| (Reverse(d.priority), d.id));
            }
        }
    }

    Ok(rebuild_projected_set(unit, map))
}

fn rebuild_projected_set(
    unit: OffsetUnit,
    mut map: BTreeMap<BlockId, Vec<crate::tree::ProjectedDecoration>>,
) -> ProjectedDecorationSet {
    for list in map.values_mut() {
        list.sort_by_key(|d| (Reverse(d.priority), d.id));
    }
    map.retain(|_, list| !list.is_empty());
    // Construct via helper on decorations module? Wait: ProjectedDecorationSet.by_block is private to `tree::decorations`,
    // so let's construct via `ProjectedDecorationSet::from_sorted_map`!
    ProjectedDecorationSet::from_sorted_map(unit, map)
}
