//! Canonical `RenderProjection` JSON and human-readable plain-text pretty printer (`§14.1`).

use std::collections::HashSet;

use ravz_doc::BlockId;
use ravz_editor::plugins::DecorationId;

use crate::config::{OffsetUnit, PlatformCapabilities, ThemeMode};
use crate::derive::{DerivedTableGrid, Marker, MarkerStyle, TablePos};
use crate::error::RenderError;
use crate::ports::a11y::{DecorationA11yPolicy, Semantics};
use crate::selection::SelectionView;
use crate::session::{encode_selection_view_json, RenderEpoch};
use crate::style::{BlockRole, DecorationRole, StyleSet};
use crate::tree::build::{
    encode_attrs_json, encode_semantics_json, encode_style_set_json, encode_table_pos_json,
    push_block_id_json, push_u64_js_safe,
};
use crate::tree::{
    BlockNode, CompositionAnnotation, Content, LinkRef, ProjectedDecorationSet,
    ProjectedDecorationTarget, RenderTree,
};
use crate::views::island::push_escaped_json_str;
use crate::views::{Attrs, IslandFallback, PlaceholderDescriptor, SizePolicy, ViewClass};

/// Style span over a block's projected text in the consumer's [`OffsetUnit`] (`§14.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedStyleSpan {
    pub start: u32,
    pub end: u32,
    pub styles: StyleSet,
    pub link: Option<LinkRef>,
    pub is_atom: bool,
    pub atom_label: Option<String>,
}

/// Inline or block decoration span projected onto a block (`§14.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedDecorationSpan {
    pub id: DecorationId,
    pub role: DecorationRole,
    pub start: Option<u32>,
    pub end: Option<u32>,
    pub priority: i32,
    pub a11y_policy: DecorationA11yPolicy,
}

/// Zero-width widget marker projected onto a block (`§14.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedWidgetView {
    pub id: DecorationId,
    pub role: DecorationRole,
    pub offset: u32,
    pub priority: i32,
    pub a11y_policy: DecorationA11yPolicy,
}

/// Island view inside [`ProjectedBlockView`], recording whether capability fallback is active (`§10.3`, `§14.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedIslandView {
    pub kind: String,
    pub supported_by_platform: bool,
    pub active_fallback: Option<IslandFallback>,
    pub size_policy: SizePolicy,
    pub accessible_label: Option<String>,
    pub untrusted_props_json: String,
}

/// Observable projection of a single rendered block (`§14.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ProjectedBlockView {
    pub id: BlockId,
    pub parent_id: Option<BlockId>,
    pub kind: String,
    pub class: ViewClass,
    pub role: BlockRole,
    pub nesting_depth: u16,
    pub editable: bool,
    pub attrs: Attrs,
    pub marker: Option<Marker>,
    pub table: Option<TablePos>,
    pub table_grid: Option<DerivedTableGrid>,
    pub semantics: Semantics,
    pub text: String,
    pub text_len: u32,
    pub style_spans: Vec<ProjectedStyleSpan>,
    pub decoration_spans: Vec<ProjectedDecorationSpan>,
    pub widgets: Vec<ProjectedWidgetView>,
    pub island: Option<ProjectedIslandView>,
    pub placeholder: Option<PlaceholderDescriptor>,
}

/// Complete platform-neutral canonical projection used as the unit of conformance comparison (`§14.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RenderProjection {
    pub epoch: RenderEpoch,
    pub offset_unit: OffsetUnit,
    pub theme_mode: ThemeMode,
    pub editable: bool,
    pub selection: SelectionView,
    pub composition: Option<CompositionAnnotation>,
    pub blocks: Vec<ProjectedBlockView>,
}

