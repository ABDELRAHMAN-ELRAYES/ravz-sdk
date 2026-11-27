//! Decoration validation, clamping/dropping, priority merging, and sweep-line `segments_for_block`
//! (`§8.1`..`§8.3`, `REN-011`, `REN-022`, `REN-023`, `ADR R09`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use ravz_doc::{codes, BlockId, Diagnostic, DiagnosticSeverity, Document, PropertyValue};
use ravz_editor::plugins::{Decoration, DecorationId, DecorationSet, DecorationTarget};

use crate::config::{OffsetUnit, RenderConfig, RenderLimits};
use crate::error::RenderError;
use crate::ports::a11y::DecorationA11yPolicy;
use crate::style::{DecorationRole, StyleSet};
use crate::tree::node::{BlockNode, Content, LinkRef};
use crate::views::island:: encode_untrusted_props_canonical;

/// Validated target of a [`ProjectedDecoration`] in the session's [`OffsetUnit`] (`§8.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ProjectedDecorationTarget {
    InlineRange {
        block_id: BlockId,
        start: u32,
        end: u32,
    },
    Block {
        block_id: BlockId,
    },
    Widget {
        block_id: BlockId,
        offset: u32,
    },
}

impl ProjectedDecorationTarget {
    #[must_use]
    pub const fn block_id(&self) -> BlockId {
        match self {
            Self::InlineRange { block_id, .. }
            | Self::Block { block_id }
            | Self::Widget { block_id, .. } => *block_id,
        }
    }
}

/// Validated, unit-converted decoration ready for platform rendering (`§8.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedDecoration {
    pub id: DecorationId,
    pub source_namespace: String,
    pub role: DecorationRole,
    pub target: ProjectedDecorationTarget,
    pub unit: OffsetUnit,
    pub priority: i32,
    pub bounded_data_json: Option<String>,
    pub a11y_policy: DecorationA11yPolicy,
}

/// Deterministic block-keyed decoration projection (`§8.3`).
///
/// Within every block, decorations are ordered by `(Reverse(priority), ascending DecorationId)`.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ProjectedDecorationSet {
    pub unit: OffsetUnit,
    by_block: BTreeMap<BlockId, Vec<ProjectedDecoration>>,
}

impl ProjectedDecorationSet {
    #[must_use]
    pub const fn new(unit: OffsetUnit) -> Self {
        Self {
            unit,
            by_block: BTreeMap::new(),
        }
    }

    #[must_use]
    pub(crate) const fn from_sorted_map(
        unit: OffsetUnit,
        by_block: BTreeMap<BlockId, Vec<ProjectedDecoration>>,
    ) -> Self {
        Self { unit, by_block }
    }

    #[must_use]
    pub fn for_block(&self, block_id: BlockId) -> &[ProjectedDecoration] {
        self.by_block.get(&block_id).map_or(&[], Vec::as_slice)
    }

    #[must_use]
    pub fn by_block(&self) -> &BTreeMap<BlockId, Vec<ProjectedDecoration>> {
        &self.by_block
    }

    #[must_use]
    pub fn total_count(&self) -> usize {
        self.by_block.values().map(Vec::len).sum()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_block.is_empty()
    }
}

