//! Deterministic monospace grid test double implementing [`GeometryPort`] and generating
//! [`BlockMetricsReport`] batches, with soft wrap, islands, and RTL/BiDi visual boxes (`§12.6`).

use std::collections::{BTreeMap, BTreeSet};

use ravz_doc::richtext::grapheme_boundaries;
use ravz_doc::{BlockId, Document};

use crate::config::{FixedPx, OffsetUnit};
use crate::error::RenderError;
use crate::ports::a11y::DirectionHint;
use crate::ports::geometry::{
    CaretRectQuery, GeometryPort, HitRegion, HitTestQuery, HitTestResult, LineBox, LogicalRect,
    ScrollPolicy, ScrollRequest, ScrollTarget, SelectionRectsQuery, VisualDirection,
};
use crate::ports::measure::{BlockMetricsReport, TextMeasureQuery, TextMeasureResult};
use crate::selection::{CaretAffinity, SelectionEndpoint, SelectionView};
use crate::session::RenderEpoch;
use crate::tree::RenderTree;
use crate::views::{SizePolicy, ViewClass, ViewRegistry};

/// Deterministic configuration for [`FakeLayout`] (`§12.6`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FakeLayoutConfig {
    /// Width of one monospace grapheme column in `Q26.6` `FixedPx` (default `8 px` = `512`).
    pub col_width: FixedPx,
    /// Height of one wrapped visual line in `Q26.6` `FixedPx` (default `20 px` = `1280`).
    pub line_height: FixedPx,
    /// Maximum grapheme clusters per visual line before soft-wrapping (`>= 1`, default `40`).
    pub columns_per_line: u32,
    /// Vertical gap between blocks in `Q26.6` `FixedPx` (default `8 px` = `512`).
    pub block_gap: FixedPx,
    /// Default height for intrinsic islands / leaf blocks in `Q26.6` `FixedPx` (default `48 px` = `3072`).
    pub default_island_height: FixedPx,
}

impl Default for FakeLayoutConfig {
    fn default() -> Self {
        Self {
            col_width: FixedPx::from_raw_64ths(8 * 64),
            line_height: FixedPx::from_raw_64ths(20 * 64),
            columns_per_line: 40,
            block_gap: FixedPx::from_raw_64ths(8 * 64),
            default_island_height: FixedPx::from_raw_64ths(48 * 64),
        }
    }
}

#[derive(Clone, Debug)]
struct BlockLayoutEntry {
    block_id: BlockId,
    is_island_or_leaf: bool,
    direction: VisualDirection,
    top_y: FixedPx,
    height: FixedPx,
    plain_text: String,
    /// Grapheme cluster UTF-8 byte boundaries (`len == cluster_count + 1`).
    grapheme_u8: Vec<usize>,
}

/// Deterministic monospace grid [`GeometryPort`] test double (`§12.6` — never exposed outside `testing`).
#[derive(Clone, Debug)]
pub struct FakeLayout {
    cfg: FakeLayoutConfig,
    epoch: RenderEpoch,
    content_width: FixedPx,
    doc_clone: Document,
    views: ViewRegistry,
    unavailable_blocks: BTreeSet<BlockId>,
    entries: Vec<BlockLayoutEntry>,
    by_id: BTreeMap<BlockId, usize>,
}

