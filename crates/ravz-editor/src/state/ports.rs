//! External ports consumed by [`crate::EditorEngine`]: privacy-safe [`TelemetryPort`],
//! fire-and-forget [`CommitSink`], and narrow visual [`LayoutQuery`] (`ADR-E13`).

use std::collections::HashSet;
use std::fmt;

use ravz_doc::kernel::{ChangeSet, Operation, Selection, TextPosition, TransactionOrigin};
use ravz_doc::{BlockId, Document};

/// Diagnostic telemetry events emitted by [`crate::EditorEngine`].
///
/// **Privacy invariant:** Variants carry ONLY block IDs, numeric offsets/counts, and static codes—
/// NEVER user document text or rich-text content.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TelemetryEvent {
    SelectionRepaired {
        block_id: u128,
        raw_offset: usize,
        snapped_offset: usize,
    },
    PendingDropped {
        count: usize,
    },
    CompositionCancelled {
        block_id: u128,
        reason: &'static str,
    },
    RemoteQueueOverflow {
        limit: usize,
    },
    HistoryTrimmed {
        dropped_groups: usize,
    },
    UnhandledIntent {
        intent_kind: &'static str,
    },
    SubscriberDeferredOverflow {
        limit: usize,
    },
    CommitSinkError {
        code: &'static str,
    },
}

/// Port receiving privacy-safe [`TelemetryEvent`] diagnostics.
pub trait TelemetryPort: Send + fmt::Debug {
    fn emit(&mut self, event: &TelemetryEvent);
}

/// Default no-op [`TelemetryPort`].
#[derive(Clone, Copy, Default, Debug)]
pub struct NoopTelemetry;

impl TelemetryPort for NoopTelemetry {
    fn emit(&mut self, _event: &TelemetryEvent) {}
}

/// Serializable commit record emitted to an optional [`CommitSink`] after every committed mutation.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommitEntry {
    pub revision: u64,
    pub tx_id: u64,
    pub origin: TransactionOrigin,
    pub forward_ops: Vec<Operation>,
    pub inverse_ops: Vec<Operation>,
    pub change_set: ChangeSet,
    pub selection_before: Selection,
    pub selection_after: Selection,
    pub timestamp_ms: u64,
}

/// Fire-and-forget receiver of committed [`CommitEntry`] records.
///
/// Errors returned by [`Self::on_commit`] never roll back a committed transaction; instead they are
/// reported via [`TelemetryEvent::CommitSinkError`].
pub trait CommitSink: Send + fmt::Debug {
    fn on_commit(&mut self, entry: &CommitEntry) -> Result<(), &'static str>;
}

/// Horizontal goal column (in grapheme columns) preserved across consecutive vertical caret moves.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GoalColumn(pub usize);

/// Line edge queried via [`LayoutQuery::line_boundary`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum LineEdge {
    Start,
    End,
}

/// Vertical caret step direction queried via [`LayoutQuery::vertical_step`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum VerticalDir {
    Up,
    Down,
}

/// Visual horizontal step direction queried via [`LayoutQuery::visual_step`] (BiDi/RTL aware).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum VisualDir {
    Left,
    Right,
}

/// Narrow layout port answering visual line-wrapping and BiDi/RTL questions that pure logical text
/// cannot resolve without platform typography (`ADR-E13`).
pub trait LayoutQuery: Send + fmt::Debug {
    fn line_boundary(
        &self,
        doc: &Document,
        pos: TextPosition,
        edge: LineEdge,
    ) -> Option<TextPosition>;

    fn vertical_step(
        &self,
        doc: &Document,
        pos: TextPosition,
        dir: VerticalDir,
        goal: Option<GoalColumn>,
    ) -> Option<(TextPosition, GoalColumn)>;

    fn visual_step(
        &self,
        doc: &Document,
        pos: TextPosition,
        dir: VisualDir,
    ) -> Option<TextPosition>;
}

/// Deterministic fixed-column fake [`LayoutQuery`] for headless testing of wrapped lines, goal
/// column retention, and right-to-left (`RTL`) visual arrow inversion.
#[derive(Clone, Debug)]
pub struct FixedWidthFakeLayout {
    pub columns_per_line: usize,
    pub rtl_blocks: HashSet<BlockId>,
}

impl FixedWidthFakeLayout {
    #[must_use]
    pub fn new(columns_per_line: usize) -> Self {
        Self {
            columns_per_line: columns_per_line.max(1),
            rtl_blocks: HashSet::new(),
        }
    }

    pub fn mark_rtl(&mut self, block_id: BlockId) {
        self.rtl_blocks.insert(block_id);
    }
}

