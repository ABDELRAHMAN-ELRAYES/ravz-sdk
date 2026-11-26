//! Tracked position [`AnchorTable`], grapheme-snapping selection normalization (`SEL-002`),
//! contiguous block-selection validation (`SEL-003`), accessibility [`SelectionSummary`], and
//! supplied step-map consistency verification (`MAP-INCONSISTENT-STEPMAP`).

use std::collections::BTreeMap;

use ravz_doc::kernel::{
    Bias, ChangeSet, MappedPosition, PositionMap, PositionStep, Selection, TextPosition,
};
use ravz_doc::{BlockId, BlockRegistry, Document};

use crate::error::EditorError;
use crate::selection::ordered_range_endpoints;
use crate::state::ports::TelemetryEvent;

/// Default hard cap on tracked [`AnchorId`] handles (`EDT-LIMIT-EXCEEDED`).
pub const MAX_ANCHORS: usize = 4_096;

/// Opaque handle to a tracked document position inside [`AnchorTable`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct AnchorId(pub u64);

/// State of a tracked position inside [`AnchorTable`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AnchorRecord {
    pub id: AnchorId,
    pub position: Option<TextPosition>,
    pub bias: Bias,
    pub deleted: bool,
}

/// Bounded registry of position-independent [`AnchorId`] handles mapped across commits.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct AnchorTable {
    entries: BTreeMap<AnchorId, AnchorRecord>,
    next_id: u64,
    max_anchors: usize,
}

impl AnchorTable {
    #[must_use]
    pub const fn new() -> Self {
        Self::with_limit(MAX_ANCHORS)
    }

    #[must_use]
    pub const fn with_limit(max_anchors: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            next_id: 1,
            max_anchors,
        }
    }

    pub fn insert(&mut self, position: TextPosition, bias: Bias) -> Result<AnchorId, EditorError> {
        if self.entries.len() >= self.max_anchors {
            return Err(EditorError::LimitExceeded {
                limit_name: "MAX_ANCHORS",
                limit: self.max_anchors,
            });
        }
        let id = AnchorId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.entries.insert(
            id,
            AnchorRecord {
                id,
                position: Some(position),
                bias,
                deleted: false,
            },
        );
        Ok(id)
    }

    #[must_use]
    pub fn resolve(&self, id: AnchorId) -> Option<AnchorRecord> {
        self.entries.get(&id).copied()
    }

    pub fn remove(&mut self, id: AnchorId) -> bool {
        self.entries.remove(&id).is_some()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    #[must_use]
    pub fn records(&self) -> Vec<AnchorRecord> {
        self.entries.values().copied().collect()
    }

    pub fn map_through(&mut self, map: &PositionMap, doc: &Document) {
        for rec in self.entries.values_mut() {
            let Some(cur) = rec.position else {
                continue;
            };
            // Check if cur fell strictly inside a deleted text range on the same block.
            for step in map.steps() {
                if let PositionStep::TextDelete {
                    block_id,
                    start,
                    end,
                } = step
                {
                    if *block_id == cur.block_id && cur.offset > *start && cur.offset < *end {
                        rec.deleted = true;
                    }
                }
            }
            match map.map_position(cur, rec.bias, doc) {
                MappedPosition::Alive(next_pos) => {
                    rec.position = Some(next_pos);
                }
                MappedPosition::Deleted { fallback } => {
                    rec.deleted = true;
                    rec.position = fallback;
                }
            }
        }
    }
}

/// Direction to snap when an adapter-supplied offset lands mid-grapheme cluster (`SEL-002`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SnapDirection {
    Backward,
    Forward,
}

/// Snaps `selection` text offsets onto extended grapheme cluster boundaries (`SEL-002`), exempting
/// `composing_block` while an IME composition session is active, and returning privacy-safe
/// [`TelemetryEvent::SelectionRepaired`] diagnostics whenever snapping occurs.
#[must_use]
pub fn normalize_selection_grapheme(
    selection: &Selection,
    doc: &Document,
    direction: SnapDirection,
    composing_block: Option<BlockId>,
) -> (Selection, Vec<TelemetryEvent>) {
    let mut events = Vec::new();
    let snapped = match selection {
        Selection::None | Selection::Block(_) => selection.clone(),
        Selection::Collapsed(pos) => {
            let sp = snap_pos(*pos, doc, direction, composing_block, &mut events);
            Selection::Collapsed(sp)
        }
        Selection::TextRange {
            anchor,
            focus,
            direction: sel_dir,
        } => {
            let sa = snap_pos(
                *anchor,
                doc,
                SnapDirection::Backward,
                composing_block,
                &mut events,
            );
            let sf = snap_pos(*focus, doc, direction, composing_block, &mut events);
            if sa == sf {
                Selection::Collapsed(sa)
            } else {
                Selection::TextRange {
                    anchor: sa,
                    focus: sf,
                    direction: *sel_dir,
                }
            }
        }
    };
    (snapped, events)
}

