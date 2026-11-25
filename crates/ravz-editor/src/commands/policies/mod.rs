//! Section 6.4 editing policies: boundary scanning, text/block planning, formatting, and list indentation.

mod boundaries;
mod formatting;
mod indentation;
mod text_and_blocks;

use ravz_doc::kernel::Selection;
use ravz_doc::{builtin, BlockTypeId, Document};

use crate::selection::marks_at_position;

pub use boundaries::{
    append_delete_range_ops, compute_delete_backward_start, compute_delete_forward_end,
};
pub use formatting::{
    plan_apply_link, plan_apply_mark, plan_remove_link, plan_remove_mark, plan_toggle_mark,
};
pub use indentation::{plan_indent_block, plan_outdent_block};
pub use text_and_blocks::{
    plan_delete_backward, plan_delete_forward, plan_delete_selected_blocks,
    plan_delete_selected_blocks_with_id_gen, plan_insert_text, plan_split_block,
};

/// Internal planning outcome separating document transactions from `stored_marks`/selection-only
/// updates and history replays.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PlannedAction {
    Transaction(ravz_doc::kernel::TransactionPlan),
    StateOnly {
        selection: Option<Selection>,
        stored_marks: Option<ravz_doc::richtext::MarkSet>,
    },
    Undo,
    Redo,
}

#[must_use]
pub fn is_list_item_type(type_id: &BlockTypeId) -> bool {
    matches!(
        type_id.as_str(),
        builtin::BULLET_LIST_ITEM | builtin::NUMBERED_LIST_ITEM | builtin::TODO_ITEM
    )
}

#[must_use]
pub fn is_convertible_block_to_paragraph_on_backspace(type_id: &BlockTypeId) -> bool {
    matches!(
        type_id.as_str(),
        builtin::HEADING
            | builtin::QUOTE
            | builtin::CALLOUT
            | builtin::BULLET_LIST_ITEM
            | builtin::NUMBERED_LIST_ITEM
            | builtin::TODO_ITEM
    )
}

/// Synchronizes `stored_marks` whenever selection moves explicitly (`set_selection`).
#[must_use]
pub fn sync_stored_marks_for_selection(
    selection: &Selection,
    doc: &Document,
) -> ravz_doc::richtext::MarkSet {
    match selection {
        Selection::Collapsed(pos) => marks_at_position(*pos, doc),
        _ => ravz_doc::richtext::MarkSet::new(),
    }
}