/// Validates, clamps/drops, unit-converts, and deterministically sorts `raw_set` (`REN-011`, `REN-022`).
///
/// Rules (`§8.2`):
/// - Total count `> max_decorations_per_set` or per-block count `> max_decorations_per_block` -> `Err(REN-022)`.
/// - Missing block -> dropped with `REN-011` diagnostic.
/// - Inverted `InlineRange` (`start > end`) -> dropped with `REN-011` diagnostic.
/// - `start > block_utf8_len` -> dropped with `REN-011` diagnostic.
/// - `start < block_utf8_len && end > block_utf8_len` -> safely **clamped** (`end = block_utf8_len`) with `REN-011` diagnostic.
/// - `start == block_utf8_len && end > block_utf8_len` -> dropped with `REN-011` diagnostic (would collapse highlight to empty).
/// - Mid-UTF-8 scalar boundary or strictly inside an `InlineNode` (`\u{FFFC}`, 3 bytes) -> dropped with `REN-011` diagnostic.
pub fn project_decorations(
    doc: &Document,
    raw_set: &DecorationSet,
    cfg: &RenderConfig,
) -> Result<(ProjectedDecorationSet, Vec<Diagnostic>), RenderError> {
    let all = raw_set.all();
    if all.len() > cfg.limits.max_decorations_per_set {
        return Err(RenderError::LimitExceeded {
            code: codes::REN_022,
            limit_name: "max_decorations_per_set",
            limit: cfg.limits.max_decorations_per_set,
            actual: all.len(),
        });
    }

    let mut out = ProjectedDecorationSet::new(cfg.offset_unit);
    let mut diagnostics = Vec::new();
    // Cache canonical plain texts per touched block so 10,000 decorations on 1 block don't re-allocate text 10,000 times!
    let mut plain_cache: BTreeMap<BlockId, String> = BTreeMap::new();

    for dec in all {
        let block_id = dec.target.block_id();
        let Some(block) = doc.block(block_id) else {
            push_dec_diag(
                &mut diagnostics,
                &cfg.limits,
                None,
                format!(
                    "dropped decoration {}: target block {} does not exist",
                    dec.id.0, block_id
                ),
            )?;
            continue;
        };

        let plain = plain_cache
            .entry(block_id)
            .or_insert_with(|| block.content.to_plain_text());
        let text_len = plain.len();

        let projected_target = match &dec.target {
            DecorationTarget::Block { block_id } => {
                ProjectedDecorationTarget::Block { block_id: *block_id }
            }
            DecorationTarget::Widget {
                block_id, offset, ..
            } => {
                let mut u8_off = *offset;
                if u8_off > text_len {
                    push_dec_diag(
                        &mut diagnostics,
                        &cfg.limits,
                        Some(*block_id),
                        format!(
                            "clamped widget decoration {} offset {} to block end {}",
                            dec.id.0, u8_off, text_len
                        ),
                    )?;
                    u8_off = text_len;
                }
                if !plain.is_char_boundary(u8_off) {
                    push_dec_diag(
                        &mut diagnostics,
                        &cfg.limits,
                        Some(*block_id),
                        format!(
                            "dropped widget decoration {}: offset {} is mid-scalar or mid-atom",
                            dec.id.0, u8_off
                        ),
                    )?;
                    continue;
                }
                let host_off = cfg.offset_unit.from_utf8(plain, u8_off)?;
                ProjectedDecorationTarget::Widget {
                    block_id: *block_id,
                    offset: host_off,
                }
            }
            DecorationTarget::InlineRange {
                block_id,
                start,
                end,
                ..
            } => {
                if *start > *end {
                    push_dec_diag(
                        &mut diagnostics,
                        &cfg.limits,
                        Some(*block_id),
                        format!(
                            "dropped decoration {}: inverted range {}..{}",
                            dec.id.0, start, end
                        ),
                    )?;
                    continue;
                }
                if *start > text_len {
                    push_dec_diag(
                        &mut diagnostics,
                        &cfg.limits,
                        Some(*block_id),
                        format!(
                            "dropped decoration {}: range {}..{} starts past block len {}",
                            dec.id.0, start, end, text_len
                        ),
                    )?;
                    continue;
                }
                let mut u8_end = *end;
                if u8_end > text_len {
                    if *start == text_len && *end > *start {
                        push_dec_diag(
                            &mut diagnostics,
                            &cfg.limits,
                            Some(*block_id),
                            format!(
                                "dropped decoration {}: range {}..{} past EOF would collapse to empty",
                                dec.id.0, start, end
                            ),
                        )?;
                        continue;
                    }
                    push_dec_diag(
                        &mut diagnostics,
                        &cfg.limits,
                        Some(*block_id),
                        format!(
                            "clamped decoration {} end {} to block len {}",
                            dec.id.0, end, text_len
                        ),
                    )?;
                    u8_end = text_len;
                }
                if !plain.is_char_boundary(*start) || !plain.is_char_boundary(u8_end) {
                    push_dec_diag(
                        &mut diagnostics,
                        &cfg.limits,
                        Some(*block_id),
                        format!(
                            "dropped decoration {}: range {}..{} splits UTF-8 scalar or inline atom",
                            dec.id.0, start, u8_end
                        ),
                    )?;
                    continue;
                }
                let host_start = cfg.offset_unit.from_utf8(plain, *start)?;
                let host_end = cfg.offset_unit.from_utf8(plain, u8_end)?;
                if host_start == host_end {
                    ProjectedDecorationTarget::Widget {
                        block_id: *block_id,
                        offset: host_start,
                    }
                } else {
                    ProjectedDecorationTarget::InlineRange {
                        block_id: *block_id,
                        start: host_start,
                        end: host_end,
                    }
                }
            }
        };

        let projected = build_projected_item(dec, projected_target, cfg)?;
        let list = out.by_block.entry(block_id).or_default();
        if list.len() >= cfg.limits.max_decorations_per_block {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_022,
                limit_name: "max_decorations_per_block",
                limit: cfg.limits.max_decorations_per_block,
                actual: list.len().saturating_add(1),
            });
        }
        list.push(projected);
    }

    for list in out.by_block.values_mut() {
        list.sort_by_key(|d| (Reverse(d.priority), d.id));
    }

    Ok((out, diagnostics))
}

