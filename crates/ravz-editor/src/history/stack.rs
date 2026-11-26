use std::collections::VecDeque;

use ravz_doc::kernel::{CoalesceHint, ExecutedOp, Operation, Selection, TextPosition};
use ravz_doc::BlockId;

use crate::history::entry::HistoryEntry;
use crate::history::error::HistoryError;

/// Default maximum undo entries retained in [`HistoryStack`] (`HIS-003`).
pub const MAX_HISTORY_DEPTH: usize = 200;

/// Default maximum tracked operation bytes across undo + redo stacks (`16 MiB`, `HIS-003`).
pub const DEFAULT_MAX_HISTORY_BYTES: usize = 16 * 1024 * 1024;

/// Default typing coalescing window in milliseconds (`HIS-001`).
pub const DEFAULT_GROUP_WINDOW_MS: u64 = 500;

/// Configuration bounds for [`HistoryStack`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HistoryConfig {
    pub max_depth: usize,
    pub max_bytes: usize,
    pub group_window_ms: u64,
}

impl Default for HistoryConfig {
    fn default() -> Self {
        Self {
            max_depth: MAX_HISTORY_DEPTH,
            max_bytes: DEFAULT_MAX_HISTORY_BYTES,
            group_window_ms: DEFAULT_GROUP_WINDOW_MS,
        }
    }
}

/// Transaction-based inverse-operation undo/redo stack (`HIS-001`..`HIS-003`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HistoryStack {
    config: HistoryConfig,
    undo: VecDeque<HistoryEntry>,
    redo: Vec<HistoryEntry>,
    next_group_id: u64,
    total_bytes: usize,
}

impl Default for HistoryStack {
    fn default() -> Self {
        Self::new(HistoryConfig::default())
    }
}

impl HistoryStack {
    #[must_use]
    pub const fn new(config: HistoryConfig) -> Self {
        Self {
            config,
            undo: VecDeque::new(),
            redo: Vec::new(),
            next_group_id: 1,
            total_bytes: 0,
        }
    }

    #[must_use]
    pub const fn config(&self) -> HistoryConfig {
        self.config
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    #[must_use]
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    #[must_use]
    pub const fn tracked_bytes(&self) -> usize {
        self.total_bytes
    }

    #[must_use]
    pub fn top_undo(&self) -> Option<&HistoryEntry> {
        self.undo.back()
    }

    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.total_bytes = 0;
    }

    /// Records a committed transaction, coalescing contiguous typing/deletion within
    /// `config.group_window_ms`, clearing the redo stack, and enforcing depth/byte ceilings.
    pub fn record_commit(
        &mut self,
        now_ms: u64,
        executed_ops: Vec<ExecutedOp>,
        selection_before: Selection,
        selection_after: Selection,
        coalesce_hint: CoalesceHint,
        force_new_group: bool,
    ) {
        if executed_ops.is_empty() {
            return;
        }

        // Any new history-tracked edit clears the redo stack.
        for discarded in self.redo.drain(..) {
            self.total_bytes = self.total_bytes.saturating_sub(discarded.approx_bytes);
        }

        let new_forwards: Vec<Operation> = executed_ops.iter().map(|e| e.forward.clone()).collect();
        let new_inverses: Vec<Operation> = executed_ops
            .iter()
            .rev()
            .map(|e| e.inverse.clone())
            .collect();
        let delta_bytes = HistoryEntry::compute_bytes(
            &new_forwards,
            &new_inverses,
            &selection_before,
            &selection_after,
        );

        let block_scope = hint_block_scope(coalesce_hint);

        if !force_new_group {
            if let Some(top) = self.undo.back_mut() {
                if can_coalesce(
                    top,
                    now_ms,
                    self.config.group_window_ms,
                    coalesce_hint,
                    &selection_before,
                    delta_bytes,
                    self.config.max_bytes,
                    self.total_bytes,
                ) {
                    let old_sel_bytes = top.selection_after.approx_bytes();
                    top.forward_ops.extend(new_forwards);
                    let mut merged_invs = new_inverses;
                    merged_invs.extend(std::mem::take(&mut top.inverse_ops));
                    top.inverse_ops = merged_invs;
                    top.last_timestamp_ms = now_ms;
                    top.coalesce_hint = coalesce_hint;
                    top.selection_after = selection_after;
                    let new_total_entry = HistoryEntry::compute_bytes(
                        &top.forward_ops,
                        &top.inverse_ops,
                        &top.selection_before,
                        &top.selection_after,
                    );
                    let _ = old_sel_bytes;
                    let diff = new_total_entry.saturating_sub(top.approx_bytes);
                    top.approx_bytes = new_total_entry;
                    self.total_bytes = self.total_bytes.saturating_add(diff);
                    self.evict_excess();
                    return;
                }
            }
        }

        let group_id = self.next_group_id;
        self.next_group_id = self.next_group_id.saturating_add(1);

        let entry = HistoryEntry {
            group_id,
            created_at_ms: now_ms,
            last_timestamp_ms: now_ms,
            block_scope,
            coalesce_hint,
            forward_ops: new_forwards,
            inverse_ops: new_inverses,
            selection_before,
            selection_after,
            approx_bytes: delta_bytes,
        };

        self.total_bytes = self.total_bytes.saturating_add(entry.approx_bytes);
        self.undo.push_back(entry);
        self.evict_excess();
    }

