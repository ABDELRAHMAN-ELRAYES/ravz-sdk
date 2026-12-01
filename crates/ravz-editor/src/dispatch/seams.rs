//! Integration seams on [`crate::EditorEngine`]: snapshots, whole-state dumps, `changes_since`,
//! capabilities cache, anchors, `LayoutQuery` navigation, `apply_remote` with IME composition
//! queueing & foreign-origin history rebasing, pending commit tracking, and `revert_pending`.

use ravz_doc::kernel::{
    Bias, ChangeSet, Operation, Selection, TextPosition, TransactionExecutor, TransactionOrigin,
    TransactionPlan,
};
use ravz_doc::IdGenerator;

use crate::commands::capabilities::{compute_capabilities_uncached, Capabilities};
use crate::commands::policies::sync_stored_marks_for_selection;
use crate::error::EditorError;
use crate::history::rebase::{rebase_history_stack, rebase_operation};
use crate::history::Clock;
use crate::selection::anchors::{
    normalize_selection_grapheme, summarize_selection, AnchorId, AnchorRecord, AnchorTable,
    SelectionSummary, SnapDirection,
};
use crate::selection::validate_selection;
use crate::state::ports::{
    CommitEntry, CommitSink, LayoutQuery, LineEdge, TelemetryEvent, TelemetryPort, VerticalDir,
    VisualDir,
};
use crate::state::snapshot::{ChangeSummary, EditorSnapshot, EditorStateDump};

use super::EditorEngine;

/// Tracked local commit awaiting server acknowledgment (`Section 16.3`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PendingCommit {
    pub tx_id: u64,
    pub revision: u64,
    pub inverse_ops: Vec<Operation>,
}

