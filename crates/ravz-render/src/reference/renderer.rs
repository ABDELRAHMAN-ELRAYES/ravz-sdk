//! Reference renderer implementing epoch validation, atomic patch application, canonical
//! projection, and partial-mirror windowing readiness (`§13.2`, `§14.1`).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use ravz_doc::BlockId;

use crate::config::{OffsetUnit, PlatformCapabilities};
use crate::error::RenderError;
use crate::patch::{apply_decoration_patches, apply_patches, PatchOp};
use crate::reference::projection::{
    build_projection, encode_projection_canonical, project_single_block, ProjectedBlockView,
    RenderProjection,
};
use crate::selection::SelectionView;
use crate::session::{ContextSignals, RenderEpoch, RenderSession, ResetUpdate, Update, UpdateBody};
use crate::tree::{BlockNodeHandle, ProjectedDecorationSet, RenderTree};

/// Reference consumer verifying the render engine's epoch and patch protocol (`§14.1`).
///
/// Supports both **Full Mirror** mode (maintaining the complete `RenderTree`) and **Partial Mirror**
/// mode (`§13.2` item 5: maintaining only a chosen window of `BlockId`s and pulling unmaterialized
/// subtrees on demand from [`RenderSession::subtree`]).
#[derive(Clone, Debug)]
pub struct ReferenceRenderer {
    capabilities: PlatformCapabilities,
    epoch: Option<RenderEpoch>,
    tree: Option<RenderTree>,
    partial_window: Option<BTreeSet<BlockId>>,
    partial_nodes: BTreeMap<BlockId, BlockNodeHandle>,
    decorations: ProjectedDecorationSet,
    selection: SelectionView,
    last_signals: ContextSignals,
}

impl ReferenceRenderer {
    /// Creates an uninitialized full-mirror [`ReferenceRenderer`].
    #[must_use]
    pub fn new(capabilities: PlatformCapabilities) -> Self {
        let unit = capabilities.offset_unit;
        Self {
            capabilities,
            epoch: None,
            tree: None,
            partial_window: None,
            partial_nodes: BTreeMap::new(),
            decorations: ProjectedDecorationSet::new(unit),
            selection: SelectionView::None,
            last_signals: ContextSignals::default(),
        }
    }

    /// Creates a **partial-mirror** [`ReferenceRenderer`] (`§13.2` readiness property 5) that
    /// retains only blocks in `initial_window` and pulls newly entered blocks via [`Self::pull_block`].
    #[must_use]
    pub fn new_partial(
        capabilities: PlatformCapabilities,
        initial_window: BTreeSet<BlockId>,
    ) -> Self {
        let unit = capabilities.offset_unit;
        Self {
            capabilities,
            epoch: None,
            tree: None,
            partial_window: Some(initial_window),
            partial_nodes: BTreeMap::new(),
            decorations: ProjectedDecorationSet::new(unit),
            selection: SelectionView::None,
            last_signals: ContextSignals::default(),
        }
    }

    #[must_use]
    pub const fn epoch(&self) -> Option<RenderEpoch> {
        self.epoch
    }

    #[must_use]
    pub const fn tree(&self) -> Option<&RenderTree> {
        self.tree.as_ref()
    }

    #[must_use]
    pub const fn decorations(&self) -> &ProjectedDecorationSet {
        &self.decorations
    }

    #[must_use]
    pub const fn selection(&self) -> &SelectionView {
        &self.selection
    }

    #[must_use]
    pub const fn last_signals(&self) -> &ContextSignals {
        &self.last_signals
    }

    #[must_use]
    pub const fn capabilities(&self) -> &PlatformCapabilities {
        &self.capabilities
    }

    /// Applies a full [`ResetUpdate`], recovering synchronization from any prior state (`§9.5`).
    pub fn apply_reset(&mut self, reset: &ResetUpdate) {
        if let Some(window) = &self.partial_window {
            self.partial_nodes.clear();
            populate_partial_from_tree(&reset.tree, window, &mut self.partial_nodes);
            let mut shell = reset.tree.clone();
            shell.root.clear();
            self.tree = Some(shell);
        } else {
            self.tree = Some(reset.tree.clone());
        }
        self.epoch = Some(reset.to_epoch);
        self.decorations = reset.decorations.clone();
        self.selection = reset.selection.clone();
        self.last_signals = reset.signals.clone();
    }

