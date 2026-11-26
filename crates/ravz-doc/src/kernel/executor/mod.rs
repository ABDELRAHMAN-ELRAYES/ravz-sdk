//! Localized journaled atomic transaction executor (`O(ops_in_tx)` per transaction).

mod block_ops;
mod mirror;
mod text_ops;

use crate::{BlockId, BlockRegistry, Document, IdGenerator};

use crate::kernel::changeset::{ChangeSet, ChangeSetBuilder};
use crate::kernel::error::TransactionError;
use crate::kernel::journal::RollbackJournal;
use crate::kernel::mapping::PositionMap;
use crate::ops::operation::{ExecutedOp, Operation, TransactionPlan, MAX_OPS_PER_TX};

/// Result of an atomically executed and validated transaction (`TX-001`, `TX-002`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TransactionOutcome {
    pub executed_ops: Vec<ExecutedOp>,
    pub position_map: PositionMap,
    pub change_set: ChangeSet,
    pub touched_blocks: Vec<BlockId>,
}

/// Localized journaled transaction executor (`O(ops_in_tx)` per transaction).
#[derive(Default, Debug)]
pub struct TransactionExecutor;

impl TransactionExecutor {
    /// Executes `plan` atomically without extension normalizers.
    pub fn execute(
        doc: &mut Document,
        registry: &BlockRegistry,
        id_gen: &mut dyn IdGenerator,
        next_revision: u64,
        plan: &TransactionPlan,
    ) -> Result<TransactionOutcome, TransactionError> {
        Self::execute_with_normalizer(doc, registry, id_gen, next_revision, plan, 0, |_, _| {
            Vec::new()
        })
    }

    /// Executes `plan`, runs targeted `O(touched)` invariant verification, and invokes bounded
    /// extension normalization passes (`max_normalize_passes`) under the same [`RollbackJournal`].
    pub fn execute_with_normalizer<F>(
        doc: &mut Document,
        registry: &BlockRegistry,
        id_gen: &mut dyn IdGenerator,
        next_revision: u64,
        plan: &TransactionPlan,
        max_normalize_passes: usize,
        mut normalizer_fn: F,
    ) -> Result<TransactionOutcome, TransactionError>
    where
        F: FnMut(&Document, &[BlockId]) -> Vec<Operation>,
    {
        if plan.ops.is_empty() {
            return Err(TransactionError::EmptyPlan);
        }
        if plan.ops.len() > MAX_OPS_PER_TX {
            return Err(TransactionError::LimitExceeded {
                limit_name: "MAX_OPS_PER_TX",
                limit: MAX_OPS_PER_TX,
            });
        }

        let mut journal = RollbackJournal::new();
        let mut executed_ops = Vec::with_capacity(plan.ops.len());
        let mut pos_map = PositionMap::new();
        let mut cs_builder = ChangeSetBuilder::new();
        let mut total_ops = 0usize;

        for op in &plan.ops {
            total_ops += 1;
            if total_ops > MAX_OPS_PER_TX {
                journal.rollback(doc);
                return Err(TransactionError::LimitExceeded {
                    limit_name: "MAX_OPS_PER_TX",
                    limit: MAX_OPS_PER_TX,
                });
            }
            if let Err(err) = apply_one(
                doc,
                registry,
                id_gen,
                op,
                &mut journal,
                &mut executed_ops,
                &mut pos_map,
                &mut cs_builder,
            ) {
                journal.rollback(doc);
                return Err(err);
            }
        }

        // Targeted invariant verification after primary operations.
        let mut pass_touched = cs_builder.touched_blocks();
        let touched_parents = cs_builder.touched_parents();
        if let Err(err) = doc.validate_targeted(&pass_touched, &touched_parents, registry) {
            journal.rollback(doc);
            return Err(TransactionError::Document(err));
        }

        // Bounded extension normalization passes (EXT-001).
        if max_normalize_passes > 0 {
            let mut passes_done = 0usize;
            while !pass_touched.is_empty() {
                let extra_ops = normalizer_fn(doc, &pass_touched);
                if extra_ops.is_empty() {
                    break;
                }
                if passes_done >= max_normalize_passes {
                    journal.rollback(doc);
                    return Err(TransactionError::NormalizeLoopExceeded {
                        max_passes: max_normalize_passes,
                    });
                }
                passes_done += 1;

                let mut pass_cs = ChangeSetBuilder::new();
                for op in &extra_ops {
                    total_ops += 1;
                    if total_ops > MAX_OPS_PER_TX {
                        journal.rollback(doc);
                        return Err(TransactionError::LimitExceeded {
                            limit_name: "MAX_OPS_PER_TX",
                            limit: MAX_OPS_PER_TX,
                        });
                    }
                    if let Err(err) = apply_one(
                        doc,
                        registry,
                        id_gen,
                        op,
                        &mut journal,
                        &mut executed_ops,
                        &mut pos_map,
                        &mut pass_cs,
                    ) {
                        journal.rollback(doc);
                        return Err(err);
                    }
                    if let Err(err) =
                        mirror::apply_one_to_builder_mirror(op, &mut cs_builder, &executed_ops)
                    {
                        journal.rollback(doc);
                        return Err(err);
                    }
                }
                pass_touched = pass_cs.touched_blocks();
                let pass_parents = pass_cs.touched_parents();
                if let Err(err) = doc.validate_targeted(&pass_touched, &pass_parents, registry) {
                    journal.rollback(doc);
                    return Err(TransactionError::Document(err));
                }
                for p in pass_parents {
                    cs_builder.record_parent(p);
                }
            }

            // Ensure if pass `max_normalize_passes` produced changes and pass `max_normalize_passes + 1`
            // STILL wants to emit ops, we detect and abort cleanly!
            if passes_done == max_normalize_passes && !pass_touched.is_empty() {
                let overflow_ops = normalizer_fn(doc, &pass_touched);
                if !overflow_ops.is_empty() {
                    journal.rollback(doc);
                    return Err(TransactionError::NormalizeLoopExceeded {
                        max_passes: max_normalize_passes,
                    });
                }
            }
        }

        let touched_blocks = cs_builder.touched_blocks();
        let mut change_set = cs_builder.finish(next_revision, false, false, false, false);
        change_set.kind = plan.kind;
        change_set.origin = plan.origin;
        Ok(TransactionOutcome {
            executed_ops,
            position_map: pos_map,
            change_set,
            touched_blocks,
        })
    }

