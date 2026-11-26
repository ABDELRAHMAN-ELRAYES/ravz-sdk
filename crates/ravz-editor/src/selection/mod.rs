pub mod anchors;

pub use anchors::{
    normalize_selection_grapheme, summarize_selection, validate_contiguous_block_selection,
    verify_supplied_step_map, AnchorId, AnchorRecord, AnchorTable, SelectionSummary, SnapDirection,
    MAX_ANCHORS,
};
pub use ravz_doc::kernel::{Selection, SelectionDirection, TextPosition};
use ravz_doc::richtext::{InlineSegment, MarkKind, MarkSet};
use ravz_doc::{BlockId, BlockRegistry, Document, TextCapability};

use crate::error::EditorError;

/// Validates `selection` against `doc` and `registry` (`SEL-001`, `SEL-002`).
pub fn validate_selection(
    selection: &Selection,
    doc: &Document,
    registry: &BlockRegistry,
) -> Result<(), EditorError> {
    match selection {
        Selection::None => Ok(()),
        Selection::Collapsed(pos) => validate_text_position(*pos, doc, registry),
        Selection::TextRange { anchor, focus, .. } => {
            validate_text_position(*anchor, doc, registry)?;
            validate_text_position(*focus, doc, registry)?;
            Ok(())
        }
        Selection::Block(ids) => {
            if ids.is_empty() {
                return Err(EditorError::InvalidSelectionBlock { raw_id: 0 });
            }
            for &id in ids {
                if doc.block(id).is_none() {
                    return Err(EditorError::InvalidSelectionBlock {
                        raw_id: id.as_u128(),
                    });
                }
            }
            Ok(())
        }
    }
}

/// Validates a single [`TextPosition`] against block existence, `TextCapability`, and UTF-8 boundaries.
pub fn validate_text_position(
    pos: TextPosition,
    doc: &Document,
    registry: &BlockRegistry,
) -> Result<(), EditorError> {
    let block = doc
        .block(pos.block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: pos.block_id.as_u128(),
        })?;
    let def =
        registry
            .get(&block.block_type)
            .ok_or_else(|| EditorError::SelectionCapabilityInvalid {
                type_id: block.block_type.as_str().to_owned(),
            })?;
    if def.text_capability == TextCapability::None {
        return Err(EditorError::SelectionCapabilityInvalid {
            type_id: block.block_type.as_str().to_owned(),
        });
    }
    let total = block.content.len_utf8();
    if pos.offset > total || block.content.ensure_valid_boundary(pos.offset).is_err() {
        return Err(EditorError::InvalidSelectionOffset {
            offset: pos.offset,
            len: total,
        });
    }
    Ok(())
}

/// Converts a platform UTF-16 code-unit offset inside `block_id` into a canonical [`TextPosition`].
pub fn text_position_from_utf16(
    doc: &Document,
    block_id: BlockId,
    utf16_offset: usize,
    registry: &BlockRegistry,
) -> Result<TextPosition, EditorError> {
    let block = doc
        .block(block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: block_id.as_u128(),
        })?;
    let def =
        registry
            .get(&block.block_type)
            .ok_or_else(|| EditorError::SelectionCapabilityInvalid {
                type_id: block.block_type.as_str().to_owned(),
            })?;
    if def.text_capability == TextCapability::None {
        return Err(EditorError::SelectionCapabilityInvalid {
            type_id: block.block_type.as_str().to_owned(),
        });
    }
    let utf8_offset = block.content.utf16_to_utf8(utf16_offset)?;
    Ok(TextPosition::new(block_id, utf8_offset))
}

/// Converts a canonical [`TextPosition`] into a platform UTF-16 code-unit offset.
pub fn text_position_to_utf16(doc: &Document, pos: TextPosition) -> Result<usize, EditorError> {
    let block = doc
        .block(pos.block_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: pos.block_id.as_u128(),
        })?;
    Ok(block.content.utf8_to_utf16(pos.offset)?)
}

/// Orders `(anchor, focus)` into `(start, end)` in canonical pre-order document traversal.
pub fn ordered_range_endpoints(
    anchor: TextPosition,
    focus: TextPosition,
    doc: &Document,
) -> Result<(TextPosition, TextPosition), EditorError> {
    if anchor.block_id == focus.block_id {
        if anchor.offset <= focus.offset {
            return Ok((anchor, focus));
        }
        return Ok((focus, anchor));
    }

    let order = doc.traverse_preorder();
    let anchor_idx = order.iter().position(|&id| id == anchor.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: anchor.block_id.as_u128(),
        },
    )?;
    let focus_idx = order.iter().position(|&id| id == focus.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: focus.block_id.as_u128(),
        },
    )?;

    if anchor_idx <= focus_idx {
        Ok((anchor, focus))
    } else {
        Ok((focus, anchor))
    }
}

/// Computes the canonical `MarkSet` at a collapsed cursor `pos` (`offset > 0` inherits the
/// character immediately preceding the cursor; `offset == 0` inherits the first text segment).
#[must_use]
pub fn marks_at_position(pos: TextPosition, doc: &Document) -> MarkSet {
    let Some(block) = doc.block(pos.block_id) else {
        return MarkSet::new();
    };
    if block.content.is_empty() {
        return MarkSet::new();
    }
    let target_offset = pos.offset.saturating_sub(1);
    let mut cursor = 0usize;
    for seg in block.content.segments() {
        let len = seg.len_utf8();
        if pos.offset == 0 {
            return match seg {
                InlineSegment::Text { marks, .. } | InlineSegment::InlineNode { marks, .. } => {
                    marks.clone()
                }
                InlineSegment::HardBreak => MarkSet::new(),
            };
        }
        if target_offset < cursor + len {
            return match seg {
                InlineSegment::Text { marks, .. } | InlineSegment::InlineNode { marks, .. } => {
                    marks.clone()
                }
                InlineSegment::HardBreak => MarkSet::new(),
            };
        }
        cursor += len;
    }
    MarkSet::new()
}