    /// Applies an [`Update`] atomically, enforcing strict epoch continuity (`REN-014`, `RESYNC_REQUIRED`).
    pub fn apply_update(&mut self, update: &Update) -> Result<(), RenderError> {
        let Some(cur_epoch) = self.epoch else {
            return Err(RenderError::ResyncRequired {
                expected_epoch: 0,
                actual_epoch: update.from_epoch.as_u64(),
                detail: "renderer has not received an initial reset".to_owned(),
            });
        };
        if cur_epoch != update.from_epoch {
            return Err(RenderError::ResyncRequired {
                expected_epoch: cur_epoch.as_u64(),
                actual_epoch: update.from_epoch.as_u64(),
                detail: format!(
                    "renderer holds epoch {}, but update requires from_epoch {}",
                    cur_epoch, update.from_epoch
                ),
            });
        }

        match &update.body {
            UpdateBody::Reset {
                tree, decorations, ..
            } => {
                if let Some(window) = &self.partial_window {
                    self.partial_nodes.clear();
                    populate_partial_from_tree(tree, window, &mut self.partial_nodes);
                    let mut shell = tree.clone();
                    shell.root.clear();
                    self.tree = Some(shell);
                } else {
                    self.tree = Some(tree.clone());
                }
                self.decorations = decorations.clone();
            }
            UpdateBody::Incremental {
                content_ops,
                decoration_ops,
            } => {
                let next_decs = apply_decoration_patches(&self.decorations, decoration_ops)?;

                if let Some(window) = &self.partial_window {
                    let next_partial = apply_partial_ops(
                        &self.partial_nodes,
                        window,
                        content_ops,
                        update.offset_unit,
                    )?;
                    self.partial_nodes = next_partial;
                    if let Some(shell) = &mut self.tree {
                        shell.epoch = update.to_epoch;
                        if let Some((mode, _)) = update.signals.theme_changed {
                            shell.context.theme_mode = mode;
                        }
                        if let Some(emode) = update.signals.editor_mode_changed {
                            shell.context.editor_mode = emode;
                            shell.context.editable =
                                matches!(emode, ravz_editor::EditorMode::Editable);
                        }
                        if update.signals.composition_changed {
                            shell.context.composition = update.signals.composition.clone();
                        }
                    }
                } else {
                    let Some(cur_tree) = &self.tree else {
                        return Err(RenderError::ResyncRequired {
                            expected_epoch: 0,
                            actual_epoch: update.from_epoch.as_u64(),
                            detail: "missing baseline tree".to_owned(),
                        });
                    };
                    let mut next_ctx = cur_tree.context.clone();
                    if let Some((mode, _)) = update.signals.theme_changed {
                        next_ctx.theme_mode = mode;
                    }
                    if let Some(emode) = update.signals.editor_mode_changed {
                        next_ctx.editor_mode = emode;
                        next_ctx.editable = matches!(emode, ravz_editor::EditorMode::Editable);
                    }
                    if update.signals.composition_changed {
                        next_ctx.composition = update.signals.composition.clone();
                    }
                    let next_tree =
                        apply_patches(cur_tree, content_ops, update.to_epoch, Some(next_ctx))?;
                    self.tree = Some(next_tree);
                }
                self.decorations = next_decs;
            }
        }

        if let Some(sel) = &update.selection {
            self.selection = sel.clone();
        }
        self.epoch = Some(update.to_epoch);
        self.last_signals = update.signals.clone();
        Ok(())
    }

    /// Updates the partial-mirror window, pulling any newly entered blocks from `session` (`§13.2`).
    pub fn set_partial_window_and_pull(
        &mut self,
        new_window: BTreeSet<BlockId>,
        session: &RenderSession,
    ) -> Result<(), RenderError> {
        if self.epoch != session.current_epoch() {
            return Err(RenderError::ResyncRequired {
                expected_epoch: self.epoch.map_or(0, RenderEpoch::as_u64),
                actual_epoch: session.current_epoch().map_or(0, RenderEpoch::as_u64),
                detail: "partial-mirror pull requires matching session epoch".to_owned(),
            });
        }
        self.partial_nodes.retain(|id, _| new_window.contains(id));
        for &id in &new_window {
            if let std::collections::btree_map::Entry::Vacant(slot) = self.partial_nodes.entry(id) {
                if let Ok(handle) = session.subtree(id) {
                    slot.insert(handle);
                }
            }
        }
        self.partial_window = Some(new_window);
        Ok(())
    }

    /// Projects a single materialized block from partial-mirror mode (`§13.2`).
    pub fn project_partial_block(
        &self,
        block_id: BlockId,
    ) -> Result<ProjectedBlockView, RenderError> {
        let Some(handle) = self.partial_nodes.get(&block_id) else {
            return Err(RenderError::GeometryUnavailable {
                block_raw_id: block_id.as_u128(),
            });
        };
        let selected_set: HashSet<BlockId> = match &self.selection {
            SelectionView::Blocks(ids) => ids.iter().copied().collect(),
            SelectionView::Node { block_id } => {
                let mut s = HashSet::new();
                s.insert(*block_id);
                s
            }
            _ => HashSet::new(),
        };
        let unit = self
            .tree
            .as_ref()
            .map_or(self.capabilities.offset_unit, |t| t.context.offset_unit);
        project_single_block(
            handle.as_ref(),
            None,
            unit,
            &self.decorations,
            &selected_set,
            &self.capabilities,
        )
    }

