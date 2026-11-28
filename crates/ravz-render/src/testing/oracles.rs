//! Deliberately naive, independent reference oracles used for differential testing and vector
//! provenance cross-checking (`§8.3`, `§8.4`, `§14.5`, `§18.2`).

use std::cmp::Reverse;
use std::collections::BTreeMap;

use ravz_doc::{builtin, BlockId, Document, ParentId, PropertyValue};
use ravz_editor::plugins::DecorationId;

use crate::config::OffsetUnit;
use crate::derive::{ListItemDerived, Marker, MarkerStyle};
use crate::error::RenderError;
use crate::ports::a11y::A11yRole;
use crate::selection::{SelectionEndpoint, SelectionFragment, SelectionView};
use crate::style::StyleSet;
use crate::tree::{
    BlockNode, Content, DecorationSegment, LinkRef, ProjectedDecoration, ProjectedDecorationTarget,
};
use crate::views::{ContentMapping, ListFamily, ViewClass, ViewRegistry};

/// Naive `O(N^2)` per-item sibling-scanning list ordinal oracle (`§7.1`, `§14.5`).
#[must_use]
pub fn naive_list_ordinals(
    doc: &Document,
    views: &ViewRegistry,
) -> BTreeMap<BlockId, ListItemDerived> {
    let mut out = BTreeMap::new();
    for id in doc.traverse_preorder() {
        let Some(block) = doc.block(id) else {
            continue;
        };
        let Some(spec) = views.get(&block.block_type) else {
            continue;
        };
        let Some(family) = spec.list_family else {
            continue;
        };

        // Naively walk up ancestors to count list ancestors.
        let mut list_anc = 0u16;
        let mut cur_p = block.parent_id;
        while let ParentId::Block(pid) = cur_p {
            let Some(pb) = doc.block(pid) else {
                break;
            };
            if views
                .get(&pb.block_type)
                .and_then(|s| s.list_family)
                .is_some()
            {
                list_anc += 1;
            }
            cur_p = pb.parent_id;
        }
        let depth = list_anc + 1;

        // Naively scan parent's children array left and right around `id`.
        let sibs = doc.children_of(block.parent_id);
        let Some(my_idx) = sibs.iter().position(|&x| x == id) else {
            continue;
        };
        let fam_of = |bid: BlockId| -> Option<ListFamily> {
            let b = doc.block(bid)?;
            views.get(&b.block_type)?.list_family
        };

        let mut start_idx = my_idx;
        while start_idx > 0 && fam_of(sibs[start_idx - 1]) == Some(family) {
            start_idx -= 1;
        }
        let mut end_idx = my_idx + 1;
        while end_idx < sibs.len() && fam_of(sibs[end_idx]) == Some(family) {
            end_idx += 1;
        }

        let mut ordinal = 1u32;
        for (k, &sid) in sibs[start_idx..=my_idx].iter().enumerate() {
            let explicit_start = if family == ListFamily::Numbered {
                doc.block(sid)
                    .and_then(|b| b.properties.get("start"))
                    .and_then(|v| match v {
                        PropertyValue::Int(n) if *n >= 1 => {
                            Some(u32::try_from(*n).unwrap_or(u32::MAX))
                        }
                        _ => None,
                    })
            } else {
                None
            };
            if let Some(s) = explicit_start {
                ordinal = s;
            } else if k > 0 {
                ordinal = ordinal.saturating_add(1);
            }
        }

        let pos_in_set = u32::try_from(my_idx - start_idx).unwrap_or(0) + 1;
        let set_size = u32::try_from(end_idx - start_idx).unwrap_or(1);
        let style = MarkerStyle::for_family_and_depth(family, depth);

        out.insert(
            id,
            ListItemDerived {
                marker: Marker {
                    family,
                    style,
                    ordinal,
                    depth,
                },
                pos_in_set,
                set_size,
            },
        );
    }
    out
}