impl LayoutQuery for FixedWidthFakeLayout {
    fn line_boundary(
        &self,
        doc: &Document,
        pos: TextPosition,
        edge: LineEdge,
    ) -> Option<TextPosition> {
        let block = doc.block(pos.block_id)?;
        let bounds = grapheme_offsets(&block.content);
        let idx = bounds
            .binary_search(&pos.offset)
            .unwrap_or_else(|i| i.saturating_sub(1));
        let line_start_idx = (idx / self.columns_per_line) * self.columns_per_line;
        let target_idx = match edge {
            LineEdge::Start => line_start_idx,
            LineEdge::End => {
                (line_start_idx + self.columns_per_line).min(bounds.len().saturating_sub(1))
            }
        };
        bounds
            .get(target_idx)
            .copied()
            .map(|off| TextPosition::new(pos.block_id, off))
    }

    fn vertical_step(
        &self,
        doc: &Document,
        pos: TextPosition,
        dir: VerticalDir,
        goal: Option<GoalColumn>,
    ) -> Option<(TextPosition, GoalColumn)> {
        let block = doc.block(pos.block_id)?;
        let bounds = grapheme_offsets(&block.content);
        let idx = bounds
            .binary_search(&pos.offset)
            .unwrap_or_else(|i| i.saturating_sub(1));
        let line = idx / self.columns_per_line;
        let col = goal.map_or(idx % self.columns_per_line, |g| g.0);
        let total_clusters = bounds.len().saturating_sub(1);
        let max_line = total_clusters / self.columns_per_line;

        match dir {
            VerticalDir::Up => {
                if line > 0 {
                    let prev_line = line - 1;
                    let target_idx = (prev_line * self.columns_per_line + col).min(total_clusters);
                    return Some((
                        TextPosition::new(pos.block_id, bounds[target_idx]),
                        GoalColumn(col),
                    ));
                }
                let order = doc.traverse_preorder();
                let cur_pos = order.iter().position(|&id| id == pos.block_id)?;
                for &prev_id in order[..cur_pos].iter().rev() {
                    if let Some(pb) = doc.block(prev_id) {
                        let pbounds = grapheme_offsets(&pb.content);
                        let ptotal = pbounds.len().saturating_sub(1);
                        let plast_line = ptotal / self.columns_per_line;
                        let target_idx = (plast_line * self.columns_per_line + col).min(ptotal);
                        return Some((
                            TextPosition::new(prev_id, pbounds[target_idx]),
                            GoalColumn(col),
                        ));
                    }
                }
                None
            }
            VerticalDir::Down => {
                if line < max_line {
                    let next_line = line + 1;
                    let target_idx = (next_line * self.columns_per_line + col).min(total_clusters);
                    return Some((
                        TextPosition::new(pos.block_id, bounds[target_idx]),
                        GoalColumn(col),
                    ));
                }
                let order = doc.traverse_preorder();
                let cur_pos = order.iter().position(|&id| id == pos.block_id)?;
                for &next_id in &order[cur_pos + 1..] {
                    if let Some(nb) = doc.block(next_id) {
                        let nbounds = grapheme_offsets(&nb.content);
                        let ntotal = nbounds.len().saturating_sub(1);
                        let target_idx = col.min(ntotal);
                        return Some((
                            TextPosition::new(next_id, nbounds[target_idx]),
                            GoalColumn(col),
                        ));
                    }
                }
                None
            }
        }
    }

    fn visual_step(
        &self,
        doc: &Document,
        pos: TextPosition,
        dir: VisualDir,
    ) -> Option<TextPosition> {
        let block = doc.block(pos.block_id)?;
        let is_rtl = self.rtl_blocks.contains(&pos.block_id);
        let move_forward = match (dir, is_rtl) {
            (VisualDir::Right, false) | (VisualDir::Left, true) => true,
            (VisualDir::Left, false) | (VisualDir::Right, true) => false,
        };
        if move_forward {
            block
                .content
                .next_grapheme_offset(pos.offset)
                .ok()
                .flatten()
                .map(|off| TextPosition::new(pos.block_id, off))
        } else {
            block
                .content
                .prev_grapheme_offset(pos.offset)
                .ok()
                .flatten()
                .map(|off| TextPosition::new(pos.block_id, off))
        }
    }
}

fn grapheme_offsets(rt: &ravz_doc::richtext::RichText) -> Vec<usize> {
    let mut out = vec![0usize];
    let mut cur = 0usize;
    let total = rt.len_utf8();
    while cur < total {
        match rt.next_grapheme_offset(cur) {
            Ok(Some(next)) if next > cur => {
                out.push(next);
                cur = next;
            }
            _ => break,
        }
    }
    out
}
