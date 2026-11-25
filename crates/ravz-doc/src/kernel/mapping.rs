use crate::{BlockId, BlockRegistry, Document, TextCapability};

use crate::kernel::selection::{Selection, TextPosition};

/// Associativity bias when mapping a cursor or anchor positioned exactly at an insertion point.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bias {
    Before,
    After,
}

/// Single ordered mapping delta recorded during transaction execution.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PositionStep {
    TextInsert {
        block_id: BlockId,
        offset: usize,
        len: usize,
    },
    TextDelete {
        block_id: BlockId,
        start: usize,
        end: usize,
    },
    BlockSplit {
        old_block_id: BlockId,
        offset: usize,
        new_block_id: BlockId,
    },
    BlockMerge {
        target_id: BlockId,
        source_id: BlockId,
        target_prev_len: usize,
    },
    BlockDelete {
        deleted_ids: Vec<BlockId>,
        fallback: Option<TextPosition>,
    },
}

/// Result of mapping a [`TextPosition`] across a [`PositionMap`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MappedPosition {
    Alive(TextPosition),
    Deleted { fallback: Option<TextPosition> },
}

impl MappedPosition {
    #[must_use]
    pub const fn into_option(self) -> Option<TextPosition> {
        match self {
            Self::Alive(pos) => Some(pos),
            Self::Deleted { fallback } => fallback,
        }
    }
}

/// Ordered sequence of position mapping steps emitted by a committed transaction (`MAP-001`).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct PositionMap {
    steps: Vec<PositionStep>,
}

impl PositionMap {
    #[must_use]
    pub const fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub fn push(&mut self, step: PositionStep) {
        self.steps.push(step);
    }