/// Builds a [`RenderProjection`] from `tree`, `decorations`, `selection`, and `capabilities`.
pub fn build_projection(
    tree: &RenderTree,
    decorations: &ProjectedDecorationSet,
    selection: &SelectionView,
    capabilities: &PlatformCapabilities,
) -> Result<RenderProjection, RenderError> {
    let unit = tree.context.offset_unit;
    let selected_block_set: HashSet<BlockId> = match selection {
        SelectionView::Blocks(ids) => ids.iter().copied().collect(),
        SelectionView::Node { block_id } => {
            let mut s = HashSet::new();
            s.insert(*block_id);
            s
        }
        _ => HashSet::new(),
    };

    let mut blocks = Vec::new();
    let mut stack: Vec<(Option<BlockId>, &BlockNode)> = tree
        .root
        .iter()
        .rev()
        .map(|h| (None, h.as_ref()))
        .collect();

    while let Some((parent_id, node)) = stack.pop() {
        for ch in node.children.iter().rev() {
            stack.push((Some(node.id), ch.as_ref()));
        }
        blocks.push(project_single_block(
            node,
            parent_id,
            unit,
            decorations,
            &selected_block_set,
            capabilities,
        )?);
    }

    Ok(RenderProjection {
        epoch: tree.epoch,
        offset_unit: unit,
        theme_mode: tree.context.theme_mode,
        editable: tree.context.editable,
        selection: selection.clone(),
        composition: tree.context.composition.clone(),
        blocks,
    })
}

pub(crate) fn project_single_block(
    node: &BlockNode,
    parent_id: Option<BlockId>,
    unit: OffsetUnit,
    decorations: &ProjectedDecorationSet,
    selected_block_set: &HashSet<BlockId>,
    capabilities: &PlatformCapabilities,
) -> Result<ProjectedBlockView, RenderError> {
    let text = node.content.to_canonical_text();
    let text_len = unit.measure_text(&text)?;

    let mut style_spans = Vec::new();
    if let Content::Rich(runs) = &node.content {
        let mut cur_u = 0u32;
        for r in runs {
            let len_u = unit.measure_text(&r.text)?;
            let next_u = cur_u.saturating_add(len_u);
            if !r.styles.is_empty() || r.link.is_some() || r.atom.is_some() {
                style_spans.push(ProjectedStyleSpan {
                    start: cur_u,
                    end: next_u,
                    styles: r.styles.clone(),
                    link: r.link.clone(),
                    is_atom: r.atom.is_some(),
                    atom_label: r.atom.as_ref().map(|a| a.label.clone()),
                });
            }
            cur_u = next_u;
        }
    }

    let mut decoration_spans = Vec::new();
    let mut widgets = Vec::new();
    for d in decorations.for_block(node.id) {
        match d.target {
            ProjectedDecorationTarget::Block { .. } => {
                decoration_spans.push(ProjectedDecorationSpan {
                    id: d.id,
                    role: d.role.clone(),
                    start: None,
                    end: None,
                    priority: d.priority,
                    a11y_policy: d.a11y_policy.clone(),
                });
            }
            ProjectedDecorationTarget::InlineRange { start, end, .. } => {
                decoration_spans.push(ProjectedDecorationSpan {
                    id: d.id,
                    role: d.role.clone(),
                    start: Some(start),
                    end: Some(end),
                    priority: d.priority,
                    a11y_policy: d.a11y_policy.clone(),
                });
            }
            ProjectedDecorationTarget::Widget { offset, .. } => {
                widgets.push(ProjectedWidgetView {
                    id: d.id,
                    role: d.role.clone(),
                    offset,
                    priority: d.priority,
                    a11y_policy: d.a11y_policy.clone(),
                });
            }
        }
    }

    let mut semantics = node.semantics.clone();
    if selected_block_set.contains(&node.id) {
        semantics.state.selected = true;
    }

    let island = node.island.as_ref().map(|isl| {
        let supported = capabilities.supported_islands.contains(&isl.kind);
        ProjectedIslandView {
            kind: isl.kind.clone(),
            supported_by_platform: supported,
            active_fallback: if supported {
                None
            } else {
                Some(isl.fallback.clone())
            },
            size_policy: isl.size_policy,
            accessible_label: isl
                .accessible_label
                .clone()
                .or_else(|| Some(isl.fallback.placeholder_text.clone())),
            untrusted_props_json: isl.untrusted_props_json.clone(),
        }
    });

    Ok(ProjectedBlockView {
        id: node.id,
        parent_id,
        kind: node.kind.clone(),
        class: node.class,
        role: node.role,
        nesting_depth: node.nesting_depth,
        editable: node.editable,
        attrs: node.attrs.clone(),
        marker: node.marker,
        table: node.table,
        table_grid: node.table_grid.clone(),
        semantics,
        text,
        text_len,
        style_spans,
        decoration_spans,
        widgets,
        island,
        placeholder: node.placeholder.clone(),
    })
}

