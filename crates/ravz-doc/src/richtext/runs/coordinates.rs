use crate::richtext::error::RichTextError;
use crate::richtext::unicode::{
    ensure_grapheme_boundary, grapheme_boundaries, is_grapheme_boundary, next_grapheme_boundary,
    prev_grapheme_boundary, utf16_to_utf8_offset, utf8_to_utf16_offset,
};

use super::segment::InlineSegment;
use super::text::RichText;

impl RichText {
    /// Verifies that `byte_offset` lies on a valid UTF-8 character boundary (`TXT-002`) and
    /// does not split an atomic `InlineNode` (`\u{FFFC}`).
    pub fn ensure_valid_boundary(&self, byte_offset: usize) -> Result<(), RichTextError> {
        let total = self.len_utf8();
        if byte_offset > total {
            return Err(RichTextError::InvalidUtf8Boundary {
                offset: byte_offset,
                len: total,
            });
        }
        let mut cursor = 0usize;
        for seg in &self.segments {
            let seg_len = seg.len_utf8();
            if byte_offset == cursor {
                return Ok(());
            }
            if byte_offset < cursor + seg_len {
                let local = byte_offset - cursor;
                return match seg {
                    InlineSegment::Text { text, .. } => {
                        if text.is_char_boundary(local) {
                            Ok(())
                        } else {
                            Err(RichTextError::InvalidUtf8Boundary {
                                offset: byte_offset,
                                len: total,
                            })
                        }
                    }
                    InlineSegment::HardBreak | InlineSegment::InlineNode { .. } => {
                        Err(RichTextError::InvalidUtf8Boundary {
                            offset: byte_offset,
                            len: total,
                        })
                    }
                };
            }
            cursor += seg_len;
        }
        if byte_offset == cursor {
            Ok(())
        } else {
            Err(RichTextError::InvalidUtf8Boundary {
                offset: byte_offset,
                len: total,
            })
        }
    }

    /// Validates a canonical UTF-8 byte range `start..end`.
    pub fn ensure_valid_range(&self, start: usize, end: usize) -> Result<(), RichTextError> {
        let total = self.len_utf8();
        if start > end || end > total {
            return Err(RichTextError::RangeOutOfBounds {
                start,
                end,
                len: total,
            });
        }
        self.ensure_valid_boundary(start)?;
        self.ensure_valid_boundary(end)?;
        Ok(())
    }

    /// Maps a canonical UTF-8 byte offset across [`InlineSegment`]s to a UTF-16 code-unit offset
    /// without allocating (`TXT-003`).
    pub fn utf8_to_utf16(&self, byte_offset: usize) -> Result<usize, RichTextError> {
        let total = self.len_utf8();
        if byte_offset > total {
            return Err(RichTextError::InvalidUtf8Boundary {
                offset: byte_offset,
                len: total,
            });
        }

        let mut cur_utf8 = 0usize;
        let mut cur_utf16 = 0usize;

        for seg in &self.segments {
            if byte_offset == cur_utf8 {
                return Ok(cur_utf16);
            }
            let seg_utf8 = seg.len_utf8();
            if byte_offset < cur_utf8 + seg_utf8 {
                let local = byte_offset - cur_utf8;
                return match seg {
                    InlineSegment::Text { text, .. } => {
                        let local_u16 = utf8_to_utf16_offset(text, local).map_err(|_| {
                            RichTextError::InvalidUtf8Boundary {
                                offset: byte_offset,
                                len: total,
                            }
                        })?;
                        Ok(cur_utf16 + local_u16)
                    }
                    InlineSegment::HardBreak | InlineSegment::InlineNode { .. } => {
                        Err(RichTextError::InvalidUtf8Boundary {
                            offset: byte_offset,
                            len: total,
                        })
                    }
                };
            }
            cur_utf8 += seg_utf8;
            cur_utf16 += seg.len_utf16();
        }

        if byte_offset == cur_utf8 {
            Ok(cur_utf16)
        } else {
            Err(RichTextError::InvalidUtf8Boundary {
                offset: byte_offset,
                len: total,
            })
        }
    }

    /// Maps a UTF-16 code-unit offset across [`InlineSegment`]s to a canonical UTF-8 byte offset
    /// without allocating (`TXT-003`). Rejects offsets that split a UTF-16 surrogate pair with
    /// `TXT-INVALID-UTF16-OFFSET`.
    pub fn utf16_to_utf8(&self, utf16_offset: usize) -> Result<usize, RichTextError> {
        let mut cur_utf16 = 0usize;
        let mut cur_utf8 = 0usize;

        for seg in &self.segments {
            if utf16_offset == cur_utf16 {
                return Ok(cur_utf8);
            }
            let seg_u16 = seg.len_utf16();
            if utf16_offset < cur_utf16 + seg_u16 {
                let local_u16 = utf16_offset - cur_utf16;
                return match seg {
                    InlineSegment::Text { text, .. } => {
                        let local_u8 = utf16_to_utf8_offset(text, local_u16).map_err(|_| {
                            RichTextError::InvalidUtf16Offset {
                                utf16_offset,
                                utf16_len: self.len_utf16(),
                            }
                        })?;
                        Ok(cur_utf8 + local_u8)
                    }
                    InlineSegment::HardBreak | InlineSegment::InlineNode { .. } => {
                        // Both have `seg_u16 == 1` and `utf16_offset > cur_utf16`, so unreachable.
                        Err(RichTextError::InvalidUtf16Offset {
                            utf16_offset,
                            utf16_len: self.len_utf16(),
                        })
                    }
                };
            }
            cur_utf16 += seg_u16;
            cur_utf8 += seg.len_utf8();
        }

        if utf16_offset == cur_utf16 {
            Ok(cur_utf8)
        } else {
            Err(RichTextError::InvalidUtf16Offset {
                utf16_offset,
                utf16_len: cur_utf16,
            })
        }
    }

    /// Returns all extended grapheme cluster boundaries across the rich-text sequence (`TXT-004`).
    #[must_use]
    pub fn grapheme_boundaries(&self) -> Vec<usize> {
        let plain = self.to_plain_text();
        grapheme_boundaries(&plain)
    }

    /// Checks whether `byte_offset` falls on an extended grapheme boundary (`TXT-004`).
    pub fn is_grapheme_offset(&self, byte_offset: usize) -> Result<bool, RichTextError> {
        self.ensure_valid_boundary(byte_offset)?;
        let plain = self.to_plain_text();
        is_grapheme_boundary(&plain, byte_offset)
    }

    /// Ensures `byte_offset` lies on an extended grapheme cluster boundary (`TXT-004`).
    pub fn ensure_grapheme_offset(&self, byte_offset: usize) -> Result<(), RichTextError> {
        self.ensure_valid_boundary(byte_offset)?;
        let plain = self.to_plain_text();
        ensure_grapheme_boundary(&plain, byte_offset)
    }

    /// Returns the previous extended grapheme boundary before `byte_offset` (`TXT-004`).
    pub fn prev_grapheme_offset(&self, byte_offset: usize) -> Result<Option<usize>, RichTextError> {
        self.ensure_valid_boundary(byte_offset)?;
        let plain = self.to_plain_text();
        prev_grapheme_boundary(&plain, byte_offset)
    }

    /// Returns the next extended grapheme boundary after `byte_offset` (`TXT-004`).
    pub fn next_grapheme_offset(&self, byte_offset: usize) -> Result<Option<usize>, RichTextError> {
        self.ensure_valid_boundary(byte_offset)?;
        let plain = self.to_plain_text();
        next_grapheme_boundary(&plain, byte_offset)
    }
}
