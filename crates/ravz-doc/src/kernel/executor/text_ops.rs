use crate::{BlockRegistry, Document};

use crate::kernel::changeset::ChangeSetBuilder;
use crate::kernel::error::TransactionError;
use crate::kernel::journal::RollbackJournal;
use crate::kernel::mapping::{PositionMap, PositionStep};
use crate::ops::operation::{ExecutedOp, Operation};

pub(super) fn apply_text_op(
    doc: &mut Document,
    registry: &BlockRegistry,
    op: &Operation,
    journal: &mut RollbackJournal,
    executed_ops: &mut Vec<ExecutedOp>,
    pos_map: &mut PositionMap,
    cs_builder: &mut ChangeSetBuilder,
) -> Result<(), TransactionError> {
    match op {
        Operation::InsertText {
            block_id,
            offset,
            text,
            marks,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let mut content = existing.content.clone();
            content.insert_text(*offset, text, marks.clone())?;
            doc.replace_block_content(*block_id, content, registry)?;
            cs_builder.record_updated(*block_id);
            cs_builder.record_text_edit(*block_id, *offset, 0, text.len());
            pos_map.push(PositionStep::TextInsert {
                block_id: *block_id,
                offset: *offset,
                len: text.len(),
            });
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::DeleteText {
                    block_id: *block_id,
                    start: *offset,
                    end: offset + text.len(),
                },
            });
            Ok(())
        }

        Operation::InsertRichSlice {
            block_id,
            offset,
            slice,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let slice_len = slice.len_utf8();
            let (mut left, right) = existing.content.split_at(*offset)?;
            left.append(slice);
            left.append(&right);
            doc.replace_block_content(*block_id, left, registry)?;
            cs_builder.record_updated(*block_id);
            cs_builder.record_text_edit(*block_id, *offset, 0, slice_len);
            pos_map.push(PositionStep::TextInsert {
                block_id: *block_id,
                offset: *offset,
                len: slice_len,
            });
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::DeleteText {
                    block_id: *block_id,
                    start: *offset,
                    end: offset + slice_len,
                },
            });
            Ok(())
        }

        Operation::DeleteText {
            block_id,
            start,
            end,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let mut content = existing.content.clone();
            let removed_slice = content.delete_range(*start, *end)?;
            doc.replace_block_content(*block_id, content, registry)?;
            cs_builder.record_updated(*block_id);
            cs_builder.record_text_edit(*block_id, *start, end.saturating_sub(*start), 0);
            pos_map.push(PositionStep::TextDelete {
                block_id: *block_id,
                start: *start,
                end: *end,
            });
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::InsertRichSlice {
                    block_id: *block_id,
                    offset: *start,
                    slice: removed_slice,
                },
            });
            Ok(())
        }

        Operation::ReplaceRichRange {
            block_id,
            start,
            end,
            replacement,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let old_slice = existing.content.slice(*start, *end)?;
            let mut content = existing.content.clone();
            let _ = content.delete_range(*start, *end)?;
            let (mut left, right) = content.split_at(*start)?;
            left.append(replacement);
            left.append(&right);
            doc.replace_block_content(*block_id, left, registry)?;
            cs_builder.record_updated(*block_id);

            let rep_len = replacement.len_utf8();
            cs_builder.record_text_edit(*block_id, *start, end.saturating_sub(*start), rep_len);
            if *end > *start {
                pos_map.push(PositionStep::TextDelete {
                    block_id: *block_id,
                    start: *start,
                    end: *end,
                });
            }
            if rep_len > 0 {
                pos_map.push(PositionStep::TextInsert {
                    block_id: *block_id,
                    offset: *start,
                    len: rep_len,
                });
            }

            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceRichRange {
                    block_id: *block_id,
                    start: *start,
                    end: start + rep_len,
                    replacement: old_slice,
                },
            });
            Ok(())
        }

        Operation::ApplyMark {
            block_id,
            start,
            end,
            mark,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let old_slice = existing.content.slice(*start, *end)?;
            let mut content = existing.content.clone();
            content.apply_mark(*start, *end, mark.clone())?;
            doc.replace_block_content(*block_id, content, registry)?;
            cs_builder.record_updated(*block_id);
            cs_builder.record_mark_change(*block_id, *start, *end);
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceRichRange {
                    block_id: *block_id,
                    start: *start,
                    end: *end,
                    replacement: old_slice,
                },
            });
            Ok(())
        }

        Operation::RemoveMark {
            block_id,
            start,
            end,
            mark_kind,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let old_slice = existing.content.slice(*start, *end)?;
            let mut content = existing.content.clone();
            content.remove_mark(*start, *end, *mark_kind)?;
            doc.replace_block_content(*block_id, content, registry)?;
            cs_builder.record_updated(*block_id);
            cs_builder.record_mark_change(*block_id, *start, *end);
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::ReplaceRichRange {
                    block_id: *block_id,
                    start: *start,
                    end: *end,
                    replacement: old_slice,
                },
            });
            Ok(())
        }

        Operation::InsertInlineNode {
            block_id,
            offset,
            segment,
        } => {
            let existing = doc
                .block(*block_id)
                .ok_or(crate::DocumentError::BlockNotFound {
                    raw_id: block_id.as_u128(),
                })?;
            journal.record_block(doc, *block_id);
            let seg_len = segment.len_utf8();
            let mut content = existing.content.clone();
            content.insert_segment(*offset, segment.clone())?;
            doc.replace_block_content(*block_id, content, registry)?;
            cs_builder.record_updated(*block_id);
            cs_builder.record_text_edit(*block_id, *offset, 0, seg_len);
            pos_map.push(PositionStep::TextInsert {
                block_id: *block_id,
                offset: *offset,
                len: seg_len,
            });
            executed_ops.push(ExecutedOp {
                forward: op.clone(),
                inverse: Operation::DeleteText {
                    block_id: *block_id,
                    start: *offset,
                    end: offset + seg_len,
                },
            });
            Ok(())
        }

        _ => Err(TransactionError::PreconditionFailed {
            reason: "unexpected non-text operation dispatched to apply_text_op",
        }),
    }
}