    #[must_use]
    pub fn steps(&self) -> &[PositionStep] {
        &self.steps
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Maps `pos` across all steps in order and clamps to a valid UTF-8 `char` boundary inside `doc`
    /// (`MAP-001`).
    #[must_use]
    pub fn map_position(&self, pos: TextPosition, bias: Bias, doc: &Document) -> MappedPosition {
        let mut current = pos;

        for step in &self.steps {
            match step {
                PositionStep::TextInsert {
                    block_id,
                    offset,
                    len,
                } => {
                    if current.block_id == *block_id {
                        let shift = match bias {
                            Bias::Before => current.offset > *offset,
                            Bias::After => current.offset >= *offset,
                        };
                        if shift {
                            current.offset = current.offset.saturating_add(*len);
                        }
                    }
                }
                PositionStep::TextDelete {
                    block_id,
                    start,
                    end,
                } => {
                    if current.block_id == *block_id && current.offset > *start {
                        if current.offset <= *end {
                            current.offset = *start;
                        } else {
                            current.offset = current.offset.saturating_sub(end - start);
                        }
                    }
                }
                PositionStep::BlockSplit {
                    old_block_id,
                    offset,
                    new_block_id,
                } => {
                    if current.block_id == *old_block_id {
                        let move_to_new = match bias {
                            Bias::Before => current.offset > *offset,
                            Bias::After => current.offset >= *offset,
                        };
                        if move_to_new {
                            current.block_id = *new_block_id;
                            current.offset = current.offset.saturating_sub(*offset);
                        }
                    }
                }
                PositionStep::BlockMerge {
                    target_id,
                    source_id,
                    target_prev_len,
                } => {
                    if current.block_id == *source_id {
                        current.block_id = *target_id;
                        current.offset = current.offset.saturating_add(*target_prev_len);
                    }
                }
                PositionStep::BlockDelete {
                    deleted_ids,
                    fallback,
                } => {
                    if deleted_ids.contains(&current.block_id) {
                        let clamped_fb = fallback.and_then(|fb| clamp_to_doc(fb, doc));
                        return MappedPosition::Deleted {
                            fallback: clamped_fb,
                        };
                    }
                }
            }
        }

        match clamp_to_doc(current, doc) {
            Some(valid) => MappedPosition::Alive(valid),
            None => MappedPosition::Deleted { fallback: None },
        }
    }

    /// Maps an editor [`Selection`] across this [`PositionMap`], guaranteeing every surviving
    /// coordinate addresses an existing block and valid UTF-8 `char` boundary (`MAP-001`).
    #[must_use]
    pub fn map_selection(
        &self,
        sel: &Selection,
        doc: &Document,
        registry: &BlockRegistry,
    ) -> Selection {
        match sel {
            Selection::None => Selection::None,
            Selection::Collapsed(pos) => {
                match self.map_position(*pos, Bias::After, doc).into_option() {
                    Some(mapped) => selection_for_block(mapped, doc, registry),
                    None => fallback_selection_in_doc(doc, registry),
                }
            }
            Selection::TextRange {
                anchor,
                focus,
                direction,
            } => {
                let mapped_anchor = self.map_position(*anchor, Bias::Before, doc).into_option();
                let mapped_focus = self.map_position(*focus, Bias::After, doc).into_option();
                match (mapped_anchor, mapped_focus) {
                    (Some(a), Some(f))
                        if is_text_capable(a.block_id, doc, registry)
                            && is_text_capable(f.block_id, doc, registry) =>
                    {
                        if a == f {
                            Selection::Collapsed(a)
                        } else {
                            Selection::TextRange {
                                anchor: a,
                                focus: f,
                                direction: *direction,
                            }
                        }
                    }
                    (Some(p), _) | (_, Some(p)) => selection_for_block(p, doc, registry),
                    (None, None) => fallback_selection_in_doc(doc, registry),
                }
            }
            Selection::Block(ids) => {
                let surviving: Vec<BlockId> = ids
                    .iter()
                    .copied()
                    .filter(|id| doc.block(*id).is_some())
                    .collect();
                if surviving.is_empty() {
                    fallback_selection_in_doc(doc, registry)
                } else {
                    Selection::Block(surviving)
                }
            }
        }
    }
}

fn clamp_to_doc(pos: TextPosition, doc: &Document) -> Option<TextPosition> {
    let block = doc.block(pos.block_id)?;
    let plain = block.content.to_plain_text();
    let mut off = pos.offset.min(plain.len());
    while off > 0 && !plain.is_char_boundary(off) {
        off -= 1;
    }
    // Also ensure we do not land inside a 3-byte atomic InlineNode (`\u{FFFC}`).
    while off > 0 && block.content.ensure_valid_boundary(off).is_err() {
        off -= 1;
    }
    Some(TextPosition::new(pos.block_id, off))
}

fn is_text_capable(block_id: BlockId, doc: &Document, registry: &BlockRegistry) -> bool {
    doc.block(block_id)
        .and_then(|b| registry.get(&b.block_type))
        .is_some_and(|def| def.text_capability != TextCapability::None)
}

fn selection_for_block(pos: TextPosition, doc: &Document, registry: &BlockRegistry) -> Selection {
    if is_text_capable(pos.block_id, doc, registry) {
        Selection::Collapsed(pos)
    } else if doc.block(pos.block_id).is_some() {
        Selection::Block(vec![pos.block_id])
    } else {
        fallback_selection_in_doc(doc, registry)
    }
}

fn fallback_selection_in_doc(doc: &Document, registry: &BlockRegistry) -> Selection {
    for id in doc.traverse_preorder() {
        if is_text_capable(id, doc, registry) {
            return Selection::Collapsed(TextPosition::new(id, 0));
        }
    }
    if let Some(&first_id) = doc.root_block_ids().first() {
        Selection::Block(vec![first_id])
    } else {
        Selection::None
    }
}

/// Computes the nearest surviving adjacent text position (or surviving neighbor block) BEFORE
/// `target_id` is removed from `doc`.
#[must_use]
pub fn compute_delete_fallback(
    doc: &Document,
    deleting_ids: &[BlockId],
    primary_id: BlockId,
) -> Option<TextPosition> {
    let order = doc.traverse_preorder();
    let pos = order.iter().position(|&id| id == primary_id)?;

    // Prefer previous surviving block in pre-order (cursor at its end), else next surviving block (offset 0).
    for &prev_id in order[..pos].iter().rev() {
        if !deleting_ids.contains(&prev_id) {
            let len = doc.block(prev_id).map_or(0, |b| b.content.len_utf8());
            return Some(TextPosition::new(prev_id, len));
        }
    }
    for &next_id in &order[pos + 1..] {
        if !deleting_ids.contains(&next_id) {
            return Some(TextPosition::new(next_id, 0));
        }
    }
    None
}
