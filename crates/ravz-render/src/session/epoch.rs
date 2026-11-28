//! `RenderEpoch`, `Update`, `ResetUpdate`, and `ContextSignals` wire types (`§9.1`, `§9.8`).

use std::fmt;

use ravz_doc::kernel::SelectionDirection;
use ravz_doc::Diagnostic;
use ravz_editor::EditorMode;

use crate::config::{OffsetUnit, ThemeMode};
use crate::patch::{
    encode_decoration_patch_json, encode_patch_op_json, DecorationPatchOp, PatchOp,
};
use crate::selection::SelectionView;
use crate::tree::build::{encode_render_tree_canonical, push_block_id_json, push_u64_js_safe};
use crate::tree::{CompositionAnnotation, ProjectedDecorationSet, RenderTree};
use crate::views::island::push_escaped_json_str;

/// Session-scoped monotonic counter of emitted render updates (`§9.1`, `ADR R02`, `contracts/README.md`).
///
/// Distinct from `ravz-editor`'s local revision, protocol version, and document schema version.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Debug)]
pub struct RenderEpoch(pub u64);

impl RenderEpoch {
    pub const ZERO: Self = Self(0);

    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn as_u64(self) -> u64 {
        self.0
    }

    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl fmt::Display for RenderEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Reason an update used a full-tree [`UpdateBody::Reset`] instead of incremental patches (`§9.3`, `§9.9`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ResetReason {
    InitialReset,
    ExplicitReset,
    DocumentReplaced,
    DiscontinuousChanges,
    RegistryChanged,
    EconomyRule,
}

impl ResetReason {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InitialReset => "initialReset",
            Self::ExplicitReset => "explicitReset",
            Self::DocumentReplaced => "documentReplaced",
            Self::DiscontinuousChanges => "discontinuousChanges",
            Self::RegistryChanged => "registryChanged",
            Self::EconomyRule => "economyRule",
        }
    }
}

/// Non-tree context signals riding alongside an [`Update`] (`§9.8` — theme/mode/IME changes never
/// require content tree patches).
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct ContextSignals {
    pub theme_changed: Option<(ThemeMode, u32)>,
    pub editor_mode_changed: Option<EditorMode>,
    pub composition_changed: bool,
    pub composition: Option<CompositionAnnotation>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Explicit output of [`crate::session::RenderSession::reset`] (`§9.1`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ResetUpdate {
    pub to_epoch: RenderEpoch,
    pub reason: ResetReason,
    pub tree: RenderTree,
    pub decorations: ProjectedDecorationSet,
    pub selection: SelectionView,
    pub signals: ContextSignals,
}

/// Payload of [`Update`]: either incremental patches or an automatic reset fallback (`§9.1`, `§9.9`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UpdateBody {
    Incremental {
        content_ops: Vec<PatchOp>,
        decoration_ops: Vec<DecorationPatchOp>,
    },
    Reset {
        reason: ResetReason,
        tree: RenderTree,
        decorations: ProjectedDecorationSet,
    },
}

/// Multi-channel update emitted by [`crate::session::RenderSession::update`] (`§9.1`, `REN-014`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Update {
    pub from_epoch: RenderEpoch,
    pub to_epoch: RenderEpoch,
    pub offset_unit: OffsetUnit,
    pub body: UpdateBody,
    pub selection: Option<SelectionView>,
    pub signals: ContextSignals,
}

/// Encodes [`SelectionView`] to canonical JSON (`§6.5`).
pub fn encode_selection_view_json(out: &mut String, sel: &SelectionView, unit: OffsetUnit) {
    match sel {
        SelectionView::None => out.push_str("{\"kind\":\"none\"}"),
        SelectionView::Caret {
            block_id,
            offset,
            affinity,
        } => {
            out.push_str("{\"kind\":\"caret\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push_str(",\"offset\":");
            out.push_str(&offset.to_string());
            out.push_str(",\"affinity\":");
            push_escaped_json_str(out, affinity.as_str());
            out.push_str(",\"unit\":");
            push_escaped_json_str(out, unit.as_str());
            out.push('}');
        }
        SelectionView::Range {
            anchor,
            focus,
            direction,
        } => {
            out.push_str("{\"kind\":\"range\",\"anchor\":{\"blockId\":");
            push_block_id_json(out, anchor.block_id);
            out.push_str(",\"offset\":");
            out.push_str(&anchor.offset.to_string());
            out.push_str("},\"focus\":{\"blockId\":");
            push_block_id_json(out, focus.block_id);
            out.push_str(",\"offset\":");
            out.push_str(&focus.offset.to_string());
            out.push_str("},\"direction\":");
            push_escaped_json_str(
                out,
                match direction {
                    SelectionDirection::Forward => "forward",
                    SelectionDirection::Backward => "backward",
                },
            );
            out.push_str(",\"unit\":");
            push_escaped_json_str(out, unit.as_str());
            out.push('}');
        }
        SelectionView::Blocks(ids) => {
            out.push_str("{\"kind\":\"blocks\",\"blockIds\":[");
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_block_id_json(out, *id);
            }
            out.push_str("]}");
        }
        SelectionView::Node { block_id } => {
            out.push_str("{\"kind\":\"node\",\"blockId\":");
            push_block_id_json(out, *block_id);
            out.push('}');
        }
    }
}