fn snap_pos(
    pos: TextPosition,
    doc: &Document,
    direction: SnapDirection,
    composing_block: Option<BlockId>,
    events: &mut Vec<TelemetryEvent>,
) -> TextPosition {
    if composing_block == Some(pos.block_id) {
        return pos;
    }
    let Some(block) = doc.block(pos.block_id) else {
        return pos;
    };
    let total = block.content.len_utf8();
    let mut clamped = pos.offset.min(total);
    let plain = block.content.to_plain_text();
    while clamped > 0 && !plain.is_char_boundary(clamped) {
        clamped -= 1;
    }
    while clamped > 0 && block.content.ensure_valid_boundary(clamped).is_err() {
        clamped -= 1;
    }
    let snapped = if block.content.is_grapheme_offset(clamped).unwrap_or(true) {
        clamped
    } else {
        match direction {
            SnapDirection::Backward => block
                .content
                .prev_grapheme_offset(clamped)
                .ok()
                .flatten()
                .unwrap_or(0),
            SnapDirection::Forward => block
                .content
                .next_grapheme_offset(clamped)
                .ok()
                .flatten()
                .unwrap_or(total),
        }
    };
    if snapped != pos.offset {
        events.push(TelemetryEvent::SelectionRepaired {
            block_id: pos.block_id.as_u128(),
            raw_offset: pos.offset,
            snapped_offset: snapped,
        });
    }
    TextPosition::new(pos.block_id, snapped)
}

/// Validates `SEL-003`: every block in `ids` exists, shares one `ParentId`, and forms a contiguous
/// run in sibling order.
pub fn validate_contiguous_block_selection(
    ids: &[BlockId],
    doc: &Document,
) -> Result<(), EditorError> {
    let Some(&first_id) = ids.first() else {
        return Err(EditorError::InvalidSelectionBlock { raw_id: 0 });
    };
    let first_block = doc
        .block(first_id)
        .ok_or(EditorError::InvalidSelectionBlock {
            raw_id: first_id.as_u128(),
        })?;
    let parent = first_block.parent_id;
    for &id in ids {
        let blk = doc.block(id).ok_or(EditorError::InvalidSelectionBlock {
            raw_id: id.as_u128(),
        })?;
        if blk.parent_id != parent {
            return Err(EditorError::NonContiguousBlockSelection);
        }
    }
    let siblings = doc.children_of(parent);
    let Some(start_idx) = siblings.iter().position(|&sid| sid == first_id) else {
        return Err(EditorError::NonContiguousBlockSelection);
    };
    if start_idx + ids.len() > siblings.len() || &siblings[start_idx..start_idx + ids.len()] != ids
    {
        return Err(EditorError::NonContiguousBlockSelection);
    }
    Ok(())
}

/// Semantic summary of the current [`Selection`] for screen-reader / accessibility integrations.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SelectionSummary {
    pub kind: &'static str,
    pub touched_blocks: Vec<BlockId>,
    pub covered_utf8_bytes: usize,
    pub crosses_blocks: bool,
    pub at_block_start: bool,
    pub at_block_end: bool,
}