    /// Extracts the complete [`RenderProjection`] (full-mirror mode; `§14.1`).
    pub fn project(&self) -> Result<RenderProjection, RenderError> {
        let Some(tree) = &self.tree else {
            return Err(RenderError::ResyncRequired {
                expected_epoch: 1,
                actual_epoch: 0,
                detail: "cannot project before initial reset".to_owned(),
            });
        };
        build_projection(tree, &self.decorations, &self.selection, &self.capabilities)
    }

    /// Extracts the canonical JSON string of [`Self::project`].
    pub fn project_canonical_json(&self) -> Result<String, RenderError> {
        Ok(encode_projection_canonical(&self.project()?))
    }
}

fn populate_partial_from_tree(
    tree: &RenderTree,
    window: &BTreeSet<BlockId>,
    out: &mut BTreeMap<BlockId, BlockNodeHandle>,
) {
    let mut stack: Vec<&BlockNodeHandle> = tree.root.iter().collect();
    while let Some(h) = stack.pop() {
        if window.contains(&h.id) {
            out.insert(h.id, std::sync::Arc::clone(h));
        }
        for ch in &h.children {
            stack.push(ch);
        }
    }
}

fn apply_partial_ops(
    current: &BTreeMap<BlockId, BlockNodeHandle>,
    window: &BTreeSet<BlockId>,
    ops: &[PatchOp],
    expected_unit: OffsetUnit,
) -> Result<BTreeMap<BlockId, BlockNodeHandle>, RenderError> {
    let mut next = current.clone();
    for op in ops {
        match op {
            PatchOp::BlockInsert { subtree, .. } => {
                let mut st = vec![subtree];
                while let Some(h) = st.pop() {
                    if window.contains(&h.id) {
                        next.insert(h.id, std::sync::Arc::clone(h));
                    }
                    for ch in &h.children {
                        st.push(ch);
                    }
                }
            }
            PatchOp::BlockRemove { block_id } => {
                next.remove(block_id);
            }
            PatchOp::BlockMove { .. } => {}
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
                if let Some(prev_h) = next.get(block_id) {
                    let mut n = prev_h.as_ref().clone();
                    n.kind.clone_from(kind);
                    n.class = *class;
                    n.role = *role;
                    n.children_layout = *children_layout;
                    n.nesting_depth = *nesting_depth;
                    n.editable = *editable;
                    n.attrs.clone_from(attrs);
                    n.marker = *marker;
                    n.table = *table;
                    n.table_grid.clone_from(table_grid);
                    n.island.clone_from(island);
                    n.placeholder.clone_from(placeholder);
                    n.semantics.clone_from(semantics);
                    next.insert(*block_id, std::sync::Arc::new(n));
                }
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
                if let Some(prev_h) = next.get(block_id) {
                    let mut n = prev_h.as_ref().clone();
                    n.nesting_depth = *nesting_depth;
                    n.editable = *editable;
                    for k in unset_attrs {
                        n.attrs.remove(k);
                    }
                    for (k, v) in set_attrs {
                        n.attrs.insert(*k, v.clone());
                    }
                    n.marker = *marker;
                    n.table = *table;
                    n.table_grid.clone_from(table_grid);
                    n.island.clone_from(island);
                    n.semantics.clone_from(semantics);
                    next.insert(*block_id, std::sync::Arc::new(n));
                }
            }
            PatchOp::ContentReplace { block_id, content } => {
                if let Some(prev_h) = next.get(block_id) {
                    let mut n = prev_h.as_ref().clone();
                    n.content = content.clone();
                    next.insert(*block_id, std::sync::Arc::new(n));
                }
            }
            PatchOp::TextEdit { block_id, unit, .. }
            | PatchOp::TextRestyle { block_id, unit, .. } => {
                if *unit != expected_unit {
                    return Err(RenderError::PatchInvalid {
                        detail: "unit mismatch in partial mirror apply".to_owned(),
                    });
                }
                if let Some(prev_h) = next.get(block_id) {
                    let mut n = prev_h.as_ref().clone();
                    n.content = crate::patch::apply_content_op(&n.content, op)?;
                    next.insert(*block_id, std::sync::Arc::new(n));
                }
            }
        }
    }
    Ok(next)
}