    /// Executes `plan` with a deterministic fault-injection hook invoked after each step.
    ///
    /// If `fault_hook(step_idx, op)` panics (or returns `true` to trigger a simulated fault),
    /// the unwind is caught, [`RollbackJournal`] restores `doc` bit-for-bit, and
    /// `Err(TransactionError::AtomicRollback)` is returned.
    pub fn execute_with_fault_injection<H>(
        doc: &mut Document,
        registry: &BlockRegistry,
        id_gen: &mut dyn IdGenerator,
        next_revision: u64,
        plan: &TransactionPlan,
        mut fault_hook: H,
    ) -> Result<TransactionOutcome, TransactionError>
    where
        H: FnMut(usize, &Operation),
    {
        if plan.ops.is_empty() {
            return Err(TransactionError::EmptyPlan);
        }
        if plan.ops.len() > MAX_OPS_PER_TX {
            return Err(TransactionError::LimitExceeded {
                limit_name: "MAX_OPS_PER_TX",
                limit: MAX_OPS_PER_TX,
            });
        }

        let mut journal = RollbackJournal::new();
        let run_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut executed_ops = Vec::with_capacity(plan.ops.len());
            let mut pos_map = PositionMap::new();
            let mut cs_builder = ChangeSetBuilder::new();

            for (idx, op) in plan.ops.iter().enumerate() {
                apply_one(
                    doc,
                    registry,
                    id_gen,
                    op,
                    &mut journal,
                    &mut executed_ops,
                    &mut pos_map,
                    &mut cs_builder,
                )?;
                fault_hook(idx, op);
            }

            let touched_blocks = cs_builder.touched_blocks();
            let touched_parents = cs_builder.touched_parents();
            doc.validate_targeted(&touched_blocks, &touched_parents, registry)
                .map_err(TransactionError::Document)?;

            let mut change_set = cs_builder.finish(next_revision, false, false, false, false);
            change_set.kind = plan.kind;
            change_set.origin = plan.origin;
            Ok(TransactionOutcome {
                executed_ops,
                position_map: pos_map,
                change_set,
                touched_blocks,
            })
        }));

        match run_res {
            Ok(Ok(outcome)) => Ok(outcome),
            Ok(Err(err)) => {
                journal.rollback(doc);
                Err(err)
            }
            Err(_) => {
                journal.rollback(doc);
                Err(TransactionError::AtomicRollback {
                    reason: "mid-transaction panic caught and rolled back atomically".to_owned(),
                })
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_one(
    doc: &mut Document,
    registry: &BlockRegistry,
    id_gen: &mut dyn IdGenerator,
    op: &Operation,
    journal: &mut RollbackJournal,
    executed_ops: &mut Vec<ExecutedOp>,
    pos_map: &mut PositionMap,
    cs_builder: &mut ChangeSetBuilder,
) -> Result<(), TransactionError> {
    match op {
        Operation::InsertBlock { .. }
        | Operation::InsertPositionedBlock { .. }
        | Operation::RestoreSubtree { .. }
        | Operation::DeleteBlock { .. }
        | Operation::MoveBlock { .. }
        | Operation::SetBlockPlacement { .. }
        | Operation::SplitBlock { .. }
        | Operation::MergeBlocks { .. }
        | Operation::ChangeBlockType { .. }
        | Operation::RestoreBlockState { .. }
        | Operation::UpdateProperties { .. }
        | Operation::ReplaceProperties { .. }
        | Operation::UpdateDocumentMetadata { .. }
        | Operation::ReplaceDocumentMetadata { .. } => block_ops::apply_block_op(
            doc,
            registry,
            id_gen,
            op,
            journal,
            executed_ops,
            pos_map,
            cs_builder,
        ),
        Operation::InsertText { .. }
        | Operation::InsertRichSlice { .. }
        | Operation::DeleteText { .. }
        | Operation::ReplaceRichRange { .. }
        | Operation::ApplyMark { .. }
        | Operation::RemoveMark { .. }
        | Operation::InsertInlineNode { .. } => text_ops::apply_text_op(
            doc,
            registry,
            op,
            journal,
            executed_ops,
            pos_map,
            cs_builder,
        ),
    }
}
