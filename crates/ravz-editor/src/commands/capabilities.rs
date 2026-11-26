//! Cached, incrementally invalidated toolbar/menu [`Capabilities`] (`ADR-E08` / Section 11.2).

use ravz_doc::kernel::Selection;
use ravz_doc::richtext::MarkSet;
use ravz_doc::{builtin, BlockTypeId, PropertyValue};

use crate::commands::Command;
use crate::selection::resolve_selection_marks;
use crate::state::{EditorMode, EditorState};

/// Computed availability and active-state summary for UI toolbars and menus.
///
/// Computed strictly from [`EditorState`]; UI layers read this struct rather than guessing from DOM
/// or view trees.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Capabilities {
    pub revision: u64,
    pub is_read_only: bool,
    pub is_composing: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_split: bool,
    pub can_merge_backward: bool,
    pub can_indent: bool,
    pub can_outdent: bool,
    pub active_block_type: Option<BlockTypeId>,
    pub heading_level: Option<i64>,
    pub todo_checked: Option<bool>,
    pub active_marks: MarkSet,
    pub partial_marks: MarkSet,
}

/// Computes [`Capabilities`] from scratch without consulting any cache (used on cache misses and in
/// differential staleness tests).
#[must_use]
pub fn compute_capabilities_uncached(state: &EditorState) -> Capabilities {
    let focus_block_id = match &state.selection {
        Selection::Collapsed(p) => Some(p.block_id),
        Selection::TextRange { focus, .. } => Some(focus.block_id),
        Selection::Block(ids) => ids.first().copied(),
        Selection::None => None,
    };

    let focus_block = focus_block_id.and_then(|id| state.doc.block(id));
    let active_block_type = focus_block.map(|b| b.block_type.clone());
    let heading_level = focus_block.and_then(|b| {
        if b.block_type.as_str() == builtin::HEADING {
            match b.properties.get("level") {
                Some(PropertyValue::Int(lvl)) => Some(*lvl),
                _ => None,
            }
        } else {
            None
        }
    });
    let todo_checked = focus_block.and_then(|b| {
        if b.block_type.as_str() == builtin::TODO_ITEM {
            match b.properties.get("checked") {
                Some(PropertyValue::Bool(checked)) => Some(*checked),
                _ => None,
            }
        } else {
            None
        }
    });

    let (active_marks, partial_marks) = resolve_selection_marks(
        &state.selection,
        &state.stored_marks,
        &state.doc,
        &state.registry,
    );

    let (can_indent, can_outdent) = match focus_block_id {
        Some(bid) => (
            Command::IndentBlock { block_id: bid }.can_execute(state),
            Command::OutdentBlock { block_id: bid }.can_execute(state),
        ),
        None => (false, false),
    };

    Capabilities {
        revision: state.revision,
        is_read_only: state.is_read_only(),
        is_composing: state.has_active_composition(),
        can_undo: !state.is_read_only() && state.history.can_undo(),
        can_redo: !state.is_read_only() && state.history.can_redo(),
        can_split: Command::SplitBlockAtSelection.can_execute(state),
        can_merge_backward: Command::MergeWithPreviousBlock.can_execute(state),
        can_indent,
        can_outdent,
        active_block_type,
        heading_level,
        todo_checked,
        active_marks,
        partial_marks,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct CacheKey {
    revision: u64,
    selection: Selection,
    stored_marks: MarkSet,
    mode: EditorMode,
    is_composing: bool,
    can_undo: bool,
    can_redo: bool,
}

/// Exactness-preserving cache for [`Capabilities`].
#[derive(Clone, Default, Debug)]
pub struct CapabilitiesCache {
    cached: Option<(CacheKey, Capabilities)>,
}

impl CapabilitiesCache {
    #[must_use]
    pub const fn new() -> Self {
        Self { cached: None }
    }

    pub fn invalidate(&mut self) {
        self.cached = None;
    }

    #[must_use]
    pub fn get_or_compute(&mut self, state: &EditorState) -> Capabilities {
        let key = CacheKey {
            revision: state.revision,
            selection: state.selection.clone(),
            stored_marks: state.stored_marks.clone(),
            mode: state.mode,
            is_composing: state.has_active_composition(),
            can_undo: state.history.can_undo(),
            can_redo: state.history.can_redo(),
        };
        if let Some((prev_key, prev_val)) = &self.cached {
            if *prev_key == key {
                return prev_val.clone();
            }
        }
        let fresh = compute_capabilities_uncached(state);
        self.cached = Some((key, fresh.clone()));
        fresh
    }
}