impl FakeLayout {
    #[must_use]
    pub fn from_tree(
        doc: &Document,
        views: &ViewRegistry,
        tree: &RenderTree,
        cfg: FakeLayoutConfig,
        rtl_overrides: BTreeSet<BlockId>,
        unavailable_blocks: BTreeSet<BlockId>,
    ) -> Self {
        let cols = cfg.columns_per_line.max(1) as i32;
        let content_width = FixedPx::from_raw_64ths(cols.saturating_mul(cfg.col_width.raw_64ths()));
        let mut entries = Vec::new();
        let mut by_id = BTreeMap::new();
        let mut cur_y = FixedPx::ZERO;

        for node in tree.preorder_nodes() {
            let is_rtl = rtl_overrides.contains(&node.id)
                || node.semantics.direction == DirectionHint::Rtl
                || (node.semantics.direction == DirectionHint::Auto
                    && has_rtl_first_strong_char(&node.content.to_canonical_text()));
            let direction = if is_rtl {
                VisualDirection::Rtl
            } else {
                VisualDirection::Ltr
            };

            let plain_text = node.content.to_canonical_text();
            let grapheme_u8 = grapheme_boundaries(&plain_text);
            let cluster_count = grapheme_u8.len().saturating_sub(1);
            let is_island_or_leaf = matches!(
                node.class,
                ViewClass::Island | ViewClass::Leaf | ViewClass::Placeholder
            ) && plain_text.is_empty();

            let height = if is_island_or_leaf {
                match node.island.as_ref().map(|i| i.size_policy) {
                    Some(SizePolicy::Fixed { height_px, .. }) => {
                        FixedPx::from_raw_64ths((height_px as i32).saturating_mul(64))
                    }
                    Some(SizePolicy::Fill { min_height_px }) => {
                        FixedPx::from_raw_64ths((min_height_px.max(16) as i32).saturating_mul(64))
                    }
                    Some(SizePolicy::AspectRatio { num, den }) if num > 0 && den > 0 => {
                        let h =
                            i64::from(content_width.raw_64ths()) * i64::from(den) / i64::from(num);
                        FixedPx::from_raw_64ths(
                            i32::try_from(h).unwrap_or(cfg.default_island_height.raw_64ths()),
                        )
                    }
                    _ => cfg.default_island_height,
                }
            } else {
                let cpl = cfg.columns_per_line.max(1) as usize;
                let lines = if cluster_count == 0 {
                    1usize
                } else {
                    // Notice: if cluster_count is an exact multiple of `cpl`, downstream caret at `cluster_count`
                    // wraps onto line `cluster_count / cpl`, while text cells occupy `(cluster_count + cpl - 1) / cpl` lines.
                    cluster_count.div_ceil(cpl)
                };
                FixedPx::from_raw_64ths((lines as i32).saturating_mul(cfg.line_height.raw_64ths()))
            };

            let idx = entries.len();
            by_id.insert(node.id, idx);
            entries.push(BlockLayoutEntry {
                block_id: node.id,
                is_island_or_leaf,
                direction,
                top_y: cur_y,
                height,
                plain_text,
                grapheme_u8,
            });

            cur_y = FixedPx::from_raw_64ths(
                cur_y
                    .raw_64ths()
                    .saturating_add(height.raw_64ths())
                    .saturating_add(cfg.block_gap.raw_64ths()),
            );
        }

        Self {
            cfg,
            epoch: tree.epoch,
            content_width,
            doc_clone: doc.clone(),
            views: views.clone(),
            unavailable_blocks,
            entries,
            by_id,
        }
    }

    #[must_use]
    pub const fn content_width(&self) -> FixedPx {
        self.content_width
    }

    /// Emits platform-to-engine [`BlockMetricsReport`] push records for all available blocks (`§12.2`).
    #[must_use]
    pub fn generate_metrics_reports(&self) -> Vec<BlockMetricsReport> {
        self.entries
            .iter()
            .filter(|e| !self.unavailable_blocks.contains(&e.block_id))
            .map(|e| BlockMetricsReport {
                epoch: self.epoch,
                block_id: e.block_id,
                content_width: self.content_width,
                block_height: e.height,
            })
            .collect()
    }

    fn check_epoch(&self, query_epoch: RenderEpoch) -> Result<(), RenderError> {
        if query_epoch != self.epoch {
            return Err(RenderError::StaleGeometry {
                expected_epoch: self.epoch.as_u64(),
                actual_epoch: query_epoch.as_u64(),
            });
        }
        Ok(())
    }

    fn entry_for(&self, block_id: BlockId) -> Result<&BlockLayoutEntry, RenderError> {
        if self.unavailable_blocks.contains(&block_id) {
            return Err(RenderError::GeometryUnavailable {
                block_raw_id: block_id.as_u128(),
            });
        }
        let Some(&idx) = self.by_id.get(&block_id) else {
            return Err(RenderError::GeometryUnavailable {
                block_raw_id: block_id.as_u128(),
            });
        };
        Ok(&self.entries[idx])
    }

    fn cell_rect(
        &self,
        entry: &BlockLayoutEntry,
        line: u32,
        col: u32,
        cols_span: u32,
    ) -> LogicalRect {
        let cw = self.cfg.col_width.raw_64ths();
        let lh = self.cfg.line_height.raw_64ths();
        let width = (cols_span as i32).saturating_mul(cw);
        let x = match entry.direction {
            VisualDirection::Ltr => (col as i32).saturating_mul(cw),
            VisualDirection::Rtl => self
                .content_width
                .raw_64ths()
                .saturating_sub(((col + cols_span) as i32).saturating_mul(cw)),
        };
        let y = entry
            .top_y
            .raw_64ths()
            .saturating_add((line as i32).saturating_mul(lh));
        LogicalRect {
            x: FixedPx(x),
            y: FixedPx(y),
            width: FixedPx(width),
            height: FixedPx(lh),
            direction: entry.direction,
        }
    }
}

