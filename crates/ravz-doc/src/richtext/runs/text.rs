use crate::richtext::error::RichTextError;
use crate::richtext::marks::MarkSet;

use super::segment::{InlineSegment, INLINE_NODE_REPLACEMENT_STR};

/// Canonical normalized rich-text sequence for text-bearing document blocks.
///
/// ### Normalization Invariants (`TXT-001`)
/// 1. Empty `InlineSegment::Text` segments are pruned.
/// 2. Every `MarkSet` is sorted and deduplicated by `MarkKind`.
/// 3. Adjacent `InlineSegment::Text` segments with equal `MarkSet` are merged.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct RichText {
    pub(super) segments: Vec<InlineSegment>,
}

impl RichText {
    /// Creates an empty [`RichText`].
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// Creates an unstyled [`RichText`] from plain UTF-8 text.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        let text = text.into();
        if text.is_empty() {
            Self::empty()
        } else {
            Self {
                segments: vec![InlineSegment::Text {
                    text,
                    marks: MarkSet::new(),
                }],
            }
        }
    }

    /// Constructs a validated unstyled [`RichText`], rejecting NUL bytes (`TXT-NUL-BYTE`).
    pub fn try_plain(text: impl Into<String>) -> Result<Self, RichTextError> {
        let rt = Self::plain(text);
        rt.validate()?;
        Ok(rt)
    }

    /// Constructs a validated, canonically normalized [`RichText`] from arbitrary segments.
    pub fn from_segments(segments: Vec<InlineSegment>) -> Result<Self, RichTextError> {
        let mut rt = Self { segments };
        rt.normalize();
        rt.validate()?;
        Ok(rt)
    }

    /// Returns the canonical slice of normalized [`InlineSegment`]s.
    #[must_use]
    pub fn segments(&self) -> &[InlineSegment] {
        &self.segments
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// Total canonical UTF-8 byte length across all segments (`HardBreak` = 1, `InlineNode` = 3).
    #[must_use]
    pub fn len_utf8(&self) -> usize {
        self.segments.iter().map(InlineSegment::len_utf8).sum()
    }

    /// Total UTF-16 code-unit length across all segments (`HardBreak` = 1, `InlineNode` = 1).
    #[must_use]
    pub fn len_utf16(&self) -> usize {
        self.segments.iter().map(InlineSegment::len_utf16).sum()
    }

    /// Projects the rich-text sequence into its canonical UTF-8 string (`\n` for `HardBreak`,
    /// `\u{FFFC}` for `InlineNode`).
    #[must_use]
    pub fn to_plain_text(&self) -> String {
        let mut out = String::with_capacity(self.len_utf8());
        for seg in &self.segments {
            match seg {
                InlineSegment::Text { text, .. } => out.push_str(text),
                InlineSegment::HardBreak => out.push('\n'),
                InlineSegment::InlineNode { .. } => out.push_str(INLINE_NODE_REPLACEMENT_STR),
            }
        }
        out
    }

    /// Returns `true` if this value contains no marks and no `InlineNode`s (permitted for
    /// `TextCapability::PlainText` blocks such as `core.code`).
    #[must_use]
    pub fn is_plain_text_compatible(&self) -> bool {
        self.segments.iter().all(|seg| match seg {
            InlineSegment::Text { marks, .. } => marks.is_empty(),
            InlineSegment::HardBreak => true,
            InlineSegment::InlineNode { .. } => false,
        })
    }

    /// Ensures this value satisfies `TextCapability::PlainText`.
    pub fn validate_plain_text_only(&self) -> Result<(), RichTextError> {
        for seg in &self.segments {
            match seg {
                InlineSegment::Text { marks, .. } if !marks.is_empty() => {
                    return Err(RichTextError::PlainTextViolation {
                        reason: "plain-text blocks cannot contain inline formatting marks",
                    });
                }
                InlineSegment::InlineNode { .. } => {
                    return Err(RichTextError::PlainTextViolation {
                        reason: "plain-text blocks cannot contain inline nodes",
                    });
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Strips all formatting marks and converts `HardBreak`s into literal `\n` characters,
    /// dropping `InlineNode`s, producing a single normalized plain-text run.
    #[must_use]
    pub fn into_plain_text_runs(&self) -> Self {
        let mut plain = String::with_capacity(self.len_utf8());
        for seg in &self.segments {
            match seg {
                InlineSegment::Text { text, .. } => plain.push_str(text),
                InlineSegment::HardBreak => plain.push('\n'),
                InlineSegment::InlineNode { .. } => {}
            }
        }
        Self::plain(plain)
    }

    /// Checks whether `self` satisfies all normalization invariants (`TXT-001`).
    #[must_use]
    pub fn is_normalized(&self) -> bool {
        for (idx, seg) in self.segments.iter().enumerate() {
            match seg {
                InlineSegment::Text { text, marks } => {
                    if text.is_empty() || !marks.is_normalized() {
                        return false;
                    }
                    if let Some(InlineSegment::Text {
                        marks: next_marks, ..
                    }) = self.segments.get(idx + 1)
                    {
                        if marks == next_marks {
                            return false;
                        }
                    }
                }
                InlineSegment::HardBreak => {}
                InlineSegment::InlineNode { marks, .. } => {
                    if !marks.is_normalized() {
                        return false;
                    }
                }
            }
        }
        true
    }

    /// Enforces `TXT-001` canonical normalization in place:
    /// drops empty text runs, normalizes mark sets, and merges adjacent identical-mark text runs.
    pub fn normalize(&mut self) {
        let raw = std::mem::take(&mut self.segments);
        let mut merged: Vec<InlineSegment> = Vec::with_capacity(raw.len());

        for seg in raw {
            match seg {
                InlineSegment::Text { text, mut marks } => {
                    if text.is_empty() {
                        continue;
                    }
                    marks.normalize();
                    if let Some(InlineSegment::Text {
                        text: prev_text,
                        marks: prev_marks,
                    }) = merged.last_mut()
                    {
                        if prev_marks == &marks {
                            prev_text.push_str(&text);
                            continue;
                        }
                    }
                    merged.push(InlineSegment::Text { text, marks });
                }
                InlineSegment::HardBreak => merged.push(InlineSegment::HardBreak),
                InlineSegment::InlineNode {
                    kind,
                    attrs,
                    mut marks,
                } => {
                    marks.normalize();
                    merged.push(InlineSegment::InlineNode { kind, attrs, marks });
                }
            }
        }

        self.segments = merged;
    }

    /// Validates all segments and marks.
    pub fn validate(&self) -> Result<(), RichTextError> {
        for seg in &self.segments {
            seg.validate()?;
        }
        Ok(())
    }
}