/// Checks whether every `RichText`-capable character/segment in the ordered range `[start..end]`
/// already carries `mark_kind` (used by `ToggleMark` to decide apply vs remove).
pub fn range_has_mark_everywhere(
    start: TextPosition,
    end: TextPosition,
    mark_kind: MarkKind,
    doc: &Document,
    registry: &BlockRegistry,
) -> Result<bool, EditorError> {
    let order = doc.traverse_preorder();
    let start_idx = order.iter().position(|&id| id == start.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: start.block_id.as_u128(),
        },
    )?;
    let end_idx = order.iter().position(|&id| id == end.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: end.block_id.as_u128(),
        },
    )?;
    if start_idx > end_idx {
        return Ok(false);
    }

    let mut saw_any_rich_content = false;
    for &bid in &order[start_idx..=end_idx] {
        let Some(block) = doc.block(bid) else {
            continue;
        };
        let Some(def) = registry.get(&block.block_type) else {
            continue;
        };
        if def.text_capability != TextCapability::RichText {
            continue;
        }
        let s_off = if bid == start.block_id {
            start.offset
        } else {
            0
        };
        let e_off = if bid == end.block_id {
            end.offset
        } else {
            block.content.len_utf8()
        };
        if s_off >= e_off {
            continue;
        }
        let slice = block.content.slice(s_off, e_off)?;
        for seg in slice.segments() {
            match seg {
                InlineSegment::Text { marks, .. } | InlineSegment::InlineNode { marks, .. } => {
                    saw_any_rich_content = true;
                    if !marks.contains_kind(mark_kind) {
                        return Ok(false);
                    }
                }
                InlineSegment::HardBreak => {}
            }
        }
    }
    Ok(saw_any_rich_content)
}

/// Computes `(active_marks, partial_marks)` for the current `Selection`.
///
/// - `Selection::Collapsed`: `active_marks` = `stored_marks`, `partial_marks` = empty.
/// - `Selection::TextRange`: `active_marks` = marks present across EVERY rich-text segment in the
///   range (exact value match, e.g. same link href or same color); `partial_marks` = marks present
///   on at least one segment in the range that are not in `active_marks`.
/// - `Selection::None` / `Selection::Block`: both empty.
#[must_use]
pub fn resolve_selection_marks(
    selection: &Selection,
    stored_marks: &MarkSet,
    doc: &Document,
    registry: &BlockRegistry,
) -> (MarkSet, MarkSet) {
    match selection {
        Selection::Collapsed(_) => (stored_marks.clone(), MarkSet::new()),
        Selection::None | Selection::Block(_) => (MarkSet::new(), MarkSet::new()),
        Selection::TextRange { anchor, focus, .. } => {
            let Ok((start, end)) = ordered_range_endpoints(*anchor, *focus, doc) else {
                return (MarkSet::new(), MarkSet::new());
            };
            if start == end {
                return (stored_marks.clone(), MarkSet::new());
            }
            let order = doc.traverse_preorder();
            let Some(start_idx) = order.iter().position(|&id| id == start.block_id) else {
                return (MarkSet::new(), MarkSet::new());
            };
            let Some(end_idx) = order.iter().position(|&id| id == end.block_id) else {
                return (MarkSet::new(), MarkSet::new());
            };
            if start_idx > end_idx {
                return (MarkSet::new(), MarkSet::new());
            }

            let mut common: Option<MarkSet> = None;
            let mut union_marks = MarkSet::new();

            for &bid in &order[start_idx..=end_idx] {
                let Some(block) = doc.block(bid) else {
                    continue;
                };
                let Some(def) = registry.get(&block.block_type) else {
                    continue;
                };
                if def.text_capability != TextCapability::RichText {
                    continue;
                }
                let s_off = if bid == start.block_id {
                    start.offset
                } else {
                    0
                };
                let e_off = if bid == end.block_id {
                    end.offset
                } else {
                    block.content.len_utf8()
                };
                if s_off >= e_off {
                    continue;
                }
                let Ok(slice) = block.content.slice(s_off, e_off) else {
                    continue;
                };
                for seg in slice.segments() {
                    let seg_marks = match seg {
                        InlineSegment::Text { marks, .. }
                        | InlineSegment::InlineNode { marks, .. } => marks,
                        InlineSegment::HardBreak => continue,
                    };
                    for m in seg_marks {
                        let _ = union_marks.insert(m.clone());
                    }
                    match &mut common {
                        None => {
                            common = Some(seg_marks.clone());
                        }
                        Some(acc) => {
                            let kept: Vec<_> = acc
                                .iter()
                                .filter(|m| seg_marks.contains(m))
                                .cloned()
                                .collect();
                            *acc = MarkSet::from_vec_normalized(kept);
                        }
                    }
                }
            }

            let active = common.unwrap_or_default();
            let partial_vec: Vec<_> = union_marks
                .iter()
                .filter(|m| !active.contains_kind(m.kind()))
                .cloned()
                .collect();
            (active, MarkSet::from_vec_normalized(partial_vec))
        }
    }
}
