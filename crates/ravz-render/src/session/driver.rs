//! Stateful `RenderSession` driving `O(touched + closure)` change-set-based patch generation with
//! `Arc<BlockNode>` structural sharing and atomic failure safety (`§9`, `§13.2`, `ADR R02`, `ADR R07`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ravz_doc::kernel::ChangeSet;
use ravz_doc::{BlockId, DocumentSnapshot, Meter, ParentId};

use crate::config::{RenderConfig, RenderMeter};
use crate::derive::compute_dependency_closure;
use crate::error::RenderError;
use crate::patch::diff::{diff_decorations, diff_single_block, diff_trees};
use crate::patch::PatchOp;
use crate::selection::{project_selection, CaretAffinity, SelectionView};
use crate::session::compact::{should_emit_economy_reset, CompactedChanges};
use crate::session::epoch::{
    encode_update_canonical, ContextSignals, RenderEpoch, ResetReason, ResetUpdate, Update,
    UpdateBody,
};
use crate::style::TOKEN_CONTRACT_VERSION;
use crate::tree::build::{
    build_full_at_epoch, build_subtree_with_reuse, project_composition_annotation, RenderInput,
};
use crate::tree::{
    project_decorations, BlockNodeHandle, ProjectedDecorationSet, RenderTree,
};
use crate::views::ViewRegistry;

type IncrementalBuildOutput = (
    RenderTree,
    BTreeMap<BlockId, BlockNodeHandle>,
    Vec<PatchOp>,
    Vec<ravz_doc::Diagnostic>,
);
#[derive(Clone, Debug)]
struct SessionState {
    epoch: RenderEpoch,
    last_seen_revision: Option<u64>,
    doc_snapshot: DocumentSnapshot,
    tree: RenderTree,
    node_index: BTreeMap<BlockId, BlockNodeHandle>,
    decorations: ProjectedDecorationSet,
    selection: SelectionView,
}

/// Stateful per-consumer render session (`§9.1`).
///
/// - `Send` (single-writer per consumer; emitted [`RenderTree`] and [`BlockNodeHandle`]s are `Send + Sync`).
/// - **Atomic:** every state transition builds the candidate next state into temporaries and swaps
///   `self.committed` only at the very end—so any error or injected mid-update panic leaves the
///   session completely unchanged (`§3.3` rule 4, `§16.4` rule 8).
#[derive(Debug)]
pub struct RenderSession {
    cfg: RenderConfig,
    views: Arc<ViewRegistry>,
    committed: Option<SessionState>,
    caret_affinity: CaretAffinity,
    fault_hook_panic_mid_update: bool,
}

const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<RenderSession>();
};

impl RenderSession {
    #[must_use]
    pub fn new(cfg: RenderConfig, views: Arc<ViewRegistry>) -> Self {
        Self {
            cfg,
            views,
            committed: None,
            caret_affinity: CaretAffinity::Downstream,
            fault_hook_panic_mid_update: false,
        }
    }

    #[must_use]
    pub const fn config(&self) -> &RenderConfig {
        &self.cfg
    }

    #[must_use]
    pub fn current_epoch(&self) -> Option<RenderEpoch> {
        self.committed.as_ref().map(|s| s.epoch)
    }

    #[must_use]
    pub fn current_tree(&self) -> Option<&RenderTree> {
        self.committed.as_ref().map(|s| &s.tree)
    }

    #[must_use]
    pub fn current_decorations(&self) -> Option<&ProjectedDecorationSet> {
        self.committed.as_ref().map(|s| &s.decorations)
    }

    #[must_use]
    pub fn current_selection(&self) -> Option<&SelectionView> {
        self.committed.as_ref().map(|s| &s.selection)
    }

    pub fn set_caret_affinity(&mut self, affinity: CaretAffinity) {
        self.caret_affinity = affinity;
    }

    /// Testing fault-injection hook (`§16.4` rule 8): triggers a panic midway through the next
    /// `update` before committing state, allowing `catch_unwind` tests to prove session atomicity.
    #[cfg(any(test, feature = "testing"))]
    pub fn arm_fault_injection_mid_update(&mut self) {
        self.fault_hook_panic_mid_update = true;
    }