fn build_projected_item(
    dec: &Decoration,
    target: ProjectedDecorationTarget,
    cfg: &RenderConfig,
) -> Result<ProjectedDecoration, RenderError> {
    let source_namespace = dec
        .kind
        .split_once('.')
        .map_or_else(|| "default".to_owned(), |(ns, _)| ns.to_owned());
    let role = DecorationRole::from_decoration_kind(&dec.kind);
    let explicit_hint = match dec.attributes.get("a11y_hint") {
        Some(PropertyValue::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let a11y_policy = DecorationA11yPolicy::default_for_role(&role, explicit_hint);
    let bounded_data_json = if dec.attributes.is_empty() {
        None
    } else {
        let encoded = encode_untrusted_props_canonical(&dec.attributes);
        if encoded.len() > cfg.limits.max_attr_bytes {
            return Err(RenderError::LimitExceeded {
                code: codes::REN_026,
                limit_name: "max_attr_bytes",
                limit: cfg.limits.max_attr_bytes,
                actual: encoded.len(),
            });
        }
        Some(encoded)
    };

    Ok(ProjectedDecoration {
        id: dec.id,
        source_namespace,
        role,
        target,
        unit: cfg.offset_unit,
        priority: dec.priority,
        bounded_data_json,
        a11y_policy,
    })
}

fn push_dec_diag(
    diagnostics: &mut Vec<Diagnostic>,
    limits: &RenderLimits,
    block_id: Option<BlockId>,
    detail: String,
) -> Result<(), RenderError> {
    if diagnostics.len() >= limits.max_diagnostics {
        return Err(RenderError::LimitExceeded {
            code: codes::REN_028,
            limit_name: "max_diagnostics",
            limit: limits.max_diagnostics,
            actual: diagnostics.len().saturating_add(1),
        });
    }
    diagnostics.push(Diagnostic {
        code: codes::REN_011.as_str(),
        severity: DiagnosticSeverity::Warning,
        block_id,
        detail,
    });
    Ok(())
}

/// Contiguous segment of a block's content partitioned by run boundaries and inline decoration
/// boundaries (`§8.3`, `REN-023`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DecorationSegment {
    pub start: u32,
    pub end: u32,
    pub unit: OffsetUnit,
    pub text: String,
    pub styles: StyleSet,
    pub link: Option<LinkRef>,
    /// Active inline decorations ordered by `(Reverse(priority), ascending DecorationId)`.
    pub decoration_ids: Vec<DecorationId>,
}

/// Computes the exact sweep-line partition of `node`'s content by the union of [`crate::tree::Run`]
/// boundaries and inline [`ProjectedDecoration`] boundaries (`O((runs + decs) log(runs + decs))`; `§8.3`).
pub fn segments_for_block(
    node: &BlockNode,
    block_decorations: &[ProjectedDecoration],
    unit: OffsetUnit,
    limits: &RenderLimits,
) -> Result<Vec<DecorationSegment>, RenderError> {
    let canonical_text = node.content.to_canonical_text();
    if canonical_text.is_empty() {
        return Ok(Vec::new());
    }

    // 1. Build run intervals in `unit` + UTF-8 cut points.
    struct RunSpan<'a> {
        u_end: u32,
        styles: StyleSet,
        link: Option<&'a LinkRef>,
    }

    let mut cut_points = BTreeSet::new();
    cut_points.insert(0u32);
    let mut run_spans: Vec<RunSpan<'_>> = Vec::new();

    match &node.content {
        Content::None => return Ok(Vec::new()),
        Content::Plain(s) => {
            let end_u = unit.measure_text(s)?;
            cut_points.insert(end_u);
            run_spans.push(RunSpan {
                u_end: end_u,
                styles: StyleSet::new(),
                link: None,
            });
        }
        Content::Rich(runs) => {
            let mut cur_u8 = 0usize;
            let mut cur_u = 0u32;
            for r in runs {
                let next_u8 = cur_u8 + r.text.len();
                let seg_u_len = unit.measure_text(&r.text)?;
                let next_u = cur_u.saturating_add(seg_u_len);
                cut_points.insert(next_u);
                run_spans.push(RunSpan {
                    u_end: next_u,
                    styles: r.styles.clone(),
                    link: r.link.as_ref(),
                });
                cur_u8 = next_u8;
                cur_u = next_u;
            }
        }
    }

    // 2. Collect inline range decorations and their start/end events for O(k log k) sweep-line.
    let mut start_events: BTreeMap<u32, Vec<(Reverse<i32>, DecorationId)>> = BTreeMap::new();
    let mut end_events: BTreeMap<u32, Vec<(Reverse<i32>, DecorationId)>> = BTreeMap::new();

    for dec in block_decorations {
        if let ProjectedDecorationTarget::InlineRange { start, end, .. } = dec.target {
            if start < end {
                cut_points.insert(start);
                cut_points.insert(end);
                let key = (Reverse(dec.priority), dec.id);
                start_events.entry(start).or_default().push(key);
                end_events.entry(end).or_default().push(key);
            }
        }
    }

    let sorted_cuts: Vec<u32> = cut_points.into_iter().collect();
    let seg_count = sorted_cuts.len().saturating_sub(1);
    if seg_count > limits.max_segments_per_block {
        return Err(RenderError::LimitExceeded {
            code: codes::REN_023,
            limit_name: "max_segments_per_block",
            limit: limits.max_segments_per_block,
            actual: seg_count,
        });
    }

    // Precompute unit -> UTF-8 byte offset strictly at the sorted cut points in a single O(N) pass!
    let u8_at_cut = map_sorted_unit_cuts_to_utf8(&canonical_text, &sorted_cuts, unit)?;

    let mut active_decs: BTreeSet<(Reverse<i32>, DecorationId)> = BTreeSet::new();
    let mut run_idx = 0usize;
    let mut out = Vec::with_capacity(seg_count);

    for i in 0..seg_count {
        let s_u = sorted_cuts[i];
        let e_u = sorted_cuts[i + 1];

        if let Some(ended) = end_events.get(&s_u) {
            for k in ended {
                active_decs.remove(k);
            }
        }
        if let Some(started) = start_events.get(&s_u) {
            for k in started {
                active_decs.insert(*k);
            }
        }

        while run_idx + 1 < run_spans.len() && run_spans[run_idx].u_end <= s_u {
            run_idx += 1;
        }
        let rspan = &run_spans[run_idx];
        let s_u8 = u8_at_cut[i];
        let e_u8 = u8_at_cut[i + 1];
        let slice = canonical_text.get(s_u8..e_u8).unwrap_or("");
        let decoration_ids: Vec<DecorationId> = active_decs.iter().map(|(_, id)| *id).collect();

        out.push(DecorationSegment {
            start: s_u,
            end: e_u,
            unit,
            text: slice.to_owned(),
            styles: rspan.styles.clone(),
            link: rspan.link.cloned(),
            decoration_ids,
        });
    }

    Ok(out)
}

