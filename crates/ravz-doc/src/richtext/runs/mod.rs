//! Canonical normalized rich-text inline runs, attributes, and editing operations.

mod coordinates;
mod ops;
mod segment;
mod text;

pub use segment::{
    FiniteF64, InlineAttrValue, InlineAttrs, InlineSegment, HARD_BREAK_UTF16_LEN,
    HARD_BREAK_UTF8_LEN, INLINE_NODE_REPLACEMENT_STR, INLINE_NODE_UTF16_LEN, INLINE_NODE_UTF8_LEN,
};
pub use text::RichText;
