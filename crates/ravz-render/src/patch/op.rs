//! Anchor-addressed content and decoration patch operations (`§9.2`, `ADR R02`).

use ravz_doc::{BlockId, ParentId};
use ravz_editor::plugins::DecorationId;

use crate::config::OffsetUnit;
use crate::derive::{DerivedTableGrid, Marker, TablePos};
use crate::ports::a11y::{DecorationA11yPolicy, Semantics};
use crate::style::{BlockRole, InlineRole, StyleSet};
use crate::tree::build::{
    encode_attrs_json, encode_block_node_ref_into, encode_content_json, encode_run_json,
    encode_semantics_json, encode_style_set_json, encode_table_pos_json, push_block_id_json,
};
use crate::tree::{
    BlockNodeHandle, Content, LinkRef, ProjectedDecoration, ProjectedDecorationTarget, Run,
};
use crate::views::island::push_escaped_json_str;
use crate::views::{
    AttrKey, Attrs, ChildrenLayoutHint, IslandDescriptor, PlaceholderDescriptor, ViewClass,
};

/// Stable sibling anchor used by `BlockInsert` and `BlockMove` (`§9.2`, `§13.2` — never an array index).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SiblingAnchor {
    FirstChild,
    AfterSibling(BlockId),
}

/// Content-channel incremental patch operation (`§9.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PatchOp {
    BlockInsert {
        parent: ParentId,
        anchor: SiblingAnchor,
        subtree: BlockNodeHandle,
    },
    BlockRemove {
        block_id: BlockId,
    },
    BlockMove {
        block_id: BlockId,
        new_parent: ParentId,
        anchor: SiblingAnchor,
    },
    BlockRetag {
        block_id: BlockId,
        kind: String,
        class: ViewClass,
        role: BlockRole,
        children_layout: ChildrenLayoutHint,
        nesting_depth: u16,
        editable: bool,
        attrs: Attrs,
        marker: Option<Marker>,
        table: Option<TablePos>,
        table_grid: Option<DerivedTableGrid>,
        island: Option<IslandDescriptor>,
        placeholder: Option<PlaceholderDescriptor>,
        semantics: Semantics,
    },
    BlockAttrs {
        block_id: BlockId,
        nesting_depth: u16,
        editable: bool,
        set_attrs: Attrs,
        unset_attrs: Vec<AttrKey>,
        marker: Option<Marker>,
        table: Option<TablePos>,
        table_grid: Option<DerivedTableGrid>,
        island: Option<IslandDescriptor>,
        semantics: Semantics,
    },
    TextEdit {
        block_id: BlockId,
        offset: u32,
        deleted_len: u32,
        inserted_runs: Vec<Run>,
        unit: OffsetUnit,
    },
    TextRestyle {
        block_id: BlockId,
        start: u32,
        end: u32,
        add_styles: StyleSet,
        add_link: Option<LinkRef>,
        remove_roles: Vec<InlineRole>,
        unit: OffsetUnit,
    },
    ContentReplace {
        block_id: BlockId,
        content: Content,
    },
}

impl PatchOp {
    #[must_use]
    pub fn target_block_id(&self) -> BlockId {
        match self {
            Self::BlockInsert { subtree, .. } => subtree.id,
            Self::BlockRemove { block_id }
            | Self::BlockMove { block_id, .. }
            | Self::BlockRetag { block_id, .. }
            | Self::BlockAttrs { block_id, .. }
            | Self::TextEdit { block_id, .. }
            | Self::TextRestyle { block_id, .. }
            | Self::ContentReplace { block_id, .. } => *block_id,
        }
    }
}

/// Decoration-channel patch operation (`§8.3`, `§9.2`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DecorationPatchOp {
    Set(ProjectedDecoration),
    Clear { block_id: BlockId, id: DecorationId },
    ClearAll,
}

pub(crate) fn encode_parent_id_json(out: &mut String, parent: ParentId) {
    match parent {
        ParentId::Root => out.push_str("null"),
        ParentId::Block(id) => push_block_id_json(out, id),
    }
}

pub(crate) fn encode_anchor_json(out: &mut String, anchor: SiblingAnchor) {
    match anchor {
        SiblingAnchor::FirstChild => out.push_str("{\"pos\":\"firstChild\"}"),
        SiblingAnchor::AfterSibling(id) => {
            out.push_str("{\"pos\":\"afterSibling\",\"siblingId\":");
            push_block_id_json(out, id);
            out.push('}');
        }
    }
}