impl GeometryPort for FakeLayout {
    fn hit_test(&self, query: &HitTestQuery) -> Result<HitTestResult, RenderError> {
        self.check_epoch(query.epoch)?;
        if self.entries.is_empty() {
            return Err(RenderError::GeometryUnavailable { block_raw_id: 0 });
        }

        let py = query.y.raw_64ths();
        let px = query.x.raw_64ths().clamp(0, self.content_width.raw_64ths());

        // Find matching block or gap.
        let mut chosen = &self.entries[0];
        let mut in_gap = false;
        for (i, e) in self.entries.iter().enumerate() {
            let bot = e.top_y.raw_64ths().saturating_add(e.height.raw_64ths());
            if py < e.top_y.raw_64ths() {
                chosen = e;
                in_gap = true;
                break;
            }
            if py < bot {
                chosen = e;
                in_gap = false;
                break;
            }
            if i + 1 == self.entries.len() {
                chosen = e;
                in_gap = true;
            }
        }

        if self.unavailable_blocks.contains(&chosen.block_id) {
            return Err(RenderError::GeometryUnavailable {
                block_raw_id: chosen.block_id.as_u128(),
            });
        }

        if chosen.is_island_or_leaf {
            return Ok(HitTestResult {
                epoch: self.epoch,
                block_id: chosen.block_id,
                offset: 0,
                unit: query.unit,
                affinity: CaretAffinity::Downstream,
                region: if in_gap {
                    HitRegion::Gap
                } else {
                    HitRegion::Island
                },
            });
        }

        let total_clusters = chosen.grapheme_u8.len().saturating_sub(1);
        if total_clusters == 0 {
            return Ok(HitTestResult {
                epoch: self.epoch,
                block_id: chosen.block_id,
                offset: 0,
                unit: query.unit,
                affinity: CaretAffinity::Downstream,
                region: if in_gap {
                    HitRegion::Gap
                } else {
                    HitRegion::Text
                },
            });
        }

        let cpl = self.cfg.columns_per_line.max(1) as usize;
        let lh = self.cfg.line_height.raw_64ths().max(1);
        let cw = self.cfg.col_width.raw_64ths().max(1);
        let rel_y = (py - chosen.top_y.raw_64ths()).max(0);
        let max_line = (total_clusters.saturating_sub(1)) / cpl;
        let line = ((rel_y / lh) as usize).min(max_line);

        let dist_from_start = match chosen.direction {
            VisualDirection::Ltr => px,
            VisualDirection::Rtl => self.content_width.raw_64ths() - px,
        };
        // Round to nearest caret boundary (`(dist + cw/2) / cw`) so caret_rect center (`x`) maps back to exact boundary!
        let boundary_col =
            ((dist_from_start.saturating_add(cw / 2)) / cw).clamp(0, cpl as i32) as usize;
        let line_start_cluster = line * cpl;
        let line_end_cluster = (line_start_cluster + cpl).min(total_clusters);
        let cluster_idx = (line_start_cluster + boundary_col).min(line_end_cluster);

        let affinity = if boundary_col == cpl && cluster_idx < total_clusters {
            CaretAffinity::Upstream
        } else {
            CaretAffinity::Downstream
        };

        let u8_off = chosen.grapheme_u8[cluster_idx];
        let offset = query.unit.from_utf8(&chosen.plain_text, u8_off)?;

        Ok(HitTestResult {
            epoch: self.epoch,
            block_id: chosen.block_id,
            offset,
            unit: query.unit,
            affinity,
            region: if in_gap {
                HitRegion::Gap
            } else {
                HitRegion::Text
            },
        })
    }