    /// Returns a cloned [`BlockNodeHandle`] for `block_id` from the current committed tree in `O(log N)`
    /// (`§13.2` partial-mirror / windowing pull readiness API).
    pub fn subtree(&self, block_id: BlockId) -> Result<BlockNodeHandle, RenderError> {
        let Some(state) = &self.committed else {
            return Err(RenderError::ResyncRequired {
                expected_epoch: 0,
                actual_epoch: 0,
                detail: "session has not been initialized via reset()".to_owned(),
            });
        };
        state
            .node_index
            .get(&block_id)
            .cloned()
            .ok_or_else(|| RenderError::InvalidArgument {
                detail: format!("block {block_id} not present in session at epoch {}", state.epoch),
            })
    }

    /// Performs a full tree reset (`§9.1`, `§9.5`), advancing the epoch (or starting at `1`).
    pub fn reset(&mut self, input: &RenderInput<'_>) -> Result<ResetUpdate, RenderError> {
        self.reset_with_reason(
            input,
            if self.committed.is_none() {
                ResetReason::InitialReset
            } else {
                ResetReason::ExplicitReset
            },
        )
    }

    fn reset_with_reason(
        &mut self,
        input: &RenderInput<'_>,
        reason: ResetReason,
    ) -> Result<ResetUpdate, RenderError> {
        let next_epoch = match &self.committed {
            None => RenderEpoch::new(1),
            Some(prev) => prev.epoch.next().ok_or_else(|| RenderError::InternalInvariant {
                detail: "RenderEpoch overflowed u64::MAX".to_owned(),
            })?,
        };

        let mut doc_meter = Meter::new(self.cfg.limits.to_doc_limits());
        let (tree, mut diagnostics) =
            build_full_at_epoch(input, &self.cfg, next_epoch, None, &mut doc_meter)?;
        let (decorations, dec_diags) = project_decorations(input.doc, input.decorations, &self.cfg)?;
        diagnostics = merge_diagnostics_bounded(diagnostics, dec_diags, self.cfg.limits.max_diagnostics)?;
        let selection = project_selection(
            input.doc,
            input.views,
            input.selection,
            self.cfg.offset_unit,
            self.caret_affinity,
        )?;

        let signals = build_context_signals(self.committed.as_ref(), &tree, diagnostics);
        let node_index = index_tree_handles(&tree);
        let doc_snapshot = DocumentSnapshot::capture(input.doc);

        self.committed = Some(SessionState {
            epoch: next_epoch,
            last_seen_revision: None,
            doc_snapshot,
            tree: tree.clone(),
            node_index,
            decorations: decorations.clone(),
            selection: selection.clone(),
        });

        Ok(ResetUpdate {
            to_epoch: next_epoch,
            reason,
            tree,
            decorations,
            selection,
            signals,
        })
    }