fn map_sorted_unit_cuts_to_utf8(
    text: &str,
    sorted_cuts: &[u32],
    unit: OffsetUnit,
) -> Result<Vec<usize>, RenderError> {
    let mut out = Vec::with_capacity(sorted_cuts.len());
    if sorted_cuts.is_empty() {
        return Ok(out);
    }
    if unit == OffsetUnit::Utf8 {
        for &c in sorted_cuts {
            let b = c as usize;
            if !text.is_char_boundary(b) {
                return Err(RenderError::InvalidOffset {
                    unit,
                    offset: c,
                    detail: "segment cut is not a valid UTF-8 boundary".to_owned(),
                });
            }
            out.push(b);
        }
        return Ok(out);
    }

    let mut cut_idx = 0usize;
    let mut cur_units = 0u32;
    for (byte_idx, ch) in text.char_indices() {
        while cut_idx < sorted_cuts.len() && sorted_cuts[cut_idx] == cur_units {
            out.push(byte_idx);
            cut_idx += 1;
        }
        if cut_idx >= sorted_cuts.len() {
            break;
        }
        let step = match unit {
            OffsetUnit::Utf8 => ch.len_utf8() as u32,
            OffsetUnit::Utf16 => ch.len_utf16() as u32,
            OffsetUnit::Scalar => 1,
        };
        if sorted_cuts[cut_idx] < cur_units + step {
            return Err(RenderError::InvalidOffset {
                unit,
                offset: sorted_cuts[cut_idx],
                detail: "segment cut falls inside multi-unit surrogate pair".to_owned(),
            });
        }
        cur_units += step;
    }
    while cut_idx < sorted_cuts.len() && sorted_cuts[cut_idx] == cur_units {
        out.push(text.len());
        cut_idx += 1;
    }
    if cut_idx < sorted_cuts.len() {
        return Err(RenderError::InvalidOffset {
            unit,
            offset: sorted_cuts[cut_idx],
            detail: "segment cut exceeds text length".to_owned(),
        });
    }
    Ok(out)
}