/// Encodes [`RenderProjection`] into deterministic canonical JSON (`§14.1`).
#[must_use]
pub fn encode_projection_canonical(proj: &RenderProjection) -> String {
    let mut out = String::from("{\"epoch\":");
    push_u64_js_safe(&mut out, proj.epoch.as_u64());
    out.push_str(",\"offsetUnit\":");
    push_escaped_json_str(&mut out, proj.offset_unit.as_str());
    out.push_str(",\"themeMode\":");
    push_escaped_json_str(&mut out, proj.theme_mode.as_str());
    out.push_str(",\"editable\":");
    out.push_str(if proj.editable { "true" } else { "false" });
    out.push_str(",\"selection\":");
    encode_selection_view_json(&mut out, &proj.selection, proj.offset_unit);
    out.push_str(",\"composition\":");
    match &proj.composition {
        None => out.push_str("null"),
        Some(c) => {
            out.push_str("{\"blockId\":");
            push_block_id_json(&mut out, c.block_id);
            out.push_str(",\"rangeStart\":");
            out.push_str(&c.range_start.to_string());
            out.push_str(",\"rangeEnd\":");
            out.push_str(&c.range_end.to_string());
            out.push_str(",\"composingText\":");
            push_escaped_json_str(&mut out, &c.composing_text);
            out.push('}');
        }
    }
    out.push_str(",\"blocks\":[");
    for (i, b) in proj.blocks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"id\":");
        push_block_id_json(&mut out, b.id);
        out.push_str(",\"parentId\":");
        match b.parent_id {
            None => out.push_str("null"),
            Some(pid) => push_block_id_json(&mut out, pid),
        }
        out.push_str(",\"kind\":");
        push_escaped_json_str(&mut out, &b.kind);
        out.push_str(",\"class\":");
        push_escaped_json_str(&mut out, b.class.as_str());
        out.push_str(",\"role\":");
        push_escaped_json_str(&mut out, b.role.as_str());
        out.push_str(",\"nestingDepth\":");
        out.push_str(&b.nesting_depth.to_string());
        out.push_str(",\"editable\":");
        out.push_str(if b.editable { "true" } else { "false" });
        out.push_str(",\"attrs\":");
        encode_attrs_json(&mut out, &b.attrs);
        out.push_str(",\"marker\":");
        match &b.marker {
            None => out.push_str("null"),
            Some(m) => {
                out.push_str("{\"family\":");
                push_escaped_json_str(&mut out, m.family.as_str());
                out.push_str(",\"style\":");
                push_escaped_json_str(&mut out, m.style.as_str());
                out.push_str(",\"ordinal\":");
                out.push_str(&m.ordinal.to_string());
                out.push_str(",\"depth\":");
                out.push_str(&m.depth.to_string());
                out.push('}');
            }
        }
        out.push_str(",\"table\":");
        match &b.table {
            None => out.push_str("null"),
            Some(tp) => encode_table_pos_json(&mut out, tp),
        }
        out.push_str(",\"semantics\":");
        encode_semantics_json(&mut out, &b.semantics);
        out.push_str(",\"text\":");
        push_escaped_json_str(&mut out, &b.text);
        out.push_str(",\"textLen\":");
        out.push_str(&b.text_len.to_string());
        out.push_str(",\"styleSpans\":[");
        for (si, sp) in b.style_spans.iter().enumerate() {
            if si > 0 {
                out.push(',');
            }
            out.push_str("{\"start\":");
            out.push_str(&sp.start.to_string());
            out.push_str(",\"end\":");
            out.push_str(&sp.end.to_string());
            out.push_str(",\"styles\":");
            encode_style_set_json(&mut out, &sp.styles);
            out.push_str(",\"linkClassification\":");
            match &sp.link {
                None => out.push_str("null"),
                Some(l) => push_escaped_json_str(&mut out, l.classification.as_str()),
            }
            out.push_str(",\"isAtom\":");
            out.push_str(if sp.is_atom { "true" } else { "false" });
            out.push('}');
        }
        out.push_str("],\"decorationSpans\":[");
        for (di, ds) in b.decoration_spans.iter().enumerate() {
            if di > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":");
            push_u64_js_safe(&mut out, ds.id.0);
            out.push_str(",\"role\":");
            push_escaped_json_str(&mut out, ds.role.role_key());
            out.push_str(",\"start\":");
            match ds.start {
                None => out.push_str("null"),
                Some(s) => out.push_str(&s.to_string()),
            }
            out.push_str(",\"end\":");
            match ds.end {
                None => out.push_str("null"),
                Some(e) => out.push_str(&e.to_string()),
            }
            out.push('}');
        }
        out.push_str("],\"widgets\":[");
        for (wi, w) in b.widgets.iter().enumerate() {
            if wi > 0 {
                out.push(',');
            }
            out.push_str("{\"id\":");
            push_u64_js_safe(&mut out, w.id.0);
            out.push_str(",\"role\":");
            push_escaped_json_str(&mut out, w.role.role_key());
            out.push_str(",\"offset\":");
            out.push_str(&w.offset.to_string());
            out.push('}');
        }
        out.push_str("],\"island\":");
        match &b.island {
            None => out.push_str("null"),
            Some(isl) => {
                out.push_str("{\"kind\":");
                push_escaped_json_str(&mut out, &isl.kind);
                out.push_str(",\"supported\":");
                out.push_str(if isl.supported_by_platform {
                    "true"
                } else {
                    "false"
                });
                out.push_str(",\"fallbackRole\":");
                match &isl.active_fallback {
                    None => out.push_str("null"),
                    Some(fb) => push_escaped_json_str(&mut out, fb.role.as_str()),
                }
                out.push('}');
            }
        }
        out.push_str(",\"placeholder\":");
        match &b.placeholder {
            None => out.push_str("null"),
            Some(ph) => {
                out.push_str("{\"kindLabel\":");
                push_escaped_json_str(&mut out, &ph.bounded_kind_label);
                out.push_str(",\"reason\":");
                push_escaped_json_str(&mut out, ph.reason.as_str());
                out.push('}');
            }
        }
        out.push('}');
    }
    out.push_str("]}");
    out
}