#[must_use]
pub fn summarize_selection(
    selection: &Selection,
    doc: &Document,
    _registry: &BlockRegistry,
) -> SelectionSummary {
    match selection {
        Selection::None => SelectionSummary {
            kind: "none",
            touched_blocks: Vec::new(),
            covered_utf8_bytes: 0,
            crosses_blocks: false,
            at_block_start: false,
            at_block_end: false,
        },
        Selection::Collapsed(pos) => {
            let len = doc.block(pos.block_id).map_or(0, |b| b.content.len_utf8());
            SelectionSummary {
                kind: "collapsed",
                touched_blocks: vec![pos.block_id],
                covered_utf8_bytes: 0,
                crosses_blocks: false,
                at_block_start: pos.offset == 0,
                at_block_end: pos.offset == len,
            }
        }
        Selection::Block(ids) => SelectionSummary {
            kind: "block",
            touched_blocks: ids.clone(),
            covered_utf8_bytes: ids
                .iter()
                .filter_map(|id| doc.block(*id))
                .map(|b| b.content.len_utf8())
                .sum(),
            crosses_blocks: ids.len() > 1,
            at_block_start: true,
            at_block_end: true,
        },
        Selection::TextRange { anchor, focus, .. } => {
            let Ok((start, end)) = ordered_range_endpoints(*anchor, *focus, doc) else {
                return SelectionSummary {
                    kind: "range",
                    touched_blocks: Vec::new(),
                    covered_utf8_bytes: 0,
                    crosses_blocks: false,
                    at_block_start: false,
                    at_block_end: false,
                };
            };
            if start.block_id == end.block_id {
                let len = doc
                    .block(start.block_id)
                    .map_or(0, |b| b.content.len_utf8());
                return SelectionSummary {
                    kind: "range",
                    touched_blocks: vec![start.block_id],
                    covered_utf8_bytes: end.offset.saturating_sub(start.offset),
                    crosses_blocks: false,
                    at_block_start: start.offset == 0,
                    at_block_end: end.offset == len,
                };
            }
            let order = doc.traverse_preorder();
            let s_idx = order.iter().position(|&id| id == start.block_id);
            let e_idx = order.iter().position(|&id| id == end.block_id);
            let mut touched = Vec::new();
            let mut bytes = 0usize;
            if let (Some(si), Some(ei)) = (s_idx, e_idx) {
                if si <= ei {
                    for &bid in &order[si..=ei] {
                        touched.push(bid);
                        if let Some(blk) = doc.block(bid) {
                            let blen = blk.content.len_utf8();
                            if bid == start.block_id {
                                bytes += blen.saturating_sub(start.offset);
                            } else if bid == end.block_id {
                                bytes += end.offset.min(blen);
                            } else {
                                bytes += blen;
                            }
                        }
                    }
                }
            }
            let end_len = doc.block(end.block_id).map_or(0, |b| b.content.len_utf8());
            SelectionSummary {
                kind: "range",
                touched_blocks: touched,
                covered_utf8_bytes: bytes,
                crosses_blocks: true,
                at_block_start: start.offset == 0,
                at_block_end: end.offset == end_len,
            }
        }
    }
}

/// Verifies that every supplied [`PositionStep`] in `step_map` is consistent with the actual
/// blocks touched by `change_set` (`Section 9.3` / `MAP-INCONSISTENT-STEPMAP`).
pub fn verify_supplied_step_map(
    step_map: &PositionMap,
    change_set: &ChangeSet,
) -> Result<(), EditorError> {
    let is_touched = |id: BlockId| {
        change_set.inserted_blocks.contains(&id)
            || change_set.updated_blocks.contains(&id)
            || change_set.deleted_blocks.contains(&id)
            || change_set.moved_blocks.contains(&id)
    };

    for step in step_map.steps() {
        match step {
            PositionStep::TextInsert { block_id, len, .. } => {
                if *len == 0 || !is_touched(*block_id) {
                    return Err(EditorError::InconsistentStepMap {
                        detail: "TextInsert step references untouched block or zero length",
                    });
                }
            }
            PositionStep::TextDelete {
                block_id,
                start,
                end,
            } => {
                if start >= end || !is_touched(*block_id) {
                    return Err(EditorError::InconsistentStepMap {
                        detail: "TextDelete step references untouched block or empty range",
                    });
                }
            }
            PositionStep::BlockSplit {
                old_block_id,
                new_block_id,
                ..
            } => {
                if !is_touched(*old_block_id) || !change_set.inserted_blocks.contains(new_block_id)
                {
                    return Err(EditorError::InconsistentStepMap {
                        detail:
                            "BlockSplit step references untouched source or non-inserted new block",
                    });
                }
            }
            PositionStep::BlockMerge {
                target_id,
                source_id,
                ..
            } => {
                if !is_touched(*target_id) || !change_set.deleted_blocks.contains(source_id) {
                    return Err(EditorError::InconsistentStepMap {
                        detail:
                            "BlockMerge step references untouched target or surviving source block",
                    });
                }
            }
            PositionStep::BlockDelete { deleted_ids, .. } => {
                if deleted_ids.is_empty()
                    || deleted_ids
                        .iter()
                        .any(|id| !change_set.deleted_blocks.contains(id))
                {
                    return Err(EditorError::InconsistentStepMap {
                        detail: "BlockDelete step references block not deleted in ChangeSet",
                    });
                }
            }
        }
    }
    Ok(())
}