/// Encodes a [`PatchOp`] to canonical JSON (`§6.5`, `§9.2`).
pub fn encode_patch_op_json(out: &mut String, op: &PatchOp) {
    match op {
        PatchOp::BlockInsert {
            parent,
            anchor,
            subtree,
        } => {
            out.push_str("{\"op\":\"block.insert\",\"parent\":");
            encode_parent_id_json(out, *parent);
            out.push_str(",\"anchor\":");
            encode_anchor_json(out, *anchor);
            out.push_str(",\"subtree\":");
            encode_block_node_ref_into(out, subtree.as_ref());
            out.push('}');
        }
        PatchOp::BlockRemove { block_id } => {
            out.push_str("{\"op\":\"block.remove\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push('}');
        }
        PatchOp::BlockMove {
            block_id,
            new_parent,
            anchor,
        } => {
            out.push_str("{\"op\":\"block.move\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"newParent\":");
            encode_parent_id_json(out, *new_parent);
            out.push_str(",\"anchor\":");
            encode_anchor_json(out, *anchor);
            out.push('}');
        }
        PatchOp::BlockRetag {
            block_id,
            kind,
            class,
            role,
            children_layout,
            nesting_depth,
            editable,
            attrs,
            marker,
            table,
            table_grid,
            island,
            placeholder,
            semantics,
        } => {
            let temp = crate::tree::BlockNode {
                id: *block_id,
                kind: kind.clone(),
                class: *class,
                role: *role,
                children_layout: *children_layout,
                nesting_depth: *nesting_depth,
                attrs: attrs.clone(),
                content: Content::None,
                marker: *marker,
                table: *table,
                table_grid: table_grid.clone(),
                island: island.clone(),
                placeholder: placeholder.clone(),
                semantics: semantics.clone(),
                editable: *editable,
                children: Vec::new(),
            };
            out.push_str("{\"op\":\"block.retag\",\"node\":");
            crate::tree::build::encode_block_node_header(out, &temp);
            out.push_str("}}");
        }
        PatchOp::BlockAttrs {
            block_id,
            nesting_depth,
            editable,
            set_attrs,
            unset_attrs,
            marker,
            table,
            table_grid,
            island,
            semantics,
        } => {
            out.push_str("{\"op\":\"block.attrs\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"nestingDepth\":");
            out.push_str(&nesting_depth.to_string());
            out.push_str(",\"editable\":");
            out.push_str(if *editable { "true" } else { "false" });
            out.push_str(",\"setAttrs\":");
            encode_attrs_json(out, set_attrs);
            out.push_str(",\"unsetAttrs\":[");
            for (i, k) in unset_attrs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_escaped_json_str(out, k.as_str());
            }
            out.push_str("],\"marker\":");
            match marker {
                None => out.push_str("null"),
                Some(m) => {
                    out.push_str("{\"family\":");
                    push_escaped_json_str(out, m.family.as_str());
                    out.push_str(",\"style\":");
                    push_escaped_json_str(out, m.style.as_str());
                    out.push_str(",\"ordinal\":");
                    out.push_str(&m.ordinal.to_string());
                    out.push_str(",\"depth\":");
                    out.push_str(&m.depth.to_string());
                    out.push('}');
                }
            }
            out.push_str(",\"table\":");
            match table {
                None => out.push_str("null"),
                Some(tp) => encode_table_pos_json(out, tp),
            }
            out.push_str(",\"tableGrid\":");
            crate::tree::build::encode_table_grid_json(out, table_grid.as_ref());
            out.push_str(",\"hasTableGrid\":");
            out.push_str(if table_grid.is_some() {
                "true"
            } else {
                "false"
            });
            out.push_str(",\"hasIsland\":");
            out.push_str(if island.is_some() { "true" } else { "false" });
            out.push_str(",\"semantics\":");
            encode_semantics_json(out, semantics);
            out.push('}');
        }
        PatchOp::TextEdit {
            block_id,
            offset,
            deleted_len,
            inserted_runs,
            unit,
        } => {
            out.push_str("{\"op\":\"text.edit\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"offset\":");
            out.push_str(&offset.to_string());
            out.push_str(",\"deletedLen\":");
            out.push_str(&deleted_len.to_string());
            out.push_str(",\"unit\":");
            push_escaped_json_str(out, unit.as_str());
            out.push_str(",\"insertedRuns\":[");
            for (i, r) in inserted_runs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_run_json(out, r);
            }
            out.push_str("]}");
        }
        PatchOp::TextRestyle {
            block_id,
            start,
            end,
            add_styles,
            add_link,
            remove_roles,
            unit,
        } => {
            out.push_str("{\"op\":\"text.restyle\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"start\":");
            out.push_str(&start.to_string());
            out.push_str(",\"end\":");
            out.push_str(&end.to_string());
            out.push_str(",\"unit\":");
            push_escaped_json_str(out, unit.as_str());
            out.push_str(",\"addStyles\":");
            encode_style_set_json(out, add_styles);
            out.push_str(",\"addLink\":");
            match add_link {
                None => out.push_str("null"),
                Some(lnk) => {
                    out.push_str("{\"href\":");
                    push_escaped_json_str(out, &lnk.href);
                    out.push_str(",\"title\":");
                    match &lnk.title {
                        None => out.push_str("null"),
                        Some(t) => push_escaped_json_str(out, t),
                    }
                    out.push_str(",\"classification\":");
                    push_escaped_json_str(out, lnk.classification.as_str());
                    out.push('}');
                }
            }
            out.push_str(",\"removeRoles\":[");
            for (i, r) in remove_roles.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_escaped_json_str(out, r.as_str());
            }
            out.push_str("]}");
        }
        PatchOp::ContentReplace { block_id, content } => {
            out.push_str("{\"op\":\"content.replace\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"content\":");
            encode_content_json(out, content);
            out.push('}');
        }
    }
}