/// Naive per-scalar (`char`) attribute-array oracle for `segments_for_block` (`§8.3`, `§14.5`).
pub fn naive_per_scalar_segments(
    node: &BlockNode,
    block_decorations: &[ProjectedDecoration],
    unit: OffsetUnit,
) -> Result<Vec<DecorationSegment>, RenderError> {
    #[derive(Clone, PartialEq, Eq)]
    struct ScalarSlot {
        ch: char,
        styles: StyleSet,
        link: Option<LinkRef>,
        decs: Vec<(Reverse<i32>, DecorationId)>,
    }

    let mut slots: Vec<ScalarSlot> = Vec::new();
    match &node.content {
        Content::None => return Ok(Vec::new()),
        Content::Plain(s) => {
            for ch in s.chars() {
                slots.push(ScalarSlot {
                    ch,
                    styles: StyleSet::new(),
                    link: None,
                    decs: Vec::new(),
                });
            }
        }
        Content::Rich(runs) => {
            for r in runs {
                for ch in r.text.chars() {
                    slots.push(ScalarSlot {
                        ch,
                        styles: r.styles.clone(),
                        link: r.link.clone(),
                        decs: Vec::new(),
                    });
                }
            }
        }
    }
    if slots.is_empty() {
        return Ok(Vec::new());
    }

    // Build scalar index -> `unit` offset prefix table.
    let mut unit_at_scalar = Vec::with_capacity(slots.len() + 1);
    unit_at_scalar.push(0u32);
    let mut acc = 0u32;
    for sl in &slots {
        let step = match unit {
            OffsetUnit::Utf8 => sl.ch.len_utf8() as u32,
            OffsetUnit::Utf16 => sl.ch.len_utf16() as u32,
            OffsetUnit::Scalar => 1,
        };
        acc += step;
        unit_at_scalar.push(acc);
    }

    for dec in block_decorations {
        if let ProjectedDecorationTarget::InlineRange { start, end, .. } = dec.target {
            if start < end {
                for idx in 0..slots.len() {
                    let s_u = unit_at_scalar[idx];
                    let e_u = unit_at_scalar[idx + 1];
                    if s_u >= start && e_u <= end {
                        slots[idx].decs.push((Reverse(dec.priority), dec.id));
                    }
                }
            }
        }
    }
    for sl in &mut slots {
        sl.decs.sort();
        sl.decs.dedup_by_key(|(_, id)| *id);
    }

    // Coalesce adjacent scalars with identical `(styles, link, decs)`.
    let mut out = Vec::new();
    let mut seg_start_idx = 0usize;
    for idx in 1..=slots.len() {
        let same = idx < slots.len()
            && slots[idx].styles == slots[seg_start_idx].styles
            && slots[idx].link == slots[seg_start_idx].link
            && slots[idx].decs == slots[seg_start_idx].decs;
        if !same {
            let text: String = slots[seg_start_idx..idx].iter().map(|s| s.ch).collect();
            let decoration_ids = slots[seg_start_idx]
                .decs
                .iter()
                .map(|(_, id)| *id)
                .collect();
            out.push(DecorationSegment {
                start: unit_at_scalar[seg_start_idx],
                end: unit_at_scalar[idx],
                unit,
                text,
                styles: slots[seg_start_idx].styles.clone(),
                link: slots[seg_start_idx].link.clone(),
                decoration_ids,
            });
            seg_start_idx = idx;
        }
    }
    Ok(out)
}

