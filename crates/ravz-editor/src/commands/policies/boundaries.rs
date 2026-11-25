use ravz_doc::kernel::{Operation, TextPosition};
use ravz_doc::richtext::RichText;
use ravz_doc::{BlockRegistry, DeletePolicy, Document, ParentId, TextCapability};

use crate::error::EditorError;
use crate::input::intents::DeleteUnit;

/// Computes the start byte offset for backward deletion of `unit` ending at `offset`.
pub fn compute_delete_backward_start(
    rt: &RichText,
    offset: usize,
    unit: DeleteUnit,
) -> Result<usize, EditorError> {
    if offset == 0 {
        return Ok(0);
    }
    match unit {
        DeleteUnit::Grapheme => Ok(rt.prev_grapheme_offset(offset)?.unwrap_or(0)),
        DeleteUnit::Word => {
            let plain = rt.to_plain_text();
            let prefix = plain
                .get(..offset)
                .ok_or(EditorError::InvalidSelectionOffset {
                    offset,
                    len: plain.len(),
                })?;
            let mut pos = offset;
            // Skip trailing spaces first, then skip contiguous word characters.
            let mut chars_rev = prefix.char_indices().rev().peekable();
            while let Some(&(idx, ch)) = chars_rev.peek() {
                if ch.is_whitespace() && ch != '\n' {
                    pos = idx;
                    chars_rev.next();
                } else {
                    break;
                }
            }
            if let Some(&(idx, ch)) = chars_rev.peek() {
                let target_word = is_word_char(ch);
                pos = idx;
                chars_rev.next();
                while let Some(&(i2, c2)) = chars_rev.peek() {
                    if is_word_char(c2) == target_word && !c2.is_whitespace() {
                        pos = i2;
                        chars_rev.next();
                    } else {
                        break;
                    }
                }
            }
            // Snap to enclosing grapheme boundary if inside combining marks.
            if !rt.is_grapheme_offset(pos)? {
                pos = rt.prev_grapheme_offset(pos)?.unwrap_or(0);
            }
            Ok(pos)
        }
        DeleteUnit::Line => {
            let plain = rt.to_plain_text();
            let prefix = plain
                .get(..offset)
                .ok_or(EditorError::InvalidSelectionOffset {
                    offset,
                    len: plain.len(),
                })?;
            if prefix.ends_with('\n') {
                return Ok(offset - 1);
            }
            Ok(prefix.rfind('\n').map_or(0, |nl_idx| nl_idx + 1))
        }
    }
}