    pub fn pop_undo(&mut self) -> Result<HistoryEntry, HistoryError> {
        let entry = self.undo.pop_back().ok_or(HistoryError::NothingToUndo)?;
        self.total_bytes = self.total_bytes.saturating_sub(entry.approx_bytes);
        Ok(entry)
    }

    pub fn push_redo(&mut self, entry: HistoryEntry) {
        self.total_bytes = self.total_bytes.saturating_add(entry.approx_bytes);
        self.redo.push(entry);
        self.evict_excess();
    }

    pub fn pop_redo(&mut self) -> Result<HistoryEntry, HistoryError> {
        let entry = self.redo.pop().ok_or(HistoryError::NothingToRedo)?;
        self.total_bytes = self.total_bytes.saturating_sub(entry.approx_bytes);
        Ok(entry)
    }

    pub fn push_undo_restored(&mut self, entry: HistoryEntry) {
        self.total_bytes = self.total_bytes.saturating_add(entry.approx_bytes);
        self.undo.push_back(entry);
        self.evict_excess();
    }

    pub(crate) fn take_entries_for_rebase(&mut self) -> (Vec<HistoryEntry>, Vec<HistoryEntry>) {
        let u: Vec<HistoryEntry> = self.undo.drain(..).collect();
        let r = std::mem::take(&mut self.redo);
        self.total_bytes = 0;
        (u, r)
    }

    pub(crate) fn restore_rebased_entries(
        &mut self,
        undo_entries: Vec<HistoryEntry>,
        redo_entries: Vec<HistoryEntry>,
    ) {
        self.undo = undo_entries.into();
        self.redo = redo_entries;
        self.total_bytes = self
            .undo
            .iter()
            .chain(self.redo.iter())
            .map(|e| e.approx_bytes)
            .sum();
        self.evict_excess();
    }

    fn evict_excess(&mut self) {
        if self.config.max_depth == 0 {
            self.clear();
            return;
        }
        while self.undo.len() > self.config.max_depth {
            if let Some(old) = self.undo.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(old.approx_bytes);
            }
        }
        while self.total_bytes > self.config.max_bytes && self.undo.len() > 1 {
            if let Some(old) = self.undo.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(old.approx_bytes);
            }
        }
        while self.total_bytes > self.config.max_bytes && !self.redo.is_empty() {
            let old = self.redo.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(old.approx_bytes);
        }
    }
}

const fn hint_block_scope(hint: CoalesceHint) -> Option<BlockId> {
    match hint {
        CoalesceHint::None => None,
        CoalesceHint::Typing { block_id, .. } | CoalesceHint::DeletingBackward { block_id, .. } => {
            Some(block_id)
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn can_coalesce(
    top: &HistoryEntry,
    now_ms: u64,
    window_ms: u64,
    new_hint: CoalesceHint,
    selection_before: &Selection,
    added_bytes: usize,
    max_bytes: usize,
    current_total_bytes: usize,
) -> bool {
    if now_ms < top.last_timestamp_ms || now_ms - top.last_timestamp_ms > window_ms {
        return false;
    }
    if current_total_bytes.saturating_add(added_bytes) > max_bytes {
        return false;
    }
    match (top.coalesce_hint, new_hint) {
        (
            CoalesceHint::Typing {
                block_id: b1,
                end_offset: prev_end,
            },
            CoalesceHint::Typing { block_id: b2, .. },
        ) => b1 == b2 && *selection_before == Selection::Collapsed(TextPosition::new(b1, prev_end)),
        (
            CoalesceHint::DeletingBackward {
                block_id: b1,
                start_offset: prev_start,
            },
            CoalesceHint::DeletingBackward { block_id: b2, .. },
        ) => {
            b1 == b2 && *selection_before == Selection::Collapsed(TextPosition::new(b1, prev_start))
        }
        _ => false,
    }
}