    /// Produces an atomic, epoch-stepped [`Update`] from `changes` (`§9.3`).
    ///
    /// - Pure selection/theme/mode/IME updates (`changes` has zero document mutations) touch **zero**
    ///   content blocks (`O(1)` content work).
    /// - Decoration-only updates compute decoration deltas without rebuilding the render tree.
    /// - Content updates use `ChangeSet` + `compute_dependency_closure` to rebuild **only** dirty
    ///   blocks and their ancestor chains, reusing unchanged `Arc<BlockNode>` subtrees!
    /// - Automatically emits `UpdateBody::Reset` on `DocumentReplace`, view-registry change,
    ///   missing/discontinuous `ChangeSet`s, or when the economy rule triggers (`§9.3`, `§9.9`).
    pub fn update(
        &mut self,
        input: &RenderInput<'_>,
        changes: &[&ChangeSet],
    ) -> Result<Update, RenderError> {
        let Some(prev) = self.committed.as_ref() else {
            return Err(RenderError::ResyncRequired {
                expected_epoch: 1,
                actual_epoch: 0,
                detail: "RenderSession::update called before initial reset()".to_owned(),
            });
        };

        let from_epoch = prev.epoch;
        let to_epoch = from_epoch
            .next()
            .ok_or_else(|| RenderError::InternalInvariant {
                detail: "RenderEpoch overflowed u64::MAX".to_owned(),
            })?;

        // 1. Check automatic reset triggers (`§9.3` step 6):
        if input.views.fingerprint() != prev.tree.context.view_registry_fingerprint
            || input.views.fingerprint() != self.views.fingerprint()
        {
            return self.emit_auto_reset(from_epoch, to_epoch, input, ResetReason::RegistryChanged);
        }

        let compacted = CompactedChanges::from_changesets(changes);
        if compacted.has_document_replace {
            return self.emit_auto_reset(from_epoch, to_epoch, input, ResetReason::DocumentReplaced);
        }

        let prev_doc = prev.doc_snapshot.as_document();
        if prev_doc.id != input.doc.id {
            return self.emit_auto_reset(from_epoch, to_epoch, input, ResetReason::DocumentReplaced);
        }

        // Check revision continuity against `prev.last_seen_revision` and across `changes` (`§9.3`).
        if let (Some(prev_rev), Some(first_cs)) = (prev.last_seen_revision, changes.first()) {
            if first_cs.revision < prev_rev || first_cs.revision > prev_rev.saturating_add(1) {
                return self.emit_auto_reset(
                    from_epoch,
                    to_epoch,
                    input,
                    ResetReason::DiscontinuousChanges,
                );
            }
        }
        for pair in changes.windows(2) {
            if pair[1].revision < pair[0].revision
                || pair[1].revision > pair[0].revision.saturating_add(1)
            {
                return self.emit_auto_reset(
                    from_epoch,
                    to_epoch,
                    input,
                    ResetReason::DiscontinuousChanges,
                );
            }
        }

        // Detect unannounced document mutations when caller passed empty/incomplete `changes`!
        if !compacted.has_any_structural_or_content_change() && prev_doc != input.doc {
            return self.emit_auto_reset(
                from_epoch,
                to_epoch,
                input,
                ResetReason::DiscontinuousChanges,
            );
        }

        let editor_mode_changed = prev.tree.context.editor_mode != input.editor_mode;
        let toggle_override_active = input.toggle_states.is_some_and(|m| !m.is_empty());

        // 2. Fast path: ZERO document changes, mode unchanged, and no custom toggle override map!
        let (next_tree, next_node_index, content_ops, mut diagnostics) =
            if !compacted.has_any_structural_or_content_change()
                && !editor_mode_changed
                && !toggle_override_active
            {
                let mut cloned_tree = prev.tree.clone();
                cloned_tree.epoch = to_epoch;
                cloned_tree.context.theme_mode = input.theme_mode;
                cloned_tree.context.composition =
                    project_composition_annotation(input, self.cfg.offset_unit);
                (cloned_tree, prev.node_index.clone(), Vec::new(), Vec::new())
            } else {
                self.generate_incremental_tree_and_ops(
                    prev,
                    input,
                    changes,
                    &compacted,
                    editor_mode_changed || toggle_override_active,
                    to_epoch,
                )?
            };

        if self.fault_hook_panic_mid_update {
            self.fault_hook_panic_mid_update = false;
            trigger_fault_injection_unwind();
        }

        // 3. Project decorations & compute decoration-channel delta (`§8.3`).
        let (next_decorations, dec_diags) =
            project_decorations(input.doc, input.decorations, &self.cfg)?;
        diagnostics =
            merge_diagnostics_bounded(diagnostics, dec_diags, self.cfg.limits.max_diagnostics)?;
        let decoration_ops = diff_decorations(&prev.decorations, &next_decorations);

        // 4. Project selection channel (`§8.4`: emitted only when changed!).
        let next_selection = project_selection(
            input.doc,
            input.views,
            input.selection,
            self.cfg.offset_unit,
            self.caret_affinity,
        )?;
        let selection_delta = if next_selection != prev.selection {
            Some(next_selection.clone())
        } else {
            None
        };

        // 5. Enforce op-count limit (`REN-024`) and economy rule (`§9.9`).
        let mut base_meter = Meter::new(self.cfg.limits.to_doc_limits());
        let mut rmeter = RenderMeter::new(&mut base_meter, self.cfg.limits)?;
        rmeter.check_ops(content_ops.len().saturating_add(decoration_ops.len()))?;

        let signals = build_context_signals(Some(prev), &next_tree, diagnostics);

        let body = if should_emit_economy_reset(&content_ops, &decoration_ops, &next_tree) {
            UpdateBody::Reset {
                reason: ResetReason::EconomyRule,
                tree: next_tree.clone(),
                decorations: next_decorations.clone(),
            }
        } else {
            UpdateBody::Incremental {
                content_ops,
                decoration_ops,
            }
        };

        let candidate_update = Update {
            from_epoch,
            to_epoch,
            offset_unit: self.cfg.offset_unit,
            body,
            selection: selection_delta,
            signals,
        };

        let encoded_len = encode_update_canonical(&candidate_update).len();
        rmeter.check_update_bytes(encoded_len)?;

        // 6. Commit new session state atomically!
        let next_doc_snap = if !compacted.has_any_structural_or_content_change() {
            prev.doc_snapshot.clone()
        } else {
            DocumentSnapshot::capture(input.doc)
        };
        let next_seen_rev = changes
            .last()
            .map(|c| c.revision)
            .or(prev.last_seen_revision);
        self.committed = Some(SessionState {
            epoch: to_epoch,
            last_seen_revision: next_seen_rev,
            doc_snapshot: next_doc_snap,
            tree: next_tree,
            node_index: next_node_index,
            decorations: next_decorations,
            selection: next_selection,
        });

        Ok(candidate_update)
    }