/// Computes the end byte offset for forward deletion of `unit` starting at `offset`.
pub fn compute_delete_forward_end(
    rt: &RichText,
    offset: usize,
    unit: DeleteUnit,
) -> Result<usize, EditorError> {
    let total = rt.len_utf8();
    if offset >= total {
        return Ok(total);
    }
    match unit {
        DeleteUnit::Grapheme => Ok(rt.next_grapheme_offset(offset)?.unwrap_or(total)),
        DeleteUnit::Word => {
            let plain = rt.to_plain_text();
            let suffix = plain
                .get(offset..)
                .ok_or(EditorError::InvalidSelectionOffset {
                    offset,
                    len: plain.len(),
                })?;
            let mut pos = offset;
            let mut chars = suffix.char_indices().peekable();
            while let Some(&(rel_idx, ch)) = chars.peek() {
                if ch.is_whitespace() && ch != '\n' {
                    pos = offset + rel_idx + ch.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            if let Some(&(rel_idx, ch)) = chars.peek() {
                let target_word = is_word_char(ch);
                pos = offset + rel_idx + ch.len_utf8();
                chars.next();
                while let Some(&(r2, c2)) = chars.peek() {
                    if is_word_char(c2) == target_word && !c2.is_whitespace() {
                        pos = offset + r2 + c2.len_utf8();
                        chars.next();
                    } else {
                        break;
                    }
                }
            }
            if pos < total && !rt.is_grapheme_offset(pos)? {
                pos = rt.next_grapheme_offset(pos)?.unwrap_or(total);
            }
            Ok(pos)
        }
        DeleteUnit::Line => {
            let plain = rt.to_plain_text();
            let suffix = plain
                .get(offset..)
                .ok_or(EditorError::InvalidSelectionOffset {
                    offset,
                    len: plain.len(),
                })?;
            if suffix.starts_with('\n') {
                return Ok(offset + 1);
            }
            Ok(suffix.find('\n').map_or(total, |nl_rel| offset + nl_rel))
        }
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Appends operations deleting an ordered text range `(start..end)` (single-block or cross-block)
/// and returns the resulting cursor [`TextPosition`].
pub fn append_delete_range_ops(
    start: TextPosition,
    end: TextPosition,
    doc: &Document,
    registry: &BlockRegistry,
    ops: &mut Vec<Operation>,
) -> Result<TextPosition, EditorError> {
    if start.block_id == end.block_id {
        if start.offset < end.offset {
            ops.push(Operation::DeleteText {
                block_id: start.block_id,
                start: start.offset,
                end: end.offset,
            });
        }
        return Ok(start);
    }

    let order = doc.traverse_preorder();
    let s_idx = order.iter().position(|&id| id == start.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: start.block_id.as_u128(),
        },
    )?;
    let e_idx = order.iter().position(|&id| id == end.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: end.block_id.as_u128(),
        },
    )?;
    if s_idx > e_idx {
        return Err(EditorError::CannotExecute {
            command: "DeleteRange",
            reason: "inverted cross-block selection endpoints",
        });
    }

    let start_block = doc
        .block(start.block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: start.block_id.as_u128(),
        })?;
    let end_block = doc
        .block(end.block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: end.block_id.as_u128(),
        })?;

    // 1. Delete trailing slice of `start.block_id`.
    let start_len = start_block.content.len_utf8();
    if start.offset < start_len {
        ops.push(Operation::DeleteText {
            block_id: start.block_id,
            start: start.offset,
            end: start_len,
        });
    }

    // 2. Delete leading slice of `end.block_id`.
    if end.offset > 0 {
        ops.push(Operation::DeleteText {
            block_id: end.block_id,
            start: 0,
            end: end.offset,
        });
    }

    // 3. Delete strictly intermediate blocks whose parent isn't already being cascade-deleted.
    let mut mid_deleted = Vec::new();
    for &mid_id in &order[s_idx + 1..e_idx] {
        let Some(mid_blk) = doc.block(mid_id) else {
            continue;
        };
        if let ParentId::Block(pid) = mid_blk.parent_id {
            if mid_deleted.contains(&pid) {
                continue;
            }
        }
        // Only delete intermediate blocks that do not enclose `end.block_id`.
        let sub = doc.collect_subtree_ids_preorder(mid_id);
        if !sub.contains(&end.block_id) {
            mid_deleted.push(mid_id);
            ops.push(Operation::DeleteBlock {
                id: mid_id,
                policy: DeletePolicy::Cascade,
            });
        }
    }

    // 4. If `start` and `end` share the same parent and `start` can absorb `end` as compatible
    // adjacent sibling after intermediate deletions, merge `end` into `start`.
    let start_def = registry.get(&start_block.block_type);
    let end_def = registry.get(&end_block.block_type);
    let compatible = start_def.is_some_and(|d| d.text_capability != TextCapability::None)
        && end_def.is_some_and(|d| d.text_capability != TextCapability::None)
        && !(start_def.is_some_and(|d| d.text_capability == TextCapability::PlainText)
            && !end_block.content.is_plain_text_compatible());

    if start_block.parent_id == end_block.parent_id && compatible {
        ops.push(Operation::MergeBlocks {
            target_id: start.block_id,
            source_id: end.block_id,
        });
    }

    Ok(start)
}