/// Summary returned by [`EditorEngine::revert_pending`].
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct RevertReport {
    pub reverted_tx_ids: Vec<u64>,
    pub skipped_tx_ids: Vec<(u64, &'static str)>,
}

/// All-or-nothing state checkpoint for multi-request boundary `group` rollback (`Phase 4 §7.8` Gap G-01).
#[derive(Clone, Debug)]
pub struct EditorCheckpoint<G: Clone> {
    doc: ravz_doc::Document,
    selection: Selection,
    stored_marks: ravz_doc::richtext::MarkSet,
    composition: Option<crate::input::composition::CompositionState>,
    decorations: crate::plugins::DecorationSet,
    history: crate::history::HistoryStack,
    mode: crate::state::EditorMode,
    revision: u64,
    id_gen: G,
    anchors: AnchorTable,
    change_log: crate::state::snapshot::RecentChangeLog,
    goal_column: Option<crate::state::ports::GoalColumn>,
    queued_remote_txs: Vec<TransactionPlan>,
    pending_commits: Vec<PendingCommit>,
    next_tx_id: u64,
}

/// Error returned when a batch in [`EditorEngine::apply_remote`] halts at `failed_index` after
/// atomically applying the prefix `applied_prefix`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RemoteBatchError {
    pub applied_prefix: Vec<ChangeSet>,
    pub queued_count: usize,
    pub error: EditorError,
}

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    /// Captures an immutable, `O(1)`-cloneable, `Send + Sync` [`EditorSnapshot`].
    #[must_use]
    pub fn snapshot(&self) -> EditorSnapshot {
        EditorSnapshot::capture(&self.state)
    }

    /// Captures a canonical [`EditorStateDump`] of all editor state (document bytes/SHA-256,
    /// selection, marks, anchors, decorations, history counts/bytes, composition, mode, revision).
    pub fn state_dump(&self) -> Result<EditorStateDump, EditorError> {
        EditorStateDump::capture(&self.state, &self.anchors)
    }

    /// Captures a full rollback checkpoint before executing an atomic boundary `group` (`Gap G-01`).
    #[must_use]
    pub fn capture_checkpoint(&self) -> EditorCheckpoint<G>
    where
        G: Clone,
    {
        EditorCheckpoint {
            doc: self.state.doc.clone(),
            selection: self.state.selection.clone(),
            stored_marks: self.state.stored_marks.clone(),
            composition: self.state.composition.clone(),
            decorations: self.state.decorations.clone(),
            history: self.state.history.clone(),
            mode: self.state.mode,
            revision: self.state.revision,
            id_gen: self.id_gen.clone(),
            anchors: self.anchors.clone(),
            change_log: self.change_log.clone(),
            goal_column: self.goal_column,
            queued_remote_txs: self.queued_remote_txs.clone(),
            pending_commits: self.pending_commits.clone(),
            next_tx_id: self.next_tx_id,
        }
    }

    /// Restores all mutable editor state from a previously captured [`EditorCheckpoint`] (`Gap G-01`).
    pub fn restore_checkpoint(&mut self, cp: EditorCheckpoint<G>)
    where
        G: Clone,
    {
        self.state.doc = cp.doc;
        self.state.selection = cp.selection;
        self.state.stored_marks = cp.stored_marks;
        self.state.composition = cp.composition;
        self.state.decorations = cp.decorations;
        self.state.history = cp.history;
        self.state.mode = cp.mode;
        self.state.revision = cp.revision;
        self.id_gen = cp.id_gen;
        self.anchors = cp.anchors;
        self.change_log = cp.change_log;
        self.goal_column = cp.goal_column;
        self.queued_remote_txs = cp.queued_remote_txs;
        self.pending_commits = cp.pending_commits;
        self.next_tx_id = cp.next_tx_id;
        self.capabilities_cache = crate::commands::capabilities::CapabilitiesCache::new();
    }

    /// Returns toolbar/menu [`Capabilities`], using an exactness-preserving cache invalidated by
    /// revision, selection, stored marks, mode, history, or composition changes.
    pub fn capabilities(&mut self) -> Capabilities {
        self.capabilities_cache.get_or_compute(&self.state)
    }

    /// Computes [`Capabilities`] directly without consulting the cache.
    #[must_use]
    pub fn capabilities_uncached(&self) -> Capabilities {
        compute_capabilities_uncached(&self.state)
    }

    /// Returns a semantic [`SelectionSummary`] for screen-reader / accessibility adapters.
    #[must_use]
    pub fn selection_summary(&self) -> SelectionSummary {
        summarize_selection(&self.state.selection, &self.state.doc, &self.state.registry)
    }

    /// Queries aggregated changes since `since_revision` from the bounded recent-change ring
    /// buffer, or fails with `EDT-RESYNC-REQUIRED` if `since_revision` was evicted or replaced.
    pub fn changes_since(&self, since_revision: u64) -> Result<ChangeSummary, EditorError> {
        self.change_log
            .changes_since(since_revision, self.state.revision)
    }

    pub fn set_telemetry_port(&mut self, port: Box<dyn TelemetryPort>) {
        self.telemetry = port;
    }

    pub fn set_commit_sink(&mut self, sink: Option<Box<dyn CommitSink>>) {
        self.commit_sink = sink;
    }

    pub fn set_layout_query(&mut self, layout: Option<Box<dyn LayoutQuery>>) {
        self.layout_query = layout;
    }

    pub fn set_input_rules_enabled(&mut self, enabled: bool) {
        self.state.config.enable_input_rules = enabled;
        self.input_rules.enabled = enabled;
    }

    /// Sets selection after snapping mid-grapheme offsets in `direction` (`SEL-002`, exempting an
    /// active composing block) and emitting `TelemetryEvent::SelectionRepaired` if snapped.
    pub fn set_selection_normalized(
        &mut self,
        selection: Selection,
        direction: SnapDirection,
    ) -> Result<ChangeSet, EditorError> {
        let comp_blk = self
            .state
            .composition
            .as_ref()
            .filter(|c| c.active)
            .map(|c| c.block_id);
        let (snapped, events) =
            normalize_selection_grapheme(&selection, &self.state.doc, direction, comp_blk);
        if let Selection::Block(ids) = &snapped {
            crate::selection::validate_contiguous_block_selection(ids, &self.state.doc)?;
        }
        let cs = self.set_selection(snapped)?;
        for ev in &events {
            self.telemetry.emit(ev);
        }
        Ok(cs)
    }

    /// Registers a tracked [`AnchorId`] bounded by `EditorConfig::max_anchors` (`EDT-LIMIT-EXCEEDED`).
    pub fn create_anchor(
        &mut self,
        position: TextPosition,
        bias: Bias,
    ) -> Result<AnchorId, EditorError> {
        crate::selection::validate_text_position(position, &self.state.doc, &self.state.registry)?;
        self.anchors.insert(position, bias)
    }

    #[must_use]
    pub fn resolve_anchor(&self, id: AnchorId) -> Option<AnchorRecord> {
        self.anchors.resolve(id)
    }

    pub fn remove_anchor(&mut self, id: AnchorId) -> bool {
        self.anchors.remove(id)
    }

    /// Moves a collapsed caret to the start or end of the current visual line via [`LayoutQuery`],
    /// refusing with `CMD-LAYOUT-UNAVAILABLE` if no layout port is attached.
    pub fn move_caret_line_boundary(&mut self, edge: LineEdge) -> Result<ChangeSet, EditorError> {
        let Some(layout) = self.layout_query.as_ref() else {
            return Err(EditorError::LayoutUnavailable {
                command: "move_caret_line_boundary",
            });
        };
        let Selection::Collapsed(pos) = self.state.selection else {
            return Err(EditorError::CannotExecute {
                command: "move_caret_line_boundary",
                reason: "requires collapsed text selection",
            });
        };
        let next_pos =
            layout
                .line_boundary(&self.state.doc, pos, edge)
                .ok_or(EditorError::CannotExecute {
                    command: "move_caret_line_boundary",
                    reason: "no line boundary available",
                })?;
        self.goal_column = None;
        self.set_selection(Selection::Collapsed(next_pos))
    }

    /// Steps a collapsed caret up or down one visual line via [`LayoutQuery`], preserving
    /// [`GoalColumn`] across consecutive vertical moves (`ADR-E13`).
    pub fn move_caret_vertical(&mut self, dir: VerticalDir) -> Result<ChangeSet, EditorError> {
        let Some(layout) = self.layout_query.as_ref() else {
            return Err(EditorError::LayoutUnavailable {
                command: "move_caret_vertical",
            });
        };
        let Selection::Collapsed(pos) = self.state.selection else {
            return Err(EditorError::CannotExecute {
                command: "move_caret_vertical",
                reason: "requires collapsed text selection",
            });
        };
        let prev_goal = self.goal_column;
        let (next_pos, goal) = layout
            .vertical_step(&self.state.doc, pos, dir, prev_goal)
            .ok_or(EditorError::CannotExecute {
                command: "move_caret_vertical",
                reason: "at document edge",
            })?;
        let cs = self.set_selection_preserving_goal(Selection::Collapsed(next_pos))?;
        self.goal_column = Some(goal);
        Ok(cs)
    }

    /// Steps a collapsed caret visually left or right (inverting logical direction on RTL blocks).
    pub fn move_caret_visual(&mut self, dir: VisualDir) -> Result<ChangeSet, EditorError> {
        let Some(layout) = self.layout_query.as_ref() else {
            return Err(EditorError::LayoutUnavailable {
                command: "move_caret_visual",
            });
        };
        let Selection::Collapsed(pos) = self.state.selection else {
            return Err(EditorError::CannotExecute {
                command: "move_caret_visual",
                reason: "requires collapsed text selection",
            });
        };
        let next_pos =
            layout
                .visual_step(&self.state.doc, pos, dir)
                .ok_or(EditorError::CannotExecute {
                    command: "move_caret_visual",
                    reason: "at block boundary",
                })?;
        self.goal_column = None;
        self.set_selection(Selection::Collapsed(next_pos))
    }

    /// Applies ordered remote transactions (`origin: Remote`, `add_to_history: false`, permitted
    /// even in `EditorMode::ReadOnly`).
    ///
    /// - Transactions touching an actively composing block are queued until composition ends (up to
    ///   `max_queued_remote_txs`; overflow cancels composition, emits `RemoteQueueOverflow`, and
    ///   flushes the queue in order).
    /// - Local `HistoryStack` and `pending_commits` are rebased through every applied remote
    ///   `PositionMap` so `undo()` never reverses remote work (`HIS-003`).
    /// - Prefix-atomic: the first failing transaction halts the batch and returns `RemoteBatchError`
    ///   with all already-committed prefix `ChangeSet`s.
    pub fn apply_remote(
        &mut self,
        plans: Vec<TransactionPlan>,
    ) -> Result<Vec<ChangeSet>, Box<RemoteBatchError>> {
        let mut applied = Vec::new();
        let mut queued_count = 0usize;

        for (idx, mut plan) in plans.into_iter().enumerate() {
            plan.origin = TransactionOrigin::Remote;
            plan.add_to_history = false;
            plan.selection_after = None;

            if let Some(comp_blk) = self
                .state
                .composition
                .as_ref()
                .filter(|c| c.active)
                .map(|c| c.block_id)
            {
                if plan_touches_block(&plan, comp_blk) {
                    if self.queued_remote_txs.len() >= self.state.config.max_queued_remote_txs {
                        let limit = self.state.config.max_queued_remote_txs;
                        self.state.composition = None;
                        self.telemetry
                            .emit(&TelemetryEvent::RemoteQueueOverflow { limit });
                        self.telemetry.emit(&TelemetryEvent::CompositionCancelled {
                            block_id: comp_blk.as_u128(),
                            reason: "CMP-QUEUE-OVERFLOW",
                        });
                        let drained = std::mem::take(&mut self.queued_remote_txs);
                        for (q_idx, q_plan) in drained.into_iter().enumerate() {
                            match self.execute_single_remote(q_plan) {
                                Ok(cs) => applied.push(cs),
                                Err(err) => {
                                    return Err(Box::new(RemoteBatchError {
                                        applied_prefix: applied,
                                        queued_count,
                                        error: EditorError::RemoteRejected {
                                            index: q_idx,
                                            code: err.code(),
                                            detail: err.to_string(),
                                        },
                                    }));
                                }
                            }
                        }
                    } else {
                        self.queued_remote_txs.push(plan);
                        queued_count += 1;
                        continue;
                    }
                }
            }

            match self.execute_single_remote(plan) {
                Ok(cs) => applied.push(cs),
                Err(err) => {
                    return Err(Box::new(RemoteBatchError {
                        applied_prefix: applied,
                        queued_count,
                        error: EditorError::RemoteRejected {
                            index: idx,
                            code: err.code(),
                            detail: err.to_string(),
                        },
                    }));
                }
            }
        }

        Ok(applied)
    }

    pub(super) fn flush_queued_remote_txs(&mut self) -> Result<Vec<ChangeSet>, EditorError> {
        if self.queued_remote_txs.is_empty() {
            return Ok(Vec::new());
        }
        let drained = std::mem::take(&mut self.queued_remote_txs);
        let mut out = Vec::with_capacity(drained.len());
        for plan in drained {
            out.push(self.execute_single_remote(plan)?);
        }
        Ok(out)
    }

    fn execute_single_remote(&mut self, plan: TransactionPlan) -> Result<ChangeSet, EditorError> {
        let sel_before = self.state.selection.clone();
        let next_rev = self.state.revision.saturating_add(1);
        let outcome = TransactionExecutor::execute(
            &mut self.state.doc,
            &self.state.registry,
            &mut self.id_gen,
            next_rev,
            &plan,
        )?;
        self.state.revision = next_rev;

        let new_sel = outcome.position_map.map_selection(
            &self.state.selection,
            &self.state.doc,
            &self.state.registry,
        );
        let selection_changed = self.state.selection != new_sel;
        self.state.selection = new_sel;

        let dec_before = self.state.decorations.clone();
        self.state
            .decorations
            .map_through(&outcome.position_map, &self.state.doc);
        let decorations_changed = self.state.decorations != dec_before;
        self.anchors
            .map_through(&outcome.position_map, &self.state.doc);

        let next_marks = sync_stored_marks_for_selection(&self.state.selection, &self.state.doc);
        let active_marks_changed = self.state.stored_marks != next_marks;
        self.state.stored_marks = next_marks;

        let history_before_undo = self.state.history.undo_len();
        let history_before_redo = self.state.history.redo_len();
        let dropped_hist = rebase_history_stack(
            &mut self.state.history,
            &outcome.position_map,
            &self.state.doc,
            &self.state.registry,
        );
        let dropped_pending = self.rebase_pending_commits(&outcome.position_map);
        let total_dropped = dropped_hist + dropped_pending;
        if total_dropped > 0 {
            self.telemetry.emit(&TelemetryEvent::PendingDropped {
                count: total_dropped,
            });
        }

        let mut cs = outcome.change_set;
        cs.origin = TransactionOrigin::Remote;
        cs.selection_changed = selection_changed;
        cs.active_marks_changed = active_marks_changed;
        cs.history_changed = self.state.history.undo_len() != history_before_undo
            || self.state.history.redo_len() != history_before_redo
            || dropped_hist > 0;

        self.record_commit_side_effects(
            &cs,
            false,
            decorations_changed,
            outcome
                .executed_ops
                .iter()
                .map(|e| e.forward.clone())
                .collect(),
            outcome
                .executed_ops
                .iter()
                .rev()
                .map(|e| e.inverse.clone())
                .collect(),
            sel_before,
            false,
        );
        self.notify(&cs);
        Ok(cs)
    }

    fn rebase_pending_commits(&mut self, map: &ravz_doc::kernel::PositionMap) -> usize {
        let mut dropped = 0usize;
        self.pending_commits.retain_mut(|pc| {
            let mut next_invs = Vec::with_capacity(pc.inverse_ops.len());
            for op in pc.inverse_ops.drain(..) {
                if let Some(rebased) = rebase_operation(op, map, &self.state.doc) {
                    next_invs.push(rebased);
                } else {
                    dropped += 1;
                }
            }
            pc.inverse_ops = next_invs;
            !pc.inverse_ops.is_empty()
        });
        dropped
    }

    /// Returns the most recently allocated transaction identifier (`tx_id`).
    #[must_use]
    pub const fn last_tx_id(&self) -> u64 {
        self.next_tx_id.saturating_sub(1)
    }

    /// Acknowledges committed `tx_ids`, removing them from the pending revert set.
    pub fn acknowledge_pending(&mut self, tx_ids: &[u64]) {
        self.pending_commits
            .retain(|pc| !tx_ids.contains(&pc.tx_id));
    }

    /// Reverts named pending local transactions in reverse commit order (`Section 16.3`), skipping
    /// any whose inverse operations were invalidated by intervening changes.
    pub fn revert_pending(&mut self, tx_ids: &[u64]) -> RevertReport {
        let mut report = RevertReport::default();
        let indices: Vec<usize> = self
            .pending_commits
            .iter()
            .enumerate()
            .filter(|(_, pc)| tx_ids.contains(&pc.tx_id))
            .map(|(i, _)| i)
            .rev()
            .collect();

        for idx in indices {
            let pc = self.pending_commits.remove(idx);
            if pc.inverse_ops.is_empty() {
                report.skipped_tx_ids.push((pc.tx_id, "empty inverse"));
                continue;
            }
            let plan = TransactionPlan::new(pc.inverse_ops)
                .with_origin(TransactionOrigin::Api)
                .with_history(false);
            match self.execute_raw_plan_without_history(&plan) {
                Ok(cs) => {
                    self.change_log.record(cs.clone(), false, false);
                    self.notify(&cs);
                    report.reverted_tx_ids.push(pc.tx_id);
                }
                Err(_) => {
                    report
                        .skipped_tx_ids
                        .push((pc.tx_id, "inverse no longer applicable"));
                }
            }
        }
        report
    }

    pub(super) fn set_selection_preserving_goal(
        &mut self,
        selection: Selection,
    ) -> Result<ChangeSet, EditorError> {
        validate_selection(&selection, &self.state.doc, &self.state.registry)?;
        let selection_changed = self.state.selection != selection;
        let next_marks = sync_stored_marks_for_selection(&selection, &self.state.doc);
        let marks_changed = self.state.stored_marks != next_marks;
        self.state.selection = selection;
        self.state.stored_marks = next_marks;
        let mut cs = ChangeSet {
            revision: self.state.revision,
            kind: ravz_doc::kernel::TransactionKind::StateOnly,
            origin: TransactionOrigin::Selection,
            selection_changed,
            active_marks_changed: marks_changed,
            ..ChangeSet::default()
        };
        if cs.selection_changed || cs.active_marks_changed {
            self.state.revision = self.state.revision.saturating_add(1);
            cs.revision = self.state.revision;
            self.change_log.record(cs.clone(), false, false);
            self.notify(&cs);
        }
        Ok(cs)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record_commit_side_effects(
        &mut self,
        cs: &ChangeSet,
        mode_changed: bool,
        decorations_changed: bool,
        forward_ops: Vec<Operation>,
        inverse_ops: Vec<Operation>,
        selection_before: Selection,
        track_pending: bool,
    ) {
        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.change_log
            .record(cs.clone(), mode_changed, decorations_changed);

        if track_pending && !inverse_ops.is_empty() && self.state.config.max_pending_commits > 0 {
            if self.pending_commits.len() >= self.state.config.max_pending_commits {
                self.pending_commits.remove(0);
            }
            self.pending_commits.push(PendingCommit {
                tx_id,
                revision: cs.revision,
                inverse_ops: inverse_ops.clone(),
            });
        }

        if let Some(sink) = self.commit_sink.as_mut() {
            let entry = CommitEntry {
                revision: cs.revision,
                tx_id,
                origin: cs.origin,
                forward_ops,
                inverse_ops,
                change_set: cs.clone(),
                selection_before,
                selection_after: self.state.selection.clone(),
                timestamp_ms: self.clock.now_millis(),
            };
            if let Err(code) = sink.on_commit(&entry) {
                self.telemetry
                    .emit(&TelemetryEvent::CommitSinkError { code });
            }
        }
    }
}

fn plan_touches_block(plan: &TransactionPlan, target: ravz_doc::BlockId) -> bool {
    plan.ops.iter().any(|op| match op {
        Operation::InsertText { block_id, .. }
        | Operation::InsertRichSlice { block_id, .. }
        | Operation::DeleteText { block_id, .. }
        | Operation::ReplaceRichRange { block_id, .. }
        | Operation::ApplyMark { block_id, .. }
        | Operation::RemoveMark { block_id, .. }
        | Operation::InsertInlineNode { block_id, .. }
        | Operation::SplitBlock { block_id, .. } => *block_id == target,
        Operation::DeleteBlock { id, .. }
        | Operation::MoveBlock { id, .. }
        | Operation::SetBlockPlacement { id, .. }
        | Operation::ChangeBlockType { id, .. }
        | Operation::UpdateProperties { id, .. }
        | Operation::ReplaceProperties { id, .. } => *id == target,
        Operation::MergeBlocks {
            target_id,
            source_id,
        } => *target_id == target || *source_id == target,
        Operation::RestoreBlockState { block, .. }
        | Operation::InsertPositionedBlock { block, .. } => block.id == target,
        _ => false,
    })
}