/// Naive eager preorder-array oracle for [`SelectionView::fragments`] (`§8.4`, `§14.5`).
pub fn naive_selection_fragments(
    doc: &Document,
    views: &ViewRegistry,
    view: &SelectionView,
    unit: OffsetUnit,
) -> Result<Vec<SelectionFragment>, RenderError> {
    let is_node_fn = |bid: BlockId| -> bool {
        let Some(b) = doc.block(bid) else {
            return false;
        };
        match views.get(&b.block_type) {
            None => true,
            Some(spec) => {
                matches!(
                    spec.view_class,
                    ViewClass::Island | ViewClass::Leaf | ViewClass::Placeholder
                ) || spec.content_mapping == ContentMapping::None
            }
        }
    };

    match view {
        SelectionView::None | SelectionView::Caret { .. } => Ok(Vec::new()),
        SelectionView::Node { block_id } => {
            let b = doc
                .block(*block_id)
                .ok_or_else(|| RenderError::InvalidSelection {
                    detail: "missing node block".to_owned(),
                })?;
            let end = unit.measure_text(&b.content.to_plain_text())?;
            Ok(vec![SelectionFragment {
                block_id: *block_id,
                start: 0,
                end,
                unit,
                is_node_selected: true,
            }])
        }
        SelectionView::Blocks(ids) => {
            let mut out = Vec::new();
            for &id in ids {
                let b = doc.block(id).ok_or_else(|| RenderError::InvalidSelection {
                    detail: "missing block".to_owned(),
                })?;
                let end = unit.measure_text(&b.content.to_plain_text())?;
                out.push(SelectionFragment {
                    block_id: id,
                    start: 0,
                    end,
                    unit,
                    is_node_selected: is_node_fn(id),
                });
            }
            Ok(out)
        }
        SelectionView::Range { anchor, focus, .. } => {
            let preorder = doc.traverse_preorder();
            let a_pos = preorder
                .iter()
                .position(|&id| id == anchor.block_id)
                .ok_or_else(|| RenderError::InvalidSelection {
                    detail: "missing anchor".to_owned(),
                })?;
            let f_pos = preorder
                .iter()
                .position(|&id| id == focus.block_id)
                .ok_or_else(|| RenderError::InvalidSelection {
                    detail: "missing focus".to_owned(),
                })?;

            let (start_ep, end_ep, s_idx, e_idx): (
                SelectionEndpoint,
                SelectionEndpoint,
                usize,
                usize,
            ) = if a_pos < f_pos || (a_pos == f_pos && anchor.offset <= focus.offset) {
                (*anchor, *focus, a_pos, f_pos)
            } else {
                (*focus, *anchor, f_pos, a_pos)
            };

            let mut out = Vec::new();
            for &bid in &preorder[s_idx..=e_idx] {
                let b = doc
                    .block(bid)
                    .ok_or_else(|| RenderError::InvalidSelection {
                        detail: "missing block".to_owned(),
                    })?;
                let plain = b.content.to_plain_text();
                let full_end = unit.measure_text(&plain)?;
                let s = if bid == start_ep.block_id {
                    start_ep.offset
                } else {
                    0
                };
                let e = if bid == end_ep.block_id {
                    end_ep.offset
                } else {
                    full_end
                };
                out.push(SelectionFragment {
                    block_id: bid,
                    start: s,
                    end: e,
                    unit,
                    is_node_selected: is_node_fn(bid),
                });
            }
            Ok(out)
        }
    }
}

/// Independent table-driven semantics oracle for built-in block kinds (`§11.4`, `§14.5`).
#[must_use]
pub fn naive_semantics_role_for_kind(kind: &str) -> A11yRole {
    match kind {
        builtin::PARAGRAPH => A11yRole::Paragraph,
        builtin::HEADING => A11yRole::Heading,
        builtin::BULLET_LIST_ITEM | builtin::NUMBERED_LIST_ITEM => A11yRole::ListItem,
        builtin::TODO_ITEM => A11yRole::CheckboxItem,
        builtin::QUOTE => A11yRole::Blockquote,
        builtin::CALLOUT => A11yRole::Note,
        builtin::TOGGLE => A11yRole::Disclosure,
        builtin::DIVIDER => A11yRole::Separator,
        builtin::IMAGE => A11yRole::Image,
        builtin::FILE => A11yRole::Attachment,
        builtin::CODE => A11yRole::CodeBlock,
        builtin::BOOKMARK => A11yRole::Bookmark,
        builtin::TABLE => A11yRole::Table,
        _ => A11yRole::Unsupported,
    }
}
