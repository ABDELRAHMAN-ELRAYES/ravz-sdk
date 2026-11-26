use crate::history::Clock;
use crate::plugins::MAX_NORMALIZE_PASSES;
use ravz_doc::kernel::{ChangeSet, TransactionExecutor, TransactionPlan};
use ravz_doc::IdGenerator;

use crate::commands::policies::{sync_stored_marks_for_selection, PlannedAction};
use crate::commands::Command;
use crate::error::EditorError;
use crate::selection::validate_selection;

use super::EditorEngine;

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    /// Dispatches a high-level [`Command`] atomically (`Stage 2 §4`).
    pub fn dispatch_command(&mut self, cmd: Command) -> Result<ChangeSet, EditorError> {
        if self.state.is_read_only() && cmd.is_mutating() {
            return Err(EditorError::ReadOnly);
        }

        let target_hint = cmd.target_block_hint(&self.state.selection);
        let comp_cleared = self.guard_or_cancel_composition(target_hint)?;

        let planned = cmd.plan(&self.state, &mut self.id_gen)?;

        let mut cs = match planned {
            PlannedAction::Transaction(plan) => self.commit_plan(plan)?,
            PlannedAction::StateOnly {
                selection,
                stored_marks,
            } => {
                let mut cs = ChangeSet {
                    revision: self.state.revision,
                    ..ChangeSet::default()
                };
                if let Some(sel) = selection {
                    if self.state.selection != sel {
                        self.state.selection = sel;
                        cs.selection_changed = true;
                        let synced =
                            sync_stored_marks_for_selection(&self.state.selection, &self.state.doc);
                        if self.state.stored_marks != synced {
                            self.state.stored_marks = synced;
                            cs.active_marks_changed = true;
                        }
                    }
                }
                if let Some(marks) = stored_marks {
                    if self.state.stored_marks != marks {
                        self.state.stored_marks = marks;
                        cs.active_marks_changed = true;
                    }
                }
                cs
            }
            PlannedAction::Undo => return self.undo(),
            PlannedAction::Redo => return self.redo(),
        };

        if comp_cleared && self.state.composition.is_some() {
            self.state.composition = None;
            cs.composition_changed = true;
        }
        self.notify(&cs);
        Ok(cs)
    }

    /// Undoes the top grouped entry on [`crate::history::HistoryStack`], restoring `selection_before` (`HIS-002`).
    pub fn undo(&mut self) -> Result<ChangeSet, EditorError> {
        if self.state.is_read_only() {
            return Err(EditorError::ReadOnly);
        }
        let target_hint = self
            .state
            .history
            .top_undo()
            .and_then(|e| e.block_scope)
            .or_else(|| {
                self.state
                    .selection
                    .focus_text_position()
                    .map(|p| p.block_id)
            });
        let comp_cleared = self.guard_or_cancel_composition(target_hint)?;

        let entry = self.state.history.pop_undo()?;
        let plan = TransactionPlan::new(entry.inverse_ops.clone())
            .with_selection(entry.selection_before.clone())
            .with_history(false);

        match self.execute_raw_plan_without_history(&plan) {
            Ok(mut cs) => {
                self.state.history.push_redo(entry);
                cs.kind = ravz_doc::kernel::TransactionKind::Undo;
                cs.origin = ravz_doc::kernel::TransactionOrigin::History;
                cs.history_changed = true;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            Err(err) => {
                self.state.history.push_undo_restored(entry);
                Err(err)
            }
        }
    }

    /// Redoes the top entry on [`crate::history::HistoryStack`], restoring `selection_after` (`HIS-002`).
    pub fn redo(&mut self) -> Result<ChangeSet, EditorError> {
        if self.state.is_read_only() {
            return Err(EditorError::ReadOnly);
        }
        let comp_cleared = self.guard_or_cancel_composition(None)?;

        let entry = self.state.history.pop_redo()?;
        let plan = TransactionPlan::new(entry.forward_ops.clone())
            .with_selection(entry.selection_after.clone())
            .with_history(false);

        match self.execute_raw_plan_without_history(&plan) {
            Ok(mut cs) => {
                self.state.history.push_undo_restored(entry);
                cs.kind = ravz_doc::kernel::TransactionKind::Redo;
                cs.origin = ravz_doc::kernel::TransactionOrigin::History;
                cs.history_changed = true;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            Err(err) => {
                self.state.history.push_redo(entry);
                Err(err)
            }
        }
    }

    pub(super) fn apply_planned_no_notify(
        &mut self,
        planned: PlannedAction,
    ) -> Result<ChangeSet, EditorError> {
        match planned {
            PlannedAction::Transaction(plan) => self.commit_plan(plan),
            PlannedAction::StateOnly {
                selection,
                stored_marks,
            } => {
                let mut cs = ChangeSet {
                    revision: self.state.revision,
                    ..ChangeSet::default()
                };
                if let Some(sel) = selection {
                    if self.state.selection != sel {
                        self.state.selection = sel;
                        cs.selection_changed = true;
                        let synced =
                            sync_stored_marks_for_selection(&self.state.selection, &self.state.doc);
                        if self.state.stored_marks != synced {
                            self.state.stored_marks = synced;
                            cs.active_marks_changed = true;
                        }
                    }
                }
                if let Some(marks) = stored_marks {
                    if self.state.stored_marks != marks {
                        self.state.stored_marks = marks;
                        cs.active_marks_changed = true;
                    }
                }
                Ok(cs)
            }
            PlannedAction::Undo => {
                let entry = self.state.history.pop_undo()?;
                let plan = TransactionPlan::new(entry.inverse_ops.clone())
                    .with_selection(entry.selection_before.clone())
                    .with_history(false);
                match self.execute_raw_plan_without_history(&plan) {
                    Ok(mut cs) => {
                        self.state.history.push_redo(entry);
                        cs.history_changed = true;
                        Ok(cs)
                    }
                    Err(err) => {
                        self.state.history.push_undo_restored(entry);
                        Err(err)
                    }
                }
            }
            PlannedAction::Redo => {
                let entry = self.state.history.pop_redo()?;
                let plan = TransactionPlan::new(entry.forward_ops.clone())
                    .with_selection(entry.selection_after.clone())
                    .with_history(false);
                match self.execute_raw_plan_without_history(&plan) {
                    Ok(mut cs) => {
                        self.state.history.push_undo_restored(entry);
                        cs.history_changed = true;
                        Ok(cs)
                    }
                    Err(err) => {
                        self.state.history.push_redo(entry);
                        Err(err)
                    }
                }
            }
        }
    }

    pub(super) fn commit_plan(&mut self, plan: TransactionPlan) -> Result<ChangeSet, EditorError> {
        let sel_before = self.state.selection.clone();
        let next_rev = self.state.revision.saturating_add(1);
        let outcome = TransactionExecutor::execute_with_normalizer(
            &mut self.state.doc,
            &self.state.registry,
            &mut self.id_gen,
            next_rev,
            &plan,
            MAX_NORMALIZE_PASSES,
            |doc, touched| self.state.extensions.collect_normalizations(doc, touched),
        )?;

        self.state.revision = next_rev;

        let new_sel = match &plan.selection_after {
            Some(explicit) => {
                if validate_selection(explicit, &self.state.doc, &self.state.registry).is_ok() {
                    explicit.clone()
                } else {
                    outcome.position_map.map_selection(
                        &self.state.selection,
                        &self.state.doc,
                        &self.state.registry,
                    )
                }
            }
            None => outcome.position_map.map_selection(
                &self.state.selection,
                &self.state.doc,
                &self.state.registry,
            ),
        };

        let selection_changed = self.state.selection != new_sel;
        self.state.selection = new_sel;
        self.goal_column = None;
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

        let fwd_ops: Vec<ravz_doc::kernel::Operation> = outcome
            .executed_ops
            .iter()
            .map(|e| e.forward.clone())
            .collect();
        let inv_ops: Vec<ravz_doc::kernel::Operation> = outcome
            .executed_ops
            .iter()
            .rev()
            .map(|e| e.inverse.clone())
            .collect();

        let mut history_changed = false;
        if plan.add_to_history {
            let now_ms = self.clock.now_millis();
            let before_groups = self.state.history.undo_len();
            self.state.history.record_commit(
                now_ms,
                outcome.executed_ops,
                sel_before.clone(),
                self.state.selection.clone(),
                plan.coalesce_hint,
                plan.force_new_history_group,
            );
            let after_groups = self.state.history.undo_len();
            if before_groups >= self.state.history.config().max_depth
                && after_groups <= before_groups
            {
                self.telemetry
                    .emit(&crate::state::ports::TelemetryEvent::HistoryTrimmed {
                        dropped_groups: 1,
                    });
            }
            history_changed = true;
        }

        let mut cs = outcome.change_set;
        cs.selection_changed = selection_changed;
        cs.active_marks_changed = active_marks_changed;
        cs.history_changed = history_changed;

        self.record_commit_side_effects(
            &cs,
            false,
            decorations_changed,
            fwd_ops,
            inv_ops,
            sel_before,
            true,
        );
        Ok(cs)
    }

    pub(super) fn execute_raw_plan_without_history(
        &mut self,
        plan: &TransactionPlan,
    ) -> Result<ChangeSet, EditorError> {
        let next_rev = self.state.revision.saturating_add(1);
        let outcome = TransactionExecutor::execute(
            &mut self.state.doc,
            &self.state.registry,
            &mut self.id_gen,
            next_rev,
            plan,
        )?;
        self.state.revision = next_rev;

        let new_sel = match &plan.selection_after {
            Some(explicit) => {
                if validate_selection(explicit, &self.state.doc, &self.state.registry).is_ok() {
                    explicit.clone()
                } else {
                    outcome.position_map.map_selection(
                        &self.state.selection,
                        &self.state.doc,
                        &self.state.registry,
                    )
                }
            }
            None => outcome.position_map.map_selection(
                &self.state.selection,
                &self.state.doc,
                &self.state.registry,
            ),
        };
        let selection_changed = self.state.selection != new_sel;
        self.state.selection = new_sel;
        self.goal_column = None;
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

        let mut cs = outcome.change_set;
        cs.selection_changed = selection_changed;
        cs.active_marks_changed = active_marks_changed;
        self.change_log
            .record(cs.clone(), false, decorations_changed);
        Ok(cs)
    }
}
