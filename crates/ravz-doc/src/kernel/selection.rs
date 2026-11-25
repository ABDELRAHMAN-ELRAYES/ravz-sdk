use crate::BlockId;

/// Canonical block-addressed text coordinate (`SEL-001`).
///
/// `offset` is a canonical UTF-8 byte offset inside `block_id`'s `RichText` content.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct TextPosition {
    pub block_id: BlockId,
    pub offset: usize,
}

impl TextPosition {
    #[must_use]
    pub const fn new(block_id: BlockId, offset: usize) -> Self {
        Self { block_id, offset }
    }
}

/// Direction of a non-collapsed [`Selection::TextRange`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SelectionDirection {
    Forward,
    Backward,
}

/// Platform-neutral, block-addressed editor selection (`SEL-001`).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub enum Selection {
    #[default]
    None,
    Collapsed(TextPosition),
    TextRange {
        anchor: TextPosition,
        focus: TextPosition,
        direction: SelectionDirection,
    },
    Block(Vec<BlockId>),
}

impl Selection {
    /// Returns all [`BlockId`]s referenced by this selection.
    #[must_use]
    pub fn referenced_blocks(&self) -> Vec<BlockId> {
        match self {
            Self::None => Vec::new(),
            Self::Collapsed(pos) => vec![pos.block_id],
            Self::TextRange { anchor, focus, .. } => {
                if anchor.block_id == focus.block_id {
                    vec![anchor.block_id]
                } else {
                    vec![anchor.block_id, focus.block_id]
                }
            }
            Self::Block(ids) => ids.clone(),
        }
    }

    /// Returns the primary focus [`TextPosition`] if the selection is text-addressed.
    #[must_use]
    pub const fn focus_text_position(&self) -> Option<TextPosition> {
        match self {
            Self::Collapsed(pos) => Some(*pos),
            Self::TextRange { focus, .. } => Some(*focus),
            Self::None | Self::Block(_) => None,
        }
    }

    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        match self {
            Self::None => 8,
            Self::Collapsed(_) => 32,
            Self::TextRange { .. } => 64,
            Self::Block(ids) => 24 + ids.len() * std::mem::size_of::<BlockId>(),
        }
    }
}
