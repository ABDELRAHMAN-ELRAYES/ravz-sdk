//! `ravz-doc` — Canonical UTF-8 rich-text inline runs, deterministic mark sets, URL safety
//! validation, and explicit UTF-8 ↔ UTF-16 ↔ extended grapheme boundary translation.

pub mod error;
pub mod marks;
pub mod runs;
pub mod unicode;
pub mod url;

pub use error::RichTextError;
pub use marks::{validate_safe_color_token, Mark, MarkKind, MarkSet, MAX_COLOR_TOKEN_BYTES};
pub use runs::{
    FiniteF64, InlineAttrValue, InlineAttrs, InlineSegment, RichText, HARD_BREAK_UTF16_LEN,
    HARD_BREAK_UTF8_LEN, INLINE_NODE_REPLACEMENT_STR, INLINE_NODE_UTF16_LEN, INLINE_NODE_UTF8_LEN,
};
pub use unicode::{
    ensure_grapheme_boundary, grapheme_boundaries, grapheme_count, is_grapheme_boundary,
    next_grapheme_boundary, prev_grapheme_boundary, utf16_len, utf16_to_utf8_offset,
    utf8_to_utf16_offset, validate_utf8_boundary,
};
pub use url::{
    validate_safe_url, validate_url_with_schemes, DEFAULT_ALLOWED_SCHEMES, MAX_URL_BYTES,
};
