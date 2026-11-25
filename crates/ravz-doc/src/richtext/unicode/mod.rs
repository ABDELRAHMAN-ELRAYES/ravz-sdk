//! UTF-8, UTF-16, and UAX #29-aligned extended grapheme boundary translation.

mod grapheme;
mod utf16;

pub use grapheme::{
    ensure_grapheme_boundary, grapheme_boundaries, grapheme_count, is_grapheme_boundary,
    next_grapheme_boundary, prev_grapheme_boundary,
};
pub use utf16::{utf16_len, utf16_to_utf8_offset, utf8_to_utf16_offset, validate_utf8_boundary};