/// Encodes a [`DecorationPatchOp`] to canonical JSON.
pub fn encode_decoration_patch_json(out: &mut String, op: &DecorationPatchOp) {
    match op {
        DecorationPatchOp::ClearAll => out.push_str("{\"op\":\"decoration.clearAll\"}"),
        DecorationPatchOp::Clear { block_id, id } => {
            out.push_str("{\"op\":\"decoration.clear\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"id\":");
            crate::tree::build::push_u64_js_safe(out, id.0);
            out.push('}');
        }
        DecorationPatchOp::Set(d) => {
            out.push_str("{\"op\":\"decoration.set\",\"id\":");
            crate::tree::build::push_u64_js_safe(out, d.id.0);
            out.push_str(",\"source\":");
            push_escaped_json_str(out, &d.source_namespace);
            out.push_str(",\"role\":");
            push_escaped_json_str(out, d.role.role_key());
            out.push_str(",\"priority\":");
            out.push_str(&d.priority.to_string());
            out.push_str(",\"unit\":");
            push_escaped_json_str(out, d.unit.as_str());
            out.push_str(",\"target\":");
            match d.target {
                ProjectedDecorationTarget::Block { block_id } => {
                    out.push_str("{\"kind\":\"block\",\"blockId\":");
                    push_block_id_json(out, block_id);
                    out.push('}');
                }
                ProjectedDecorationTarget::Widget { block_id, offset } => {
                    out.push_str("{\"kind\":\"widget\",\"blockId\":");
                    push_block_id_json(out, block_id);
                    out.push_str(",\"offset\":");
                    out.push_str(&offset.to_string());
                    out.push('}');
                }
                ProjectedDecorationTarget::InlineRange {
                    block_id,
                    start,
                    end,
                } => {
                    out.push_str("{\"kind\":\"inline\",\"blockId\":");
                    push_block_id_json(out, block_id);
                    out.push_str(",\"start\":");
                    out.push_str(&start.to_string());
                    out.push_str(",\"end\":");
                    out.push_str(&end.to_string());
                    out.push('}');
                }
            }
            out.push_str(",\"a11yPolicy\":");
            match &d.a11y_policy {
                DecorationA11yPolicy::Hidden => out.push_str("{\"mode\":\"hidden\"}"),
                DecorationA11yPolicy::Described { hint } => {
                    out.push_str("{\"mode\":\"described\",\"hint\":");
                    push_escaped_json_str(out, hint);
                    out.push('}');
                }
            }
            out.push('}');
        }
    }
}