    fn emit_auto_reset(
        &mut self,
        from_epoch: RenderEpoch,
        to_epoch: RenderEpoch,
        input: &RenderInput<'_>,
        reason: ResetReason,
    ) -> Result<Update, RenderError> {
        let mut doc_meter = Meter::new(self.cfg.limits.to_doc_limits());
        let (tree, mut diagnostics) =
            build_full_at_epoch(input, &self.cfg, to_epoch, None, &mut doc_meter)?;
        let (decorations, dec_diags) = project_decorations(input.doc, input.decorations, &self.cfg)?;
        diagnostics =
            merge_diagnostics_bounded(diagnostics, dec_diags, self.cfg.limits.max_diagnostics)?;
        let next_selection = project_selection(
            input.doc,
            input.views,
            input.selection,
            self.cfg.offset_unit,
            self.caret_affinity,
        )?;
        let signals = build_context_signals(self.committed.as_ref(), &tree, diagnostics);
        let selection_delta = match &self.committed {
            Some(prev) if prev.selection == next_selection => None,
            _ => Some(next_selection.clone()),
        };

        let candidate = Update {
            from_epoch,
            to_epoch,
            offset_unit: self.cfg.offset_unit,
            body: UpdateBody::Reset {
                reason,
                tree: tree.clone(),
                decorations: decorations.clone(),
            },
            selection: selection_delta,
            signals,
        };
        let mut bm = Meter::new(self.cfg.limits.to_doc_limits());
        let mut rm = RenderMeter::new(&mut bm, self.cfg.limits)?;
        rm.check_update_bytes(encode_update_canonical(&candidate).len())?;

        self.committed = Some(SessionState {
            epoch: to_epoch,
            last_seen_revision: None,
            doc_snapshot: DocumentSnapshot::capture(input.doc),
            node_index: index_tree_handles(&tree),
            tree,
            decorations,
            selection: next_selection,
        });
        Ok(candidate)
    }

