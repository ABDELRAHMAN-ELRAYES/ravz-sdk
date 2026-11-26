use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::hash::{Hash, Hasher};

use crate::richtext::error::RichTextError;
use crate::richtext::marks::MarkSet;
use crate::richtext::unicode::utf16_len;

/// Finite, canonicalized IEEE-754 float wrapper (`-0.0` normalized to `+0.0`; `NaN`/`±Inf` forbidden)
/// enabling deterministic `Eq`, `Ord`, and `Hash` without external crates.
#[derive(Clone, Copy, Debug)]
pub struct FiniteF64(f64);

impl FiniteF64 {
    pub const ZERO: Self = Self(0.0);

    #[must_use]
    pub fn new(value: f64) -> Option<Self> {
        if !value.is_finite() {
            return None;
        }
        Some(Self(if value == 0.0 { 0.0 } else { value }))
    }

    #[must_use]
    pub const fn as_f64(self) -> f64 {
        self.0
    }
}

impl PartialEq for FiniteF64 {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_bits() == other.0.to_bits()
    }
}

impl Eq for FiniteF64 {}

impl PartialOrd for FiniteF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FiniteF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

impl Hash for FiniteF64 {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.to_bits().hash(state);
    }
}

impl fmt::Display for FiniteF64 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = self.0.to_string();
        if !s.contains('.') && !s.contains('e') && !s.contains('E') {
            write!(f, "{s}.0")
        } else {
            f.write_str(&s)
        }
    }
}

/// Canonical UTF-8 sentinel string representing an atomic [`InlineSegment::InlineNode`] (`U+FFFC`).
pub const INLINE_NODE_REPLACEMENT_STR: &str = "\u{FFFC}";
/// Canonical UTF-8 byte width of an atomic [`InlineSegment::InlineNode`] (`3` bytes).
pub const INLINE_NODE_UTF8_LEN: usize = INLINE_NODE_REPLACEMENT_STR.len();
/// Canonical UTF-16 code-unit width of an atomic [`InlineSegment::InlineNode`] (`1` unit).
pub const INLINE_NODE_UTF16_LEN: usize = 1;

/// Canonical UTF-8 byte width of [`InlineSegment::HardBreak`] (`"\n"`, `1` byte).
pub const HARD_BREAK_UTF8_LEN: usize = 1;
/// Canonical UTF-16 code-unit width of [`InlineSegment::HardBreak`] (`1` unit).
pub const HARD_BREAK_UTF16_LEN: usize = 1;

/// Primitive attribute value carried on an [`InlineSegment::InlineNode`].
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InlineAttrValue {
    Bool(bool),
    Int(i64),
    Float(FiniteF64),
    String(String),
}

/// Deterministic sorted attribute map for [`InlineSegment::InlineNode`].
pub type InlineAttrs = BTreeMap<String, InlineAttrValue>;

/// Single inline content unit inside a [`crate::richtext::RichText`] sequence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InlineSegment {
    /// Styled UTF-8 text run.
    Text { text: String, marks: MarkSet },
    /// Explicit line break within a single block (`\n`).
    HardBreak,
    /// Atomic inline node (e.g. mention, inline date, math chip) occupying 1 logical unit (`U+FFFC`).
    InlineNode {
        kind: String,
        attrs: InlineAttrs,
        marks: MarkSet,
    },
}

impl InlineSegment {
    /// Canonical UTF-8 byte length of this segment.
    #[must_use]
    pub fn len_utf8(&self) -> usize {
        match self {
            Self::Text { text, .. } => text.len(),
            Self::HardBreak => HARD_BREAK_UTF8_LEN,
            Self::InlineNode { .. } => INLINE_NODE_UTF8_LEN,
        }
    }

    /// Canonical UTF-16 code-unit length of this segment.
    #[must_use]
    pub fn len_utf16(&self) -> usize {
        match self {
            Self::Text { text, .. } => utf16_len(text),
            Self::HardBreak => HARD_BREAK_UTF16_LEN,
            Self::InlineNode { .. } => INLINE_NODE_UTF16_LEN,
        }
    }

    /// Validates segment invariants (`TXT-NUL-BYTE`, `MarkSet` URLs, and `InlineNode` kind).
    pub fn validate(&self) -> Result<(), RichTextError> {
        match self {
            Self::Text { text, marks } => {
                if let Some(nul_pos) = text.bytes().position(|b| b == 0) {
                    return Err(RichTextError::NulByte { offset: nul_pos });
                }
                marks.validate()
            }
            Self::HardBreak => Ok(()),
            Self::InlineNode { kind, marks, .. } => {
                if kind.trim().is_empty() {
                    return Err(RichTextError::InvalidInlineNode {
                        reason: "inline node kind must not be empty",
                    });
                }
                if let Some(nul_pos) = kind.bytes().position(|b| b == 0) {
                    return Err(RichTextError::NulByte { offset: nul_pos });
                }
                marks.validate()
            }
        }
    }
}
