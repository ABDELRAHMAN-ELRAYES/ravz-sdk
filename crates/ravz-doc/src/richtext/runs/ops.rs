use crate::richtext::error::RichTextError;
use crate::richtext::marks::{Mark, MarkKind, MarkSet};

use super::segment::InlineSegment;
use super::text::RichText;

impl RichText {
    /// Splits `self` at a validated UTF-8 character boundary into `(left, right)`, preserving
    /// overlapping marks on both halves and normalizing each side.
    pub fn split_at(&self, byte_offset: usize) -> Result<(Self, Self), RichTextError> {
        self.ensure_valid_boundary(byte_offset)?;
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut cursor = 0usize;

        for seg in &self.segments {
            let seg_len = seg.len_utf8();
            if cursor + seg_len <= byte_offset {
                left.push(seg.clone());
            } else if cursor >= byte_offset {
                right.push(seg.clone());
            } else if let InlineSegment::Text { text, marks } = seg {
                let local = byte_offset - cursor;
                let head = text
                    .get(..local)
                    .ok_or(RichTextError::InvalidUtf8Boundary {
                        offset: byte_offset,
                        len: self.len_utf8(),
                    })?;
                let tail = text
                    .get(local..)
                    .ok_or(RichTextError::InvalidUtf8Boundary {
                        offset: byte_offset,
                        len: self.len_utf8(),
                    })?;
                left.push(InlineSegment::Text {
                    text: head.to_owned(),
                    marks: marks.clone(),
                });
                right.push(InlineSegment::Text {
                    text: tail.to_owned(),
                    marks: marks.clone(),
                });
            }
            cursor += seg_len;
        }

        let mut left_rt = Self { segments: left };
        let mut right_rt = Self { segments: right };
        left_rt.normalize();
        right_rt.normalize();
        Ok((left_rt, right_rt))
    }

    /// Extracts a normalized sub-slice `start..end` without mutating `self`.
    pub fn slice(&self, start: usize, end: usize) -> Result<Self, RichTextError> {
        self.ensure_valid_range(start, end)?;
        let (_, from_start) = self.split_at(start)?;
        let (middle, _) = from_start.split_at(end - start)?;
        Ok(middle)
    }

    /// Appends `other` onto `self` and normalizes adjacent compatible runs.
    pub fn append(&mut self, other: &Self) {
        self.segments.extend(other.segments.iter().cloned());
        self.normalize();
    }

    /// Inserts `text` with `marks` at `byte_offset` and normalizes.
    pub fn insert_text(
        &mut self,
        byte_offset: usize,
        text: &str,
        mut marks: MarkSet,
    ) -> Result<(), RichTextError> {
        if let Some(nul_pos) = text.bytes().position(|b| b == 0) {
            return Err(RichTextError::NulByte { offset: nul_pos });
        }
        marks.validate()?;
        self.ensure_valid_boundary(byte_offset)?;
        if text.is_empty() {
            return Ok(());
        }
        marks.normalize();
        let (mut left, right) = self.split_at(byte_offset)?;
        left.segments.push(InlineSegment::Text {
            text: text.to_owned(),
            marks,
        });
        left.segments.extend(right.segments);
        left.normalize();
        *self = left;
        Ok(())
    }

    /// Inserts an arbitrary validated [`InlineSegment`] at `byte_offset` and normalizes.
    pub fn insert_segment(
        &mut self,
        byte_offset: usize,
        segment: InlineSegment,
    ) -> Result<(), RichTextError> {
        segment.validate()?;
        self.ensure_valid_boundary(byte_offset)?;
        let (mut left, right) = self.split_at(byte_offset)?;
        left.segments.push(segment);
        left.segments.extend(right.segments);
        left.normalize();
        *self = left;
        Ok(())
    }

    /// Deletes the canonical byte range `start..end`, normalizes `self`, and returns the removed
    /// [`RichText`] slice.
    pub fn delete_range(&mut self, start: usize, end: usize) -> Result<Self, RichTextError> {
        self.ensure_valid_range(start, end)?;
        if start == end {
            return Ok(Self::empty());
        }
        let (mut left, rest) = self.split_at(start)?;
        let (removed, right) = rest.split_at(end - start)?;
        left.append(&right);
        *self = left;
        Ok(removed)
    }

    /// Applies `mark` across the canonical UTF-8 byte range `start..end` and normalizes.
    pub fn apply_mark(
        &mut self,
        start: usize,
        end: usize,
        mark: Mark,
    ) -> Result<(), RichTextError> {
        mark.validate()?;
        self.ensure_valid_range(start, end)?;
        if start == end {
            return Ok(());
        }
        let (mut left, rest) = self.split_at(start)?;
        let (mut middle, right) = rest.split_at(end - start)?;
        for seg in &mut middle.segments {
            match seg {
                InlineSegment::Text { marks, .. } | InlineSegment::InlineNode { marks, .. } => {
                    marks.insert_unchecked(mark.clone());
                }
                InlineSegment::HardBreak => {}
            }
        }
        left.segments.extend(middle.segments);
        left.segments.extend(right.segments);
        left.normalize();
        *self = left;
        Ok(())
    }

    /// Removes any mark of `kind` across the canonical UTF-8 byte range `start..end` and normalizes.
    pub fn remove_mark(
        &mut self,
        start: usize,
        end: usize,
        kind: MarkKind,
    ) -> Result<(), RichTextError> {
        self.ensure_valid_range(start, end)?;
        if start == end {
            return Ok(());
        }
        let (mut left, rest) = self.split_at(start)?;
        let (mut middle, right) = rest.split_at(end - start)?;
        for seg in &mut middle.segments {
            match seg {
                InlineSegment::Text { marks, .. } | InlineSegment::InlineNode { marks, .. } => {
                    marks.remove_kind(kind);
                }
                InlineSegment::HardBreak => {}
            }
        }
        left.segments.extend(middle.segments);
        left.segments.extend(right.segments);
        left.normalize();
        *self = left;
        Ok(())
    }
}