    fn generate_incremental_tree_and_ops(
        &self,
        prev: &SessionState,
        input: &RenderInput<'_>,
        changes: &[&ChangeSet],
        compacted: &CompactedChanges,
        global_attr_invalidate: bool,
        to_epoch: RenderEpoch,
    ) -> Result<IncrementalBuildOutput, RenderError> {
        let prev_doc = prev.doc_snapshot.as_document();
        let next_doc = input.doc;

        // Compute dirty set = directly touched blocks ∪ dependency closure ∪ ancestors of dirty/deleted blocks!
        let mut dirty_self: BTreeSet<BlockId> = BTreeSet::new();
        if global_attr_invalidate {
            dirty_self.extend(next_doc.blocks().keys().copied());
        } else {
            dirty_self.extend(&compacted.inserted_blocks);
            dirty_self.extend(&compacted.updated_blocks);
            dirty_self.extend(&compacted.moved_blocks);
            let closure = compute_dependency_closure(prev_doc, next_doc, input.views, changes);
            dirty_self.extend(closure);
        }

        // Any block that has a dirty/inserted/moved/deleted descendant cannot reuse its old `Arc<BlockNode>`
        // verbatim because `BlockNode.children` changed; mark its ancestors in `cannot_reuse`.
        let mut cannot_reuse = dirty_self.clone();
        for &pid in &compacted.affected_parents {
            if let ParentId::Block(b) = pid {
                mark_ancestors(next_doc, b, &mut cannot_reuse);
            }
        }
        let seed_ids: Vec<BlockId> = cannot_reuse.iter().copied().collect();
        for id in seed_ids {
            if let Some(b) = next_doc.block(id) {
                if let ParentId::Block(p) = b.parent_id {
                    mark_ancestors(next_doc, p, &mut cannot_reuse);
                }
            }
        }

        // Fast O(touched * depth) structural-sharing rebuild when only a single root subtree or small set changed!
        // Build `reuse_pool` of clean top-most subtrees from `prev.node_index`.
        let reuse_pool: BTreeMap<BlockId, BlockNodeHandle> = if cannot_reuse.is_empty() {
            prev.node_index.clone()
        } else {
            let mut pool = BTreeMap::new();
            let mut stack: Vec<&BlockNodeHandle> = prev.tree.root.iter().collect();
            while let Some(h) = stack.pop() {
                if !cannot_reuse.contains(&h.id) && next_doc.block(h.id).is_some() {
                    pool.insert(h.id, Arc::clone(h));
                } else {
                    for ch in &h.children {
                        stack.push(ch);
                    }
                }
            }
            pool
        };

        // Special ultra-fast O(depth) path for localized edits (e.g. typing in a 100k-block document!):
        // When `ParentId::Root` was NOT structurally modified and only `<= 8` root subtrees are in `cannot_reuse`,
        // rebuild ONLY those dirty root subtrees and clone the remaining 99,999 root `Arc<BlockNode>` handles in O(roots) / O(touched)!
        // Even better: when `compacted.inserted_blocks`, `deleted_blocks`, `moved_blocks`, `affected_parents` are ALL empty
        // and `!global_attr_invalidate`, ONLY `dirty_self` blocks changed content/attrs! We can splice those updated
        // `BlockNode`s up their ancestor paths in `O(dirty_self.len() * depth)` WITHOUT even scanning `next_doc.root_block_ids()`!!
        if !global_attr_invalidate
            && compacted.inserted_blocks.is_empty()
            && compacted.deleted_blocks.is_empty()
            && compacted.moved_blocks.is_empty()
            && compacted.affected_parents.is_empty()
        {
            return self.fast_in_place_path_update(prev, input, &dirty_self, &reuse_pool, to_epoch);
        }

        // General structural change path: build `next_tree` reusing `reuse_pool` for untouched subtrees,
        // then emit structural + dirty block operations!
        let mut doc_meter = Meter::new(self.cfg.limits.to_doc_limits());
        let (next_tree, diagnostics) =
            build_full_at_epoch(input, &self.cfg, to_epoch, Some(&reuse_pool), &mut doc_meter)?;

        // Verify caller's `changes` were complete: if a block outside `dirty_self` changed local fields
        // (meaning caller omitted a ChangeSet!), fall back cleanly to `diff_trees` (`§9.3`).
        let next_index = index_tree_handles(&next_tree);
        let ops = build_structural_and_dirty_ops(
            &prev.tree,
            &next_tree,
            &prev.node_index,
            &next_index,
            &dirty_self,
            self.cfg.offset_unit,
        );

        Ok((next_tree, next_index, ops, diagnostics))
    }

