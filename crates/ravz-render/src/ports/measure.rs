//! Platform-to-engine measurement push reports and optional text measurement port (`§12.2`, `ADR R04`).

use std::collections::BTreeMap;

use ravz_doc::BlockId;

use crate::config::FixedPx;
use crate::error::RenderError;
use crate::session::RenderEpoch;
use crate::style::StyleSet;

/// Batched height measurement pushed by the platform after native layout (`H-P3`, `ADR R04`).
///
/// Tagged with `epoch` (`REN-018`); reports from an older or mismatched epoch are rejected with
/// `STALE_GEOMETRY`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BlockMetricsReport {
    pub epoch: RenderEpoch,
    pub block_id: BlockId,
    pub content_width: FixedPx,
    pub block_height: FixedPx,
}

impl BlockMetricsReport {
    pub fn validate(&self, current_epoch: RenderEpoch) -> Result<(), RenderError> {
        if self.epoch != current_epoch {
            return Err(RenderError::StaleGeometry {
                expected_epoch: current_epoch.as_u64(),
                actual_epoch: self.epoch.as_u64(),
            });
        }
        if self.content_width.raw_64ths() <= 0 || self.block_height.raw_64ths() < 0 {
            return Err(RenderError::InvalidArgument {
                detail: format!(
                    "invalid block metrics dimensions (width={}, height={})",
                    self.content_width, self.block_height
                ),
            });
        }
        Ok(())
    }
}

/// Optional text-run measurement query (`§12.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TextMeasureQuery {
    pub epoch: RenderEpoch,
    pub text: String,
    pub styles: StyleSet,
    pub max_width: FixedPx,
}

/// Result of [`TextMeasureQuery`] in `Q26.6` [`FixedPx`] logical pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TextMeasureResult {
    pub width: FixedPx,
    pub height: FixedPx,
    pub line_count: u32,
}

/// Epoch-validated store of platform-pushed block heights (`ADR R04`).
#[derive(Clone, Default, Debug)]
pub struct BlockMetricsCache {
    epoch: RenderEpoch,
    content_width: Option<FixedPx>,
    heights: BTreeMap<BlockId, FixedPx>,
}

impl BlockMetricsCache {
    #[must_use]
    pub const fn new(epoch: RenderEpoch) -> Self {
        Self {
            epoch,
            content_width: None,
            heights: BTreeMap::new(),
        }
    }

    pub fn advance_epoch(&mut self, next_epoch: RenderEpoch) {
        self.epoch = next_epoch;
    }

    pub fn record_report(&mut self, report: BlockMetricsReport) -> Result<(), RenderError> {
        report.validate(self.epoch)?;
        if self.content_width != Some(report.content_width) {
            self.heights.clear();
            self.content_width = Some(report.content_width);
        }
        self.heights.insert(report.block_id, report.block_height);
        Ok(())
    }

    pub fn height_of(&self, block_id: BlockId) -> Result<FixedPx, RenderError> {
        self.heights
            .get(&block_id)
            .copied()
            .ok_or(RenderError::GeometryUnavailable {
                block_raw_id: block_id.as_u128(),
            })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.heights.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.heights.is_empty()
    }
}
