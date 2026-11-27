use ravz_doc::kernel::{Bias, MappedPosition, PositionMap, TextPosition};
use ravz_doc::{BlockId, Document, PropertyMap};

/// Unique identifier for a transient [`Decoration`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct DecorationId(pub u64);

/// Target anchor of a transient [`Decoration`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DecorationTarget {
    InlineRange {
        block_id: BlockId,
        start: usize,
        end: usize,
        start_bias: Bias,
        end_bias: Bias,
    },
    Block {
        block_id: BlockId,
    },
    /// Zero-width inline widget anchor (e.g. remote cursor or diagnostic marker) at `offset`.
    Widget {
        block_id: BlockId,
        offset: usize,
        bias: Bias,
    },
}

impl DecorationTarget {
    #[must_use]
    pub const fn block_id(&self) -> BlockId {
        match self {
            Self::InlineRange { block_id, .. }
            | Self::Block { block_id }
            | Self::Widget { block_id, .. } => *block_id,
        }
    }
}

/// Pure-data transient visual/diagnostic overlay (search highlights, spellcheck, drop targets).
///
/// Never persisted into `Document` and never recorded in `HistoryStack` (`EXT-002`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Decoration {
    pub id: DecorationId,
    pub kind: String,
    pub target: DecorationTarget,
    pub priority: i32,
    pub attributes: PropertyMap,
}

/// Collection of active transient [`Decoration`]s mapped across commits via [`PositionMap`].
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct DecorationSet {
    items: Vec<Decoration>,
}

impl DecorationSet {
    #[must_use]
    pub const fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn insert(&mut self, decoration: Decoration) {
        self.items.retain(|d| d.id != decoration.id);
        self.items.push(decoration);
    }

    pub fn remove(&mut self, id: DecorationId) -> bool {
        let before = self.items.len();
        self.items.retain(|d| d.id != id);
        self.items.len() != before
    }

    pub fn clear_kind(&mut self, kind: &str) {
        self.items.retain(|d| d.kind != kind);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[must_use]
    pub fn all(&self) -> &[Decoration] {
        &self.items
    }

    #[must_use]
    pub fn for_block(&self, block_id: BlockId) -> Vec<&Decoration> {
        let mut out: Vec<&Decoration> = self
            .items
            .iter()
            .filter(|d| d.target.block_id() == block_id)
            .collect();
        out.sort_by_key(|d| (d.priority, d.id));
        out
    }

    /// Maps every decoration through `map` after a committed transaction, dropping items whose
    /// target blocks were deleted or whose inline ranges collapsed to empty (`EXT-002`).
    pub fn map_through(&mut self, map: &PositionMap, doc: &Document) {
        self.items.retain_mut(|dec| match &mut dec.target {
            DecorationTarget::Block { block_id } => doc.block(*block_id).is_some(),
            DecorationTarget::Widget {
                block_id,
                offset,
                bias,
            } => {
                match map.map_position(TextPosition::new(*block_id, *offset), *bias, doc) {
                    MappedPosition::Alive(mapped) => {
                        *block_id = mapped.block_id;
                        *offset = mapped.offset;
                        true
                    }
                    MappedPosition::Deleted { .. } => false,
                }
            }
            DecorationTarget::InlineRange {
                block_id,
                start,
                end,
                start_bias,
                end_bias,
            } => {
                let was_collapsed = *start == *end;
                let mapped_start =
                    map.map_position(TextPosition::new(*block_id, *start), *start_bias, doc);
                let mapped_end =
                    map.map_position(TextPosition::new(*block_id, *end), *end_bias, doc);
                match (mapped_start, mapped_end) {
                    (MappedPosition::Alive(s), MappedPosition::Alive(e)) => {
                        if s.block_id == e.block_id {
                            if s.offset < e.offset || (was_collapsed && s.offset == e.offset) {
                                *block_id = s.block_id;
                                *start = s.offset;
                                *end = e.offset;
                                true
                            } else {
                                false
                            }
                        } else {
                            // Span was split across two blocks: keep the prefix portion in `s.block_id`.
                            let head_len =
                                doc.block(s.block_id).map_or(0, |b| b.content.len_utf8());
                            if s.offset < head_len {
                                *block_id = s.block_id;
                                *start = s.offset;
                                *end = head_len;
                                true
                            } else {
                                false
                            }
                        }
                    }
                    _ => false,
                }
            }
        });
    }
}