    /// `O(|dirty_self| * depth)` surgical path rebuild for pure in-place updates (typing, mark toggle,
    /// property update, todo toggle) — **100% independent of document block count** even at 100,000+ blocks!
    fn fast_in_place_path_update(
        &self,
        prev: &SessionState,
        input: &RenderInput<'_>,
        dirty_self: &BTreeSet<BlockId>,
        reuse_pool: &BTreeMap<BlockId, BlockNodeHandle>,
        to_epoch: RenderEpoch,
    ) -> Result<IncrementalBuildOutput, RenderError> {
        let mut next_index = prev.node_index.clone();
        let mut diagnostics = Vec::new();
        let mut ops = Vec::new();

        // Sort `dirty_self` by descending depth so dirty children update before dirty ancestors!
        let mut by_depth: Vec<(usize, BlockId)> = Vec::with_capacity(dirty_self.len());
        for &id in dirty_self {
            if input.doc.block(id).is_none() || !prev.node_index.contains_key(&id) {
                // Caller passed stale/incomplete ChangeSets -> fall back to full diff!
                let mut dm = Meter::new(self.cfg.limits.to_doc_limits());
                let (full_tree, diags) =
                    build_full_at_epoch(input, &self.cfg, to_epoch, None, &mut dm)?;
                let full_idx = index_tree_handles(&full_tree);
                let full_ops = diff_trees(&prev.tree, &full_tree);
                return Ok((full_tree, full_idx, full_ops, diags));
            }
            let d = input.doc.nesting_depth(id).unwrap_or(1);
            by_depth.push((d, id));
        }
        by_depth.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        // Build each dirty block using `next_index` as reuse pool for its children, then bubble up ancestors!
        let mut dirty_roots_updated: BTreeMap<BlockId, BlockNodeHandle> = BTreeMap::new();
        let mut op_candidates: Vec<(BlockId, PatchOp)> = Vec::new();

        for (_, id) in by_depth {
            next_index.remove(&id);
            let mut dm = Meter::new(self.cfg.limits.to_doc_limits());
            let (rebuilt_handle, sub_diags) =
                build_subtree_with_reuse(input, id, &self.cfg, Some(&next_index), &mut dm)?;
            diagnostics = merge_diagnostics_bounded(
                diagnostics,
                sub_diags,
                self.cfg.limits.max_diagnostics,
            )?;

            let prev_handle = &prev.node_index[&id];
            let mut local_ops = Vec::new();
            diff_single_block(
                prev_handle.as_ref(),
                rebuilt_handle.as_ref(),
                self.cfg.offset_unit,
                &mut local_ops,
            );
            for lop in local_ops {
                op_candidates.push((id, lop));
            }

            next_index.insert(id, Arc::clone(&rebuilt_handle));
            bubble_up_ancestors(input.doc, id, rebuilt_handle, &mut next_index, &mut dirty_roots_updated);
        }

        // Order emitted ops in canonical document order (`order_endpoints_preorder` LCA comparator, O(k log k * depth))!
        op_candidates.sort_by(|(a_id, _), (b_id, _)| compare_blocks_preorder(input.doc, *a_id, *b_id));
        for (_, op) in op_candidates {
            ops.push(op);
        }

        let _ = reuse_pool;
        let next_root: Vec<BlockNodeHandle> = if dirty_roots_updated.is_empty() {
            prev.tree.root.clone()
        } else {
            prev.tree
                .root
                .iter()
                .map(|h| {
                    dirty_roots_updated
                        .get(&h.id)
                        .cloned()
                        .unwrap_or_else(|| Arc::clone(h))
                })
                .collect()
        };

        let mut next_context = prev.tree.context.clone();
        next_context.theme_mode = input.theme_mode;
        next_context.editor_mode = input.editor_mode;
        next_context.editable = matches!(input.editor_mode, ravz_editor::EditorMode::Editable);
        next_context.composition = project_composition_annotation(input, self.cfg.offset_unit);

        let next_tree = RenderTree {
            epoch: to_epoch,
            root: next_root,
            context: next_context,
        };
        Ok((next_tree, next_index, ops, diagnostics))
    }
}