/// Formats a [`Marker`] into plain ASCII for human pretty-printing and reference display (`§7.2`).
#[must_use]
pub fn format_marker_ascii(marker: Marker, checked: Option<bool>) -> String {
    match marker.style {
        MarkerStyle::Disc => "*".to_owned(),
        MarkerStyle::Circle => "o".to_owned(),
        MarkerStyle::Square => "-".to_owned(),
        MarkerStyle::Decimal => format!("{}.", marker.ordinal),
        MarkerStyle::LowerAlpha => format!("{}.", ordinal_to_lower_alpha(marker.ordinal)),
        MarkerStyle::LowerRoman => format!("{}.", ordinal_to_lower_roman(marker.ordinal)),
        MarkerStyle::Checkbox => {
            if checked.unwrap_or(false) {
                "[x]".to_owned()
            } else {
                "[ ]".to_owned()
            }
        }
    }
}

fn ordinal_to_lower_alpha(mut n: u32) -> String {
    if n == 0 {
        return "a".to_owned();
    }
    let mut chars = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        chars.push((b'a' + (rem as u8)) as char);
        n = (n - 1) / 26;
    }
    chars.into_iter().rev().collect()
}

fn ordinal_to_lower_roman(mut n: u32) -> String {
    if n == 0 || n > 3_999 {
        return n.to_string();
    }
    const PAIRS: &[(u32, &str)] = &[
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut out = String::new();
    for &(val, sym) in PAIRS {
        while n >= val {
            out.push_str(sym);
            n -= val;
        }
    }
    out
}

/// Plain-text human-readable pretty printer for [`RenderProjection`] (`§14.1`).
#[must_use]
pub fn pretty_print_projection(proj: &RenderProjection) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "RenderProjection(epoch={}, unit={}, theme={}, editable={})",
        proj.epoch,
        proj.offset_unit.as_str(),
        proj.theme_mode.as_str(),
        proj.editable
    );
    for b in &proj.blocks {
        let indent = "  ".repeat(usize::from(b.nesting_depth.saturating_sub(1)));
        let marker_prefix = match b.marker {
            Some(m) => format!("{} ", format_marker_ascii(m, b.semantics.state.checked)),
            None => String::new(),
        };
        let _ = writeln!(
            out,
            "{indent}[#{id} {role} a11y={a11y}] {marker_prefix}{text:?}",
            id = b.id,
            role = b.role.as_str(),
            a11y = b.semantics.role.as_str(),
            text = b.text
        );
    }
    out
}