fn encode_signals_json(out: &mut String, signals: &ContextSignals) {
    out.push_str("{\"themeChanged\":");
    match signals.theme_changed {
        None => out.push_str("null"),
        Some((mode, ver)) => {
            out.push_str("{\"mode\":");
            push_escaped_json_str(out, mode.as_str());
            out.push_str(",\"tokenContractVersion\":");
            out.push_str(&ver.to_string());
            out.push('}');
        }
    }
    out.push_str(",\"editorModeChanged\":");
    match signals.editor_mode_changed {
        None => out.push_str("null"),
        Some(m) => push_escaped_json_str(
            out,
            match m {
                EditorMode::Editable => "editable",
                EditorMode::ReadOnly => "readOnly",
            },
        ),
    }
    out.push_str(",\"compositionChanged\":");
    out.push_str(if signals.composition_changed {
        "true"
    } else {
        "false"
    });
    out.push_str(",\"diagnosticsCount\":");
    out.push_str(&signals.diagnostics.len().to_string());
    out.push('}');
}

/// Encodes [`ResetUpdate`] to canonical JSON.
#[must_use]
pub fn encode_reset_update_canonical(reset: &ResetUpdate) -> String {
    let mut out = String::from("{\"kind\":\"reset\",\"toEpoch\":");
    push_u64_js_safe(&mut out, reset.to_epoch.as_u64());
    out.push_str(",\"reason\":");
    push_escaped_json_str(&mut out, reset.reason.as_str());
    out.push_str(",\"tree\":");
    out.push_str(&encode_render_tree_canonical(&reset.tree));
    out.push_str(",\"selection\":");
    encode_selection_view_json(&mut out, &reset.selection, reset.tree.context.offset_unit);
    out.push_str(",\"signals\":");
    encode_signals_json(&mut out, &reset.signals);
    out.push('}');
    out
}

/// Encodes [`Update`] to canonical JSON (`§6.5`, `§9.9` economy size model).
#[must_use]
pub fn encode_update_canonical(update: &Update) -> String {
    let mut out = String::from("{\"fromEpoch\":");
    push_u64_js_safe(&mut out, update.from_epoch.as_u64());
    out.push_str(",\"toEpoch\":");
    push_u64_js_safe(&mut out, update.to_epoch.as_u64());
    out.push_str(",\"offsetUnit\":");
    push_escaped_json_str(&mut out, update.offset_unit.as_str());
    match &update.body {
        UpdateBody::Incremental {
            content_ops,
            decoration_ops,
        } => {
            out.push_str(",\"mode\":\"incremental\",\"contentOps\":[");
            for (i, op) in content_ops.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_patch_op_json(&mut out, op);
            }
            out.push_str("],\"decorationOps\":[");
            for (i, dop) in decoration_ops.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_decoration_patch_json(&mut out, dop);
            }
            out.push(']');
        }
        UpdateBody::Reset { reason, tree, .. } => {
            out.push_str(",\"mode\":\"reset\",\"reason\":");
            push_escaped_json_str(&mut out, reason.as_str());
            out.push_str(",\"tree\":");
            out.push_str(&encode_render_tree_canonical(tree));
        }
    }
    out.push_str(",\"selection\":");
    match &update.selection {
        None => out.push_str("null"),
        Some(sel) => encode_selection_view_json(&mut out, sel, update.offset_unit),
    }
    out.push_str(",\"signals\":");
    encode_signals_json(&mut out, &update.signals);
    out.push('}');
    out
}