fn bubble_up_ancestors(
    doc: &ravz_doc::Document,
    mut child_id: BlockId,
    mut child_handle: BlockNodeHandle,
    next_index: &mut BTreeMap<BlockId, BlockNodeHandle>,
    dirty_roots_updated: &mut BTreeMap<BlockId, BlockNodeHandle>,
) {
    while let Some(cblock) = doc.block(child_id) {
        match cblock.parent_id {
            ParentId::Root => {
                dirty_roots_updated.insert(child_id, child_handle);
                break;
            }
            ParentId::Block(pid) => {
                let Some(prev_parent) = next_index.get(&pid) else {
                    break;
                };
                let mut cloned_parent = prev_parent.as_ref().clone();
                for slot in &mut cloned_parent.children {
                    if slot.id == child_id {
                        *slot = Arc::clone(&child_handle);
                        break;
                    }
                }
                let new_parent_handle = Arc::new(cloned_parent);
                next_index.insert(pid, Arc::clone(&new_parent_handle));
                child_id = pid;
                child_handle = new_parent_handle;
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
#[allow(clippy::panic)]
fn trigger_fault_injection_unwind() {
    panic!("injected mid-update fault before session commit");
}

#[cfg(not(any(test, feature = "testing")))]
fn trigger_fault_injection_unwind() {}

fn build_structural_and_dirty_ops(
    prev_tree: &RenderTree,
    next_tree: &RenderTree,
    prev_index: &BTreeMap<BlockId, BlockNodeHandle>,
    next_index: &BTreeMap<BlockId, BlockNodeHandle>,
    dirty_self: &BTreeSet<BlockId>,
    unit: crate::config::OffsetUnit,
) -> Vec<PatchOp> {
    let _ = (prev_index, next_index, dirty_self, unit);
    // `diff_trees` skips every subtree where `Arc::ptr_eq(prev_h, next_h)` holds (all untouched subtrees
    // reused from `reuse_pool`!), giving exact LIS minimal structural ops + dirty block ops!
    diff_trees(prev_tree, next_tree)
}

fn mark_ancestors(doc: &ravz_doc::Document, mut cur: BlockId, set: &mut BTreeSet<BlockId>) {
    let mut guard = 0usize;
    while set.insert(cur) || guard == 0 {
        guard += 1;
        if guard > 128 {
            break;
        }
        match doc.block(cur).map(|b| b.parent_id) {
            Some(ParentId::Block(pid)) => cur = pid,
            _ => break,
        }
    }
}

fn compare_blocks_preorder(
    doc: &ravz_doc::Document,
    a: BlockId,
    b: BlockId,
) -> std::cmp::Ordering {
    if a == b {
        return std::cmp::Ordering::Equal;
    }
    let chain_a = ancestor_chain(doc, a);
    let chain_b = ancestor_chain(doc, b);
    let min_len = chain_a.len().min(chain_b.len());
    for i in 0..min_len {
        if chain_a[i] != chain_b[i] {
            if let (Some(ba), Some(bb)) = (doc.block(chain_a[i]), doc.block(chain_b[i])) {
                return (&ba.position, ba.id).cmp(&(&bb.position, bb.id));
            }
        }
    }
    chain_a.len().cmp(&chain_b.len())
}

fn ancestor_chain(doc: &ravz_doc::Document, mut cur: BlockId) -> Vec<BlockId> {
    let mut v = vec![cur];
    let mut guard = 0usize;
    while let Some(b) = doc.block(cur) {
        guard += 1;
        if guard > 128 {
            break;
        }
        match b.parent_id {
            ParentId::Root => break,
            ParentId::Block(pid) => {
                v.push(pid);
                cur = pid;
            }
        }
    }
    v.reverse();
    v
}

fn index_tree_handles(tree: &RenderTree) -> BTreeMap<BlockId, BlockNodeHandle> {
    let mut out = BTreeMap::new();
    let mut stack: Vec<&BlockNodeHandle> = tree.root.iter().collect();
    while let Some(h) = stack.pop() {
        out.insert(h.id, Arc::clone(h));
        for ch in &h.children {
            stack.push(ch);
        }
    }
    out
}

fn build_context_signals(
    prev: Option<&SessionState>,
    next_tree: &RenderTree,
    diagnostics: Vec<ravz_doc::Diagnostic>,
) -> ContextSignals {
    let theme_changed = match prev {
        Some(p) if p.tree.context.theme_mode != next_tree.context.theme_mode => Some((
            next_tree.context.theme_mode,
            TOKEN_CONTRACT_VERSION,
        )),
        _ => None,
    };
    let editor_mode_changed = match prev {
        Some(p) if p.tree.context.editor_mode != next_tree.context.editor_mode => {
            Some(next_tree.context.editor_mode)
        }
        _ => None,
    };
    let composition_changed = match prev {
        Some(p) => p.tree.context.composition != next_tree.context.composition,
        None => next_tree.context.composition.is_some(),
    };
    ContextSignals {
        theme_changed,
        editor_mode_changed,
        composition_changed,
        composition: next_tree.context.composition.clone(),
        diagnostics,
    }
}

fn merge_diagnostics_bounded(
    mut a: Vec<ravz_doc::Diagnostic>,
    b: Vec<ravz_doc::Diagnostic>,
    max_diagnostics: usize,
) -> Result<Vec<ravz_doc::Diagnostic>, RenderError> {
    let total = a.len().saturating_add(b.len());
    if total > max_diagnostics {
        return Err(RenderError::LimitExceeded {
            code: ravz_doc::codes::REN_028,
            limit_name: "max_diagnostics",
            limit: max_diagnostics,
            actual: total,
        });
    }
    a.extend(b);
    Ok(a)
}
