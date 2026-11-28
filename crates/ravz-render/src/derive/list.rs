//! Single-pass `O(siblings)` and run-local list ordinal + marker derivation (`§7.2`, `ADR R10`).

use std::collections::BTreeMap;

use ravz_doc::{BlockId, Document, ParentId, PropertyValue};

use crate::views::{AttrKey, ListFamily, ViewRegistry};

/// Depth-cycled marker glyph/numeral class carried on a [`Marker`] descriptor (`§7.2`).
///
/// The engine emits a logical class, never locale-specific numerals or left/right coordinates;
/// markers always sit at the logical `start` edge.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum MarkerStyle {
    Disc,
    Circle,
    Square,
    Decimal,
    LowerAlpha,
    LowerRoman,
    Checkbox,
}

impl MarkerStyle {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Disc => "disc",
            Self::Circle => "circle",
            Self::Square => "square",
            Self::Decimal => "decimal",
            Self::LowerAlpha => "lowerAlpha",
            Self::LowerRoman => "lowerRoman",
            Self::Checkbox => "checkbox",
        }
    }

    /// Deterministic depth-cycled style selection (`depth` is 1-based list ancestor depth).
    #[must_use]
    pub const fn for_family_and_depth(family: ListFamily, list_depth: u16) -> Self {
        let idx = list_depth.saturating_sub(1) % 3;
        match family {
            ListFamily::Bullet => match idx {
                0 => Self::Disc,
                1 => Self::Circle,
                _ => Self::Square,
            },
            ListFamily::Numbered => match idx {
                0 => Self::Decimal,
                1 => Self::LowerAlpha,
                _ => Self::LowerRoman,
            },
            ListFamily::Todo => Self::Checkbox,
        }
    }
}

/// Logical list marker descriptor attached to list-item [`crate::tree::BlockNode`]s (`§7.2`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Marker {
    pub family: ListFamily,
    pub style: MarkerStyle,
    pub ordinal: u32,
    pub depth: u16,
}

/// Complete derived list data for one list-item block (`Marker` + accessibility set coordinates).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ListItemDerived {
    pub marker: Marker,
    pub pos_in_set: u32,
    pub set_size: u32,
}

/// Computes [`ListItemDerived`] for all list items among `parent`'s direct children in a single
/// `O(siblings)` two-step pass (zero backward per-item scans; `§7.1`).
///
/// `list_ancestor_depth` is the number of list-item ancestors strictly above `parent`'s children
/// (`0` at document root, `+1` for each ancestor with `list_family.is_some()`).
#[must_use]
pub fn derive_list_runs_for_siblings(
    doc: &Document,
    views: &ViewRegistry,
    parent: ParentId,
    list_ancestor_depth: u16,
) -> BTreeMap<BlockId, ListItemDerived> {
    let siblings = doc.children_of(parent);
    let mut out = BTreeMap::new();
    let item_depth = list_ancestor_depth.saturating_add(1);

    let mut idx = 0usize;
    while idx < siblings.len() {
        let bid = siblings[idx];
        let Some((family, _)) = block_list_info(doc, views, bid) else {
            idx += 1;
            continue;
        };

        // Find maximal contiguous sibling run of the exact same ListFamily (`§7.2`).
        let run_start = idx;
        let mut run_end = idx + 1;
        while run_end < siblings.len() {
            if let Some((next_fam, _)) = block_list_info(doc, views, siblings[run_end]) {
                if next_fam == family {
                    run_end += 1;
                    continue;
                }
            }
            break;
        }

        let set_size = u32::try_from(run_end - run_start).unwrap_or(u32::MAX);
        let style = MarkerStyle::for_family_and_depth(family, item_depth);
        let mut current_ordinal: u32 = 1;

        for (offset_in_run, &item_id) in siblings[run_start..run_end].iter().enumerate() {
            let explicit_start = block_list_info(doc, views, item_id).and_then(|(_, s)| s);
            if let Some(start_val) = explicit_start {
                current_ordinal = start_val;
            } else if offset_in_run > 0 {
                current_ordinal = current_ordinal.saturating_add(1);
            }
            let pos_in_set = u32::try_from(offset_in_run)
                .unwrap_or(u32::MAX.saturating_sub(1))
                .saturating_add(1);
            out.insert(
                item_id,
                ListItemDerived {
                    marker: Marker {
                        family,
                        style,
                        ordinal: current_ordinal,
                        depth: item_depth,
                    },
                    pos_in_set,
                    set_size,
                },
            );
        }

        idx = run_end;
    }

    out
}

/// Computes [`ListItemDerived`] for a single `block_id` in `O(run_len)` without building sibling
/// render nodes (`§13.2` cheap context readiness property).
#[must_use]
pub fn derive_list_item_local(
    doc: &Document,
    views: &ViewRegistry,
    block_id: BlockId,
    list_ancestor_depth: u16,
) -> Option<ListItemDerived> {
    let block = doc.block(block_id)?;
    let (family, _) = block_list_info(doc, views, block_id)?;
    let siblings = doc.children_of(block.parent_id);
    let pos = siblings
        .binary_search_by(|probe| {
            if *probe == block_id {
                std::cmp::Ordering::Equal
            } else if let Some(pb) = doc.block(*probe) {
                (&pb.position, *probe).cmp(&(&block.position, block_id))
            } else {
                std::cmp::Ordering::Less
            }
        })
        .ok()?;

    let mut run_start = pos;
    while run_start > 0 {
        if block_list_info(doc, views, siblings[run_start - 1]).map(|(f, _)| f) == Some(family) {
            run_start -= 1;
        } else {
            break;
        }
    }
    let mut run_end = pos + 1;
    while run_end < siblings.len() {
        if block_list_info(doc, views, siblings[run_end]).map(|(f, _)| f) == Some(family) {
            run_end += 1;
        } else {
            break;
        }
    }

    let item_depth = list_ancestor_depth.saturating_add(1);
    let set_size = u32::try_from(run_end - run_start).unwrap_or(u32::MAX);
    let style = MarkerStyle::for_family_and_depth(family, item_depth);
    let mut current_ordinal = 1u32;
    for (offset_in_run, &item_id) in siblings[run_start..=pos].iter().enumerate() {
        if let Some(start_val) = block_list_info(doc, views, item_id).and_then(|(_, s)| s) {
            current_ordinal = start_val;
        } else if offset_in_run > 0 {
            current_ordinal = current_ordinal.saturating_add(1);
        }
    }
    let pos_in_set = u32::try_from(pos - run_start)
        .unwrap_or(u32::MAX.saturating_sub(1))
        .saturating_add(1);

    Some(ListItemDerived {
        marker: Marker {
            family,
            style,
            ordinal: current_ordinal,
            depth: item_depth,
        },
        pos_in_set,
        set_size,
    })
}

pub(crate) fn block_list_info(
    doc: &Document,
    views: &ViewRegistry,
    block_id: BlockId,
) -> Option<(ListFamily, Option<u32>)> {
    let block = doc.block(block_id)?;
    let spec = views.get(&block.block_type)?;
    let family = spec.list_family?;
    let mut explicit_start = None;
    if family == ListFamily::Numbered {
        for m in &spec.attr_mappings {
            if m.attr_key == AttrKey::ListStart {
                if let Some(PropertyValue::Int(n)) = block.properties.get(&m.property_key) {
                    if *n >= 1 {
                        explicit_start = Some(u32::try_from(*n).unwrap_or(u32::MAX));
                    }
                }
            }
        }
    }
    Some((family, explicit_start))
}
