//! Platform geometry port: hit testing, caret rectangles, selection rectangles, line boxes, and
//! scroll-into-view requests (`§12`, `ADR R04`, `REN-018`).

use std::fmt;

use ravz_doc::{BlockId, Document};

use crate::config::{FixedPx, OffsetUnit};
use crate::error::RenderError;
use crate::ports::measure::{TextMeasureQuery, TextMeasureResult};
use crate::selection::{CaretAffinity, SelectionEndpoint};
use crate::session::RenderEpoch;

/// Explicit visual writing direction of a returned rectangle (`§12.3`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum VisualDirection {
    #[default]
    Ltr,
    Rtl,
}

impl VisualDirection {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ltr => "ltr",
            Self::Rtl => "rtl",
        }
    }
}

/// Visual rectangle in logical editor content space (`origin = top-start` of content area; `§12.3`).
///
/// All dimensions use `Q26.6` [`FixedPx`] (`1/64` logical px, zero floats).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LogicalRect {
    pub x: FixedPx,
    pub y: FixedPx,
    pub width: FixedPx,
    pub height: FixedPx,
    pub direction: VisualDirection,
}

impl LogicalRect {
    pub fn validate(&self) -> Result<(), RenderError> {
        if self.width.raw_64ths() < 0 || self.height.raw_64ths() < 0 {
            return Err(RenderError::InvalidArgument {
                detail: format!(
                    "rectangle width ({}) and height ({}) must be non-negative",
                    self.width, self.height
                ),
            });
        }
        let _ = self
            .x
            .checked_add(self.width)
            .ok_or_else(|| RenderError::InvalidArgument {
                detail: "rectangle x + width overflows FixedPx".to_owned(),
            })?;
        let _ = self
            .y
            .checked_add(self.height)
            .ok_or_else(|| RenderError::InvalidArgument {
                detail: "rectangle y + height overflows FixedPx".to_owned(),
            })?;
        Ok(())
    }

    /// Returns the center point `(cx, cy)` in `FixedPx`.
    #[must_use]
    pub const fn center(&self) -> (FixedPx, FixedPx) {
        let cx = self
            .x
            .raw_64ths()
            .saturating_add(self.width.raw_64ths() / 2);
        let cy = self
            .y
            .raw_64ths()
            .saturating_add(self.height.raw_64ths() / 2);
        (FixedPx(cx), FixedPx(cy))
    }

    #[must_use]
    pub const fn contains_point(&self, px: FixedPx, py: FixedPx) -> bool {
        let x2 = self.x.raw_64ths().saturating_add(self.width.raw_64ths());
        let y2 = self.y.raw_64ths().saturating_add(self.height.raw_64ths());
        px.raw_64ths() >= self.x.raw_64ths()
            && px.raw_64ths() <= x2
            && py.raw_64ths() >= self.y.raw_64ths()
            && py.raw_64ths() <= y2
    }
}

/// Region classification returned by [`GeometryPort::hit_test`] (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum HitRegion {
    Text,
    Gap,
    Island,
}

impl HitRegion {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Gap => "gap",
            Self::Island => "island",
        }
    }
}

/// Point-to-position query (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HitTestQuery {
    pub epoch: RenderEpoch,
    pub x: FixedPx,
    pub y: FixedPx,
    pub unit: OffsetUnit,
}

/// Validated hit-test answer (`§12.2`, `§12.4`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HitTestResult {
    pub epoch: RenderEpoch,
    pub block_id: BlockId,
    pub offset: u32,
    pub unit: OffsetUnit,
    pub affinity: CaretAffinity,
    pub region: HitRegion,
}