    fn caret_rect(&self, query: &CaretRectQuery) -> Result<LogicalRect, RenderError> {
        self.check_epoch(query.epoch)?;
        let entry = self.entry_for(query.block_id)?;
        let caret_width = FixedPx::from_raw_64ths(64); // 1 logical px caret bar

        if entry.is_island_or_leaf {
            let x = match entry.direction {
                VisualDirection::Ltr => FixedPx::ZERO,
                VisualDirection::Rtl => FixedPx(
                    self.content_width
                        .raw_64ths()
                        .saturating_sub(caret_width.raw_64ths()),
                ),
            };
            return Ok(LogicalRect {
                x,
                y: entry.top_y,
                width: caret_width,
                height: entry.height,
                direction: entry.direction,
            });
        }

        let u8_off = query.unit.to_utf8(&entry.plain_text, query.offset)?;
        let Ok(cluster_idx) = entry.grapheme_u8.binary_search(&u8_off) else {
            return Err(RenderError::InvalidOffset {
                unit: query.unit,
                offset: query.offset,
                detail: "caret_rect offset is not on a grapheme boundary".to_owned(),
            });
        };

        let cpl = self.cfg.columns_per_line.max(1) as usize;
        let total_clusters = entry.grapheme_u8.len().saturating_sub(1);
        let (line, col) = if cluster_idx == 0 {
            (0usize, 0usize)
        } else if cluster_idx % cpl == 0
            && (query.affinity == CaretAffinity::Upstream || cluster_idx == total_clusters)
        {
            // End of wrapped visual line `(cluster_idx / cpl) - 1` at column `cpl`!
            ((cluster_idx / cpl) - 1, cpl)
        } else {
            (cluster_idx / cpl, cluster_idx % cpl)
        };

        let cw = self.cfg.col_width.raw_64ths();
        let lh = self.cfg.line_height.raw_64ths();
        let x_edge = match entry.direction {
            VisualDirection::Ltr => (col as i32).saturating_mul(cw),
            VisualDirection::Rtl => self
                .content_width
                .raw_64ths()
                .saturating_sub((col as i32).saturating_mul(cw))
                .saturating_sub(caret_width.raw_64ths()),
        };
        let y = entry
            .top_y
            .raw_64ths()
            .saturating_add((line as i32).saturating_mul(lh));

        Ok(LogicalRect {
            x: FixedPx(x_edge.max(0)),
            y: FixedPx(y),
            width: caret_width,
            height: FixedPx(lh),
            direction: entry.direction,
        })
    }

    fn selection_rects(
        &self,
        query: &SelectionRectsQuery,
    ) -> Result<Vec<LogicalRect>, RenderError> {
        self.check_epoch(query.epoch)?;
        let sel_view = SelectionView::Range {
            anchor: query.anchor,
            focus: query.focus,
            direction: ravz_doc::kernel::SelectionDirection::Forward,
        };
        let limits = crate::config::RenderLimits::default();
        let frags = sel_view.fragments(&self.doc_clone, &self.views, query.unit, &limits)?;

        let mut rects = Vec::new();
        let cpl = self.cfg.columns_per_line.max(1) as usize;

        for frag_res in frags {
            let frag = frag_res?;
            let entry = self.entry_for(frag.block_id)?;
            if entry.is_island_or_leaf {
                rects.push(LogicalRect {
                    x: FixedPx::ZERO,
                    y: entry.top_y,
                    width: self.content_width,
                    height: entry.height,
                    direction: entry.direction,
                });
                continue;
            }
            if frag.start == frag.end {
                continue;
            }
            let s_u8 = query.unit.to_utf8(&entry.plain_text, frag.start)?;
            let e_u8 = query.unit.to_utf8(&entry.plain_text, frag.end)?;
            let s_cl =
                entry
                    .grapheme_u8
                    .binary_search(&s_u8)
                    .map_err(|_| RenderError::InvalidOffset {
                        unit: query.unit,
                        offset: frag.start,
                        detail: "selection start mid-grapheme".to_owned(),
                    })?;
            let e_cl =
                entry
                    .grapheme_u8
                    .binary_search(&e_u8)
                    .map_err(|_| RenderError::InvalidOffset {
                        unit: query.unit,
                        offset: frag.end,
                        detail: "selection end mid-grapheme".to_owned(),
                    })?;

            let mut cur_cl = s_cl;
            while cur_cl < e_cl {
                let line = cur_cl / cpl;
                let line_end_cl = ((line + 1) * cpl).min(e_cl);
                let col_start = cur_cl % cpl;
                let span_cols = line_end_cl - cur_cl;
                rects.push(self.cell_rect(entry, line as u32, col_start as u32, span_cols as u32));
                cur_cl = line_end_cl;
            }
        }
        Ok(rects)
    }

