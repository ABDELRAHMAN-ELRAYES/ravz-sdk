use crate::history::Clock;
use ravz_doc::kernel::{ChangeSet, Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::InlineSegment;
use ravz_doc::{
    builtin, BlockId, BlockTypeId, IdGenerator, NewBlock, ParentId, PropertyMap, TextCapability,
};

use crate::commands::policies::{
    append_delete_range_ops, plan_delete_backward, plan_delete_forward, plan_insert_text,
};
use crate::commands::Command;
use crate::error::EditorError;
use crate::input::composition::{minimal_common_diff, CompositionState};
use crate::input::intents::InputIntent;
use crate::selection::{
    marks_at_position, ordered_range_endpoints, text_position_from_utf16, validate_selection,
    validate_text_position,
};

use super::EditorEngine;

impl<G: IdGenerator, C: Clock> EditorEngine<G, C> {
    /// Dispatches a platform-neutral [`InputIntent`] (IME composition, autocorrect, grapheme delete,
    /// paste slice, typing) atomically (`Stage 2 §10`).
    pub fn dispatch_intent(&mut self, intent: InputIntent) -> Result<ChangeSet, EditorError> {
        if self.state.is_read_only() {
            return Err(EditorError::ReadOnly);
        }

        match intent {
            InputIntent::InsertText { text } => {
                let comp_cleared = self.guard_or_cancel_composition(
                    self.state
                        .selection
                        .focus_text_position()
                        .map(|p| p.block_id),
                )?;
                let plan = plan_insert_text(&self.state, &text)?
                    .with_kind(ravz_doc::kernel::TransactionKind::TextInsert)
                    .with_origin(ravz_doc::kernel::TransactionOrigin::Input);
                let mut cs = self.commit_plan(plan)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);

                // Section 14.3: Evaluate InputRuleSet as its own separate history group so immediate
                // Backspace/Undo reverts only the autoformat conversion.
                if let Some(rule_plan) = self.input_rules.match_after_text_insert(&self.state) {
                    if let Ok(rule_cs) = self.commit_plan(rule_plan) {
                        self.notify(&rule_cs);
                        return Ok(rule_cs);
                    }
                }
                Ok(cs)
            }
            InputIntent::DeleteBackward { unit } => {
                let comp_cleared = self.guard_or_cancel_composition(
                    self.state
                        .selection
                        .focus_text_position()
                        .map(|p| p.block_id),
                )?;
                let mut planned = match &self.state.selection {
                    Selection::Block(ids) => {
                        crate::commands::policies::plan_delete_selected_blocks_with_id_gen(
                            &self.state,
                            ids,
                            &mut self.id_gen,
                        )?
                    }
                    _ => plan_delete_backward(&self.state, unit)?,
                };
                if let crate::commands::policies::PlannedAction::Transaction(ref mut p) = planned {
                    p.origin = ravz_doc::kernel::TransactionOrigin::Input;
                }
                let mut cs = self.apply_planned_no_notify(planned)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::DeleteForward { unit } => {
                let comp_cleared = self.guard_or_cancel_composition(
                    self.state
                        .selection
                        .focus_text_position()
                        .map(|p| p.block_id),
                )?;
                let mut planned = match &self.state.selection {
                    Selection::Block(ids) => {
                        crate::commands::policies::plan_delete_selected_blocks_with_id_gen(
                            &self.state,
                            ids,
                            &mut self.id_gen,
                        )?
                    }
                    _ => plan_delete_forward(&self.state, unit)?,
                };
                if let crate::commands::policies::PlannedAction::Transaction(ref mut p) = planned {
                    p.origin = ravz_doc::kernel::TransactionOrigin::Input;
                }
                let mut cs = self.apply_planned_no_notify(planned)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::InsertParagraph => self.dispatch_command(Command::SplitBlockAtSelection),
            InputIntent::InsertHardBreak => {
                let comp_cleared = self.guard_or_cancel_composition(
                    self.state
                        .selection
                        .focus_text_position()
                        .map(|p| p.block_id),
                )?;
                let plan = self.plan_insert_hard_break()?;
                let mut cs = self.commit_plan(plan)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::ReplaceRange {
                block_id,
                start_utf16,
                end_utf16,
                text,
            } => {
                let comp_cleared = self.guard_or_cancel_composition(Some(block_id))?;
                let plan =
                    self.plan_replace_range_utf16(block_id, start_utf16, end_utf16, &text)?;
                let mut cs = self.commit_plan(plan)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::StartComposition {
                block_id,
                offset_utf16,
            } => {
                let pos = text_position_from_utf16(
                    &self.state.doc,
                    block_id,
                    offset_utf16,
                    &self.state.registry,
                )?;
                validate_text_position(pos, &self.state.doc, &self.state.registry)?;

                let sel_changed = self.state.selection != Selection::Collapsed(pos);
                self.state.selection = Selection::Collapsed(pos);
                self.state.composition = Some(CompositionState {
                    block_id,
                    range_start: pos.offset,
                    initial_replaced_end: pos.offset,
                    composing_text: String::new(),
                    selection_utf16: 0,
                    active: true,
                });

                let cs = ChangeSet {
                    revision: self.state.revision,
                    selection_changed: sel_changed,
                    composition_changed: true,
                    ..ChangeSet::default()
                };
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::UpdateComposition {
                text,
                selection_utf16,
            } => {
                let Some(comp) = self.state.composition.as_mut().filter(|c| c.active) else {
                    return Err(EditorError::CompositionNotActive);
                };
                let max_u16: usize = text.chars().map(char::len_utf16).sum();
                if selection_utf16 > max_u16 {
                    return Err(EditorError::CompositionInvalidOffset {
                        offset: selection_utf16,
                    });
                }
                comp.composing_text = text;
                comp.selection_utf16 = selection_utf16;

                // CMP-001: Zero document mutations, zero history entries!
                let cs = ChangeSet {
                    revision: self.state.revision,
                    composition_changed: true,
                    ..ChangeSet::default()
                };
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::CommitComposition { final_text } => {
                let Some(comp) = self.state.composition.clone().filter(|c| c.active) else {
                    return Err(EditorError::CompositionNotActive);
                };
                let block = self.state.doc.block(comp.block_id).ok_or(
                    EditorError::InvalidSelectionBlock {
                        raw_id: comp.block_id.as_u128(),
                    },
                )?;
                let plain = block.content.to_plain_text();
                if comp.range_start > comp.initial_replaced_end
                    || comp.initial_replaced_end > plain.len()
                    || block
                        .content
                        .ensure_valid_boundary(comp.range_start)
                        .is_err()
                    || block
                        .content
                        .ensure_valid_boundary(comp.initial_replaced_end)
                        .is_err()
                {
                    return Err(EditorError::CompositionInvalidOffset {
                        offset: comp.range_start,
                    });
                }

                // CMP-002: Minimal common prefix/suffix diff -> ONE atomic transaction.
                let old_span = &plain[comp.range_start..comp.initial_replaced_end];
                let (d_start_rel, d_end_rel, insert_slice) =
                    minimal_common_diff(old_span, &final_text);
                let abs_start = comp.range_start + d_start_rel;
                let abs_end = comp.range_start + d_end_rel;

                let def = self.state.registry.get(&block.block_type).ok_or_else(|| {
                    EditorError::SelectionCapabilityInvalid {
                        type_id: block.block_type.as_str().to_owned(),
                    }
                })?;
                let marks = if def.text_capability == TextCapability::PlainText {
                    ravz_doc::richtext::MarkSet::new()
                } else {
                    self.state.stored_marks.clone()
                };

                let mut ops = Vec::new();
                if abs_end > abs_start {
                    ops.push(Operation::DeleteText {
                        block_id: comp.block_id,
                        start: abs_start,
                        end: abs_end,
                    });
                }
                if !insert_slice.is_empty() {
                    ops.push(Operation::InsertText {
                        block_id: comp.block_id,
                        offset: abs_start,
                        text: insert_slice.to_owned(),
                        marks,
                    });
                }

                let final_cursor =
                    TextPosition::new(comp.block_id, comp.range_start + final_text.len());
                let mut cs = if ops.is_empty() {
                    let sel_changed = self.state.selection != Selection::Collapsed(final_cursor);
                    self.state.selection = Selection::Collapsed(final_cursor);
                    ChangeSet {
                        revision: self.state.revision,
                        selection_changed: sel_changed,
                        ..ChangeSet::default()
                    }
                } else {
                    let plan = TransactionPlan::new(ops)
                        .with_selection(Selection::Collapsed(final_cursor))
                        .force_new_group();
                    self.commit_plan(plan)?
                };

                self.state.composition = None;
                cs.composition_changed = true;
                self.notify(&cs);
                let _ = self.flush_queued_remote_txs()?;
                Ok(cs)
            }
            InputIntent::CancelComposition => {
                if !self.state.has_active_composition() {
                    return Err(EditorError::CompositionNotActive);
                }
                self.state.composition = None;
                let cs = ChangeSet {
                    revision: self.state.revision,
                    composition_changed: true,
                    ..ChangeSet::default()
                };
                self.notify(&cs);
                let _ = self.flush_queued_remote_txs()?;
                Ok(cs)
            }
            InputIntent::PastePlainText { text } => {
                let comp_cleared = self.guard_or_cancel_composition(
                    self.state
                        .selection
                        .focus_text_position()
                        .map(|p| p.block_id),
                )?;
                let mut lines = text.split('\n').peekable();
                let first = lines.next().unwrap_or("");
                if lines.peek().is_none() {
                    if first.is_empty() {
                        return Ok(ChangeSet {
                            revision: self.state.revision,
                            ..ChangeSet::default()
                        });
                    }
                    let mut plan = plan_insert_text(&self.state, first)?;
                    plan.kind = ravz_doc::kernel::TransactionKind::Paste;
                    plan.origin = ravz_doc::kernel::TransactionOrigin::Clipboard;
                    plan.force_new_history_group = true;
                    let mut cs = self.commit_plan(plan)?;
                    if comp_cleared && self.state.composition.is_some() {
                        self.state.composition = None;
                        cs.composition_changed = true;
                    }
                    self.notify(&cs);
                    return Ok(cs);
                }

                // Multi-line plain text paste: insert first line, then split/insert subsequent lines.
                let mut ops = Vec::new();
                let mut cursor = match &self.state.selection {
                    Selection::Collapsed(p) => *p,
                    Selection::TextRange { anchor, focus, .. } => {
                        let (s, e) = ordered_range_endpoints(*anchor, *focus, &self.state.doc)?;
                        append_delete_range_ops(
                            s,
                            e,
                            &self.state.doc,
                            &self.state.registry,
                            &mut ops,
                        )?
                    }
                    _ => {
                        return Err(EditorError::CannotExecute {
                            command: "PastePlainText",
                            reason: "requires a text selection",
                        });
                    }
                };
                if !first.is_empty() {
                    ops.push(Operation::InsertText {
                        block_id: cursor.block_id,
                        offset: cursor.offset,
                        text: first.to_owned(),
                        marks: self.state.stored_marks.clone(),
                    });
                    cursor.offset += first.len();
                }

                let mut prev_block_id = cursor.block_id;
                let mut split_tail_done = false;
                let mut tail_slice_len = 0usize;

                for line in lines {
                    let new_id = self.id_gen.next_block_id();
                    if !split_tail_done {
                        ops.push(Operation::SplitBlock {
                            block_id: prev_block_id,
                            offset: cursor.offset,
                            new_block_id: new_id,
                            new_block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                            new_properties: Some(PropertyMap::new()),
                            unretire_if_deleted: false,
                        });
                        split_tail_done = true;
                    } else {
                        let parent = self
                            .state
                            .doc
                            .block(cursor.block_id)
                            .map_or(ParentId::Root, |b| b.parent_id);
                        ops.push(Operation::InsertBlock {
                            parent,
                            after_sibling: Some(prev_block_id),
                            block: NewBlock::paragraph(""),
                        });
                    }
                    if !line.is_empty() {
                        ops.push(Operation::InsertText {
                            block_id: new_id,
                            offset: 0,
                            text: line.to_owned(),
                            marks: self.state.stored_marks.clone(),
                        });
                    }
                    prev_block_id = new_id;
                    tail_slice_len = line.len();
                }

                let plan = TransactionPlan::new(ops)
                    .with_kind(ravz_doc::kernel::TransactionKind::Paste)
                    .with_origin(ravz_doc::kernel::TransactionOrigin::Clipboard)
                    .with_selection(Selection::Collapsed(TextPosition::new(
                        prev_block_id,
                        tail_slice_len,
                    )))
                    .force_new_group();
                let mut cs = self.commit_plan(plan)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
            InputIntent::PasteSlice { slice } => {
                let comp_cleared = self.guard_or_cancel_composition(
                    self.state
                        .selection
                        .focus_text_position()
                        .map(|p| p.block_id),
                )?;
                let plan = slice.plan_paste(
                    &self.state.doc,
                    &self.state.selection,
                    &self.state.registry,
                    &mut self.id_gen,
                )?;
                let mut cs = self.commit_plan(plan)?;
                if comp_cleared && self.state.composition.is_some() {
                    self.state.composition = None;
                    cs.composition_changed = true;
                }
                self.notify(&cs);
                Ok(cs)
            }
        }
    }

    fn plan_insert_hard_break(&self) -> Result<TransactionPlan, EditorError> {
        validate_selection(&self.state.selection, &self.state.doc, &self.state.registry)?;
        match &self.state.selection {
            Selection::Collapsed(pos) => {
                let new_off = pos.offset + ravz_doc::richtext::HARD_BREAK_UTF8_LEN;
                Ok(TransactionPlan::new(vec![Operation::InsertInlineNode {
                    block_id: pos.block_id,
                    offset: pos.offset,
                    segment: InlineSegment::HardBreak,
                }])
                .with_selection(Selection::Collapsed(TextPosition::new(
                    pos.block_id,
                    new_off,
                )))
                .force_new_group())
            }
            Selection::TextRange { anchor, focus, .. } => {
                let (s, e) = ordered_range_endpoints(*anchor, *focus, &self.state.doc)?;
                let mut ops = Vec::new();
                let cur =
                    append_delete_range_ops(s, e, &self.state.doc, &self.state.registry, &mut ops)?;
                let new_off = cur.offset + ravz_doc::richtext::HARD_BREAK_UTF8_LEN;
                ops.push(Operation::InsertInlineNode {
                    block_id: cur.block_id,
                    offset: cur.offset,
                    segment: InlineSegment::HardBreak,
                });
                Ok(TransactionPlan::new(ops)
                    .with_selection(Selection::Collapsed(TextPosition::new(
                        cur.block_id,
                        new_off,
                    )))
                    .force_new_group())
            }
            _ => Err(EditorError::CannotExecute {
                command: "InsertHardBreak",
                reason: "requires a text selection",
            }),
        }
    }

    fn plan_replace_range_utf16(
        &self,
        block_id: BlockId,
        start_utf16: usize,
        end_utf16: usize,
        text: &str,
    ) -> Result<TransactionPlan, EditorError> {
        let block = self
            .state
            .doc
            .block(block_id)
            .ok_or(EditorError::InvalidSelectionBlock {
                raw_id: block_id.as_u128(),
            })?;
        let def = self.state.registry.get(&block.block_type).ok_or_else(|| {
            EditorError::SelectionCapabilityInvalid {
                type_id: block.block_type.as_str().to_owned(),
            }
        })?;
        if def.text_capability == TextCapability::None {
            return Err(EditorError::SelectionCapabilityInvalid {
                type_id: block.block_type.as_str().to_owned(),
            });
        }

        let (lo16, hi16) = if start_utf16 <= end_utf16 {
            (start_utf16, end_utf16)
        } else {
            (end_utf16, start_utf16)
        };
        let start_u8 = block.content.utf16_to_utf8(lo16)?;
        let end_u8 = block.content.utf16_to_utf8(hi16)?;

        let plain = block.content.to_plain_text();
        let old_slice = &plain[start_u8..end_u8];
        let (d_start_rel, d_end_rel, insert_slice) = minimal_common_diff(old_slice, text);
        let abs_start = start_u8 + d_start_rel;
        let abs_end = start_u8 + d_end_rel;

        let marks = if def.text_capability == TextCapability::PlainText {
            ravz_doc::richtext::MarkSet::new()
        } else {
            marks_at_position(TextPosition::new(block_id, start_u8), &self.state.doc)
        };

        let mut ops = Vec::new();
        if abs_end > abs_start {
            ops.push(Operation::DeleteText {
                block_id,
                start: abs_start,
                end: abs_end,
            });
        }
        if !insert_slice.is_empty() {
            ops.push(Operation::InsertText {
                block_id,
                offset: abs_start,
                text: insert_slice.to_owned(),
                marks,
            });
        }
        if ops.is_empty() {
            return Err(EditorError::CannotExecute {
                command: "ReplaceRange",
                reason: "replacement produced no changes",
            });
        }

        let cursor_off = start_u8 + text.len();
        let mut plan = TransactionPlan::new(ops)
            .with_origin(ravz_doc::kernel::TransactionOrigin::Input)
            .with_selection(Selection::Collapsed(TextPosition::new(
                block_id, cursor_off,
            )));

        // RC-15: Coalesce contiguous single-grapheme/typing or backward-delete ReplaceRange edits
        // within HistoryConfig::group_window_ms instead of forcing a new undo entry per character.
        if abs_end == abs_start && !insert_slice.is_empty() && insert_slice.len() <= 8 {
            plan = plan
                .with_kind(ravz_doc::kernel::TransactionKind::TextInsert)
                .with_coalesce_hint(ravz_doc::kernel::CoalesceHint::Typing {
                    block_id,
                    end_offset: abs_start + insert_slice.len(),
                });
        } else if insert_slice.is_empty() && abs_end > abs_start && (abs_end - abs_start) <= 16 {
            plan = plan
                .with_kind(ravz_doc::kernel::TransactionKind::TextDelete)
                .with_coalesce_hint(ravz_doc::kernel::CoalesceHint::DeletingBackward {
                    block_id,
                    start_offset: abs_start,
                });
        } else {
            plan = plan.force_new_group();
        }
        Ok(plan)
    }
}