impl HitTestResult {
    /// Validates epoch parity (`REN-018`) and unit/grapheme alignment (`REN-010`, `§12.4` rule 6).
    /// Rejects mid-surrogate or mid-grapheme offsets without silent rounding.
    pub fn validate(&self, expected_epoch: RenderEpoch, doc: &Document) -> Result<(), RenderError> {
        if self.epoch != expected_epoch {
            return Err(RenderError::StaleGeometry {
                expected_epoch: expected_epoch.as_u64(),
                actual_epoch: self.epoch.as_u64(),
            });
        }
        let Some(block) = doc.block(self.block_id) else {
            return Err(RenderError::InvalidOffset {
                unit: self.unit,
                offset: self.offset,
                detail: format!("hit test returned non-existent block {}", self.block_id),
            });
        };
        let plain = block.content.to_plain_text();
        let u8_off = self.unit.to_utf8(&plain, self.offset)?;
        if !ravz_doc::richtext::is_grapheme_boundary(&plain, u8_off).unwrap_or(false) {
            return Err(RenderError::InvalidOffset {
                unit: self.unit,
                offset: self.offset,
                detail: format!(
                    "hit test offset {} (utf8={u8_off}) is not a valid grapheme boundary",
                    self.offset
                ),
            });
        }
        Ok(())
    }
}

/// Caret rectangle query (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CaretRectQuery {
    pub epoch: RenderEpoch,
    pub block_id: BlockId,
    pub offset: u32,
    pub unit: OffsetUnit,
    pub affinity: CaretAffinity,
}

/// Selection rectangles query (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SelectionRectsQuery {
    pub epoch: RenderEpoch,
    pub anchor: SelectionEndpoint,
    pub focus: SelectionEndpoint,
    pub unit: OffsetUnit,
}

/// Optional visual line box returned by [`GeometryPort::line_boxes`] (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LineBox {
    pub line_index: u32,
    pub start_offset: u32,
    pub end_offset: u32,
    pub rect: LogicalRect,
}

/// Target of an engine-to-platform [`ScrollRequest`] (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScrollTarget {
    Caret {
        block_id: BlockId,
        offset: u32,
        affinity: CaretAffinity,
    },
    Block {
        block_id: BlockId,
    },
    Range {
        anchor: SelectionEndpoint,
        focus: SelectionEndpoint,
    },
}

/// Alignment policy for [`ScrollRequest`] (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub enum ScrollPolicy {
    #[default]
    Nearest,
    Start,
    Center,
    End,
}

impl ScrollPolicy {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Nearest => "nearest",
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
        }
    }
}

/// Engine-to-platform scroll-into-view descriptor (`§12.2`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScrollRequest {
    pub epoch: RenderEpoch,
    pub target: ScrollTarget,
    pub unit: OffsetUnit,
    pub policy: ScrollPolicy,
    pub margin: FixedPx,
}

/// Pull-query port implemented by platform layout adapters and [`crate::testing::FakeLayout`] (`§12.2`).
///
/// Queries are pure and idempotent (`§12.4` rule 7).
pub trait GeometryPort: fmt::Debug {
    fn hit_test(&self, query: &HitTestQuery) -> Result<HitTestResult, RenderError>;

    fn caret_rect(&self, query: &CaretRectQuery) -> Result<LogicalRect, RenderError>;

    fn selection_rects(&self, query: &SelectionRectsQuery)
        -> Result<Vec<LogicalRect>, RenderError>;

    fn resolve_scroll_offset(
        &self,
        request: &ScrollRequest,
        viewport_y: FixedPx,
        viewport_height: FixedPx,
    ) -> Result<FixedPx, RenderError>;

    fn line_boxes(
        &self,
        _epoch: RenderEpoch,
        block_id: BlockId,
        _unit: OffsetUnit,
    ) -> Result<Vec<LineBox>, RenderError> {
        Err(RenderError::GeometryUnavailable {
            block_raw_id: block_id.as_u128(),
        })
    }

    fn measure_text(&self, _query: &TextMeasureQuery) -> Result<TextMeasureResult, RenderError> {
        Err(RenderError::GeometryUnavailable { block_raw_id: 0 })
    }
}