    fn resolve_scroll_offset(
        &self,
        request: &ScrollRequest,
        viewport_y: FixedPx,
        viewport_height: FixedPx,
    ) -> Result<FixedPx, RenderError> {
        self.check_epoch(request.epoch)?;
        let target_rect = match request.target {
            ScrollTarget::Caret {
                block_id,
                offset,
                affinity,
            } => self.caret_rect(&CaretRectQuery {
                epoch: request.epoch,
                block_id,
                offset,
                unit: request.unit,
                affinity,
            })?,
            ScrollTarget::Block { block_id } => {
                let entry = self.entry_for(block_id)?;
                LogicalRect {
                    x: FixedPx::ZERO,
                    y: entry.top_y,
                    width: self.content_width,
                    height: entry.height,
                    direction: entry.direction,
                }
            }
            ScrollTarget::Range {
                anchor: SelectionEndpoint { block_id, offset },
                ..
            } => self.caret_rect(&CaretRectQuery {
                epoch: request.epoch,
                block_id,
                offset,
                unit: request.unit,
                affinity: CaretAffinity::Downstream,
            })?,
        };

        let top = target_rect
            .y
            .raw_64ths()
            .saturating_sub(request.margin.raw_64ths())
            .max(0);
        let bottom = target_rect
            .y
            .raw_64ths()
            .saturating_add(target_rect.height.raw_64ths())
            .saturating_add(request.margin.raw_64ths());
        let vp_top = viewport_y.raw_64ths().max(0);
        let vp_h = viewport_height.raw_64ths().max(1);
        let vp_bot = vp_top.saturating_add(vp_h);

        let next_scroll = match request.policy {
            ScrollPolicy::Start => top,
            ScrollPolicy::End => bottom.saturating_sub(vp_h).max(0),
            ScrollPolicy::Center => {
                let mid = target_rect
                    .y
                    .raw_64ths()
                    .saturating_add(target_rect.height.raw_64ths() / 2);
                mid.saturating_sub(vp_h / 2).max(0)
            }
            ScrollPolicy::Nearest => {
                if top < vp_top {
                    top
                } else if bottom > vp_bot {
                    bottom.saturating_sub(vp_h).max(0)
                } else {
                    vp_top
                }
            }
        };
        Ok(FixedPx(next_scroll))
    }

    fn line_boxes(
        &self,
        epoch: RenderEpoch,
        block_id: BlockId,
        unit: OffsetUnit,
    ) -> Result<Vec<LineBox>, RenderError> {
        self.check_epoch(epoch)?;
        let entry = self.entry_for(block_id)?;
        let total = entry.grapheme_u8.len().saturating_sub(1);
        let cpl = self.cfg.columns_per_line.max(1) as usize;
        if total == 0 {
            return Ok(vec![LineBox {
                line_index: 0,
                start_offset: 0,
                end_offset: 0,
                rect: self.cell_rect(entry, 0, 0, 0),
            }]);
        }
        let lines = total.div_ceil(cpl);
        let mut out = Vec::with_capacity(lines);
        for l in 0..lines {
            let s_cl = l * cpl;
            let e_cl = ((l + 1) * cpl).min(total);
            let s_off = unit.from_utf8(&entry.plain_text, entry.grapheme_u8[s_cl])?;
            let e_off = unit.from_utf8(&entry.plain_text, entry.grapheme_u8[e_cl])?;
            out.push(LineBox {
                line_index: l as u32,
                start_offset: s_off,
                end_offset: e_off,
                rect: self.cell_rect(entry, l as u32, 0, (e_cl - s_cl) as u32),
            });
        }
        Ok(out)
    }

    fn measure_text(&self, query: &TextMeasureQuery) -> Result<TextMeasureResult, RenderError> {
        self.check_epoch(query.epoch)?;
        let clusters = grapheme_boundaries(&query.text).len().saturating_sub(1);
        let cw = self.cfg.col_width.raw_64ths().max(1);
        let max_cols = (query.max_width.raw_64ths() / cw).max(1) as usize;
        let lines = if clusters == 0 {
            1usize
        } else {
            clusters.div_ceil(max_cols)
        };
        let used_cols = if lines == 1 { clusters } else { max_cols };
        Ok(TextMeasureResult {
            width: FixedPx((used_cols as i32).saturating_mul(cw)),
            height: FixedPx((lines as i32).saturating_mul(self.cfg.line_height.raw_64ths())),
            line_count: lines as u32,
        })
    }
}

fn has_rtl_first_strong_char(s: &str) -> bool {
    for ch in s.chars() {
        let cp = ch as u32;
        if (0x0590..=0x08FF).contains(&cp)
            || (0xFB1D..=0xFDFF).contains(&cp)
            || (0xFE70..=0xFEFF).contains(&cp)
        {
            return true;
        }
        if ch.is_alphabetic() {
            return false;
        }
    }
    false
}
