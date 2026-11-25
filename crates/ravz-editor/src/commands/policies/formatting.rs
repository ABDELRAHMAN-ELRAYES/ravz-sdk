use ravz_doc::kernel::{Operation, Selection, TextPosition, TransactionPlan};
use ravz_doc::richtext::{Mark, MarkKind};
use ravz_doc::{BlockRegistry, Document, TextCapability};

use crate::error::EditorError;
use crate::selection::{ordered_range_endpoints, range_has_mark_everywhere, validate_selection};
use crate::state::EditorState;

use super::PlannedAction;

enum MarkOpKind {
    Apply(Mark),
    Remove(MarkKind),
}

pub fn plan_toggle_mark(
    state: &EditorState,
    mark_kind: MarkKind,
) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;

    match &state.selection {
        Selection::Collapsed(pos) => {
            let block =
                state
                    .doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;
            let def = state.registry.get(&block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: block.block_type.as_str().to_owned(),
                }
            })?;
            if def.text_capability != TextCapability::RichText {
                return Err(EditorError::CannotExecute {
                    command: "ToggleMark",
                    reason: "block does not support rich-text marks",
                });
            }
            if mark_kind == MarkKind::Link
                || mark_kind == MarkKind::TextColor
                || mark_kind == MarkKind::Highlight
            {
                return Err(EditorError::CannotExecute {
                    command: "ToggleMark",
                    reason: "use ApplyMark / RemoveMark / ApplyLink for parameterized marks",
                });
            }

            let mut next_marks = state.stored_marks.clone();
            if next_marks.contains_kind(mark_kind) {
                next_marks.remove_kind(mark_kind);
            } else {
                let mark = simple_mark_from_kind(mark_kind)?;
                next_marks.insert(mark)?;
            }
            Ok(PlannedAction::StateOnly {
                selection: None,
                stored_marks: Some(next_marks),
            })
        }
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let remove =
                range_has_mark_everywhere(start, end, mark_kind, &state.doc, &state.registry)?;
            let ops = build_cross_block_mark_ops(
                start,
                end,
                &state.doc,
                &state.registry,
                if remove {
                    MarkOpKind::Remove(mark_kind)
                } else {
                    MarkOpKind::Apply(simple_mark_from_kind(mark_kind)?)
                },
            )?;
            if ops.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "ToggleMark",
                    reason: "selection covers no rich-text content",
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_selection(state.selection.clone())
                    .force_new_group(),
            ))
        }
        Selection::None | Selection::Block(_) => Err(EditorError::CannotExecute {
            command: "ToggleMark",
            reason: "requires a text selection",
        }),
    }
}

pub fn plan_apply_link(
    state: &EditorState,
    href: &str,
    title: Option<String>,
) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;
    let link_mark = Mark::link(href, title)?;

    match &state.selection {
        Selection::Collapsed(pos) => {
            let block =
                state
                    .doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;
            let def = state.registry.get(&block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: block.block_type.as_str().to_owned(),
                }
            })?;
            if def.text_capability != TextCapability::RichText {
                return Err(EditorError::CannotExecute {
                    command: "ApplyLink",
                    reason: "block does not support rich-text marks",
                });
            }
            let mut next_marks = state.stored_marks.clone();
            next_marks.insert(link_mark)?;
            Ok(PlannedAction::StateOnly {
                selection: None,
                stored_marks: Some(next_marks),
            })
        }
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let ops = build_cross_block_mark_ops(
                start,
                end,
                &state.doc,
                &state.registry,
                MarkOpKind::Apply(link_mark),
            )?;
            if ops.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "ApplyLink",
                    reason: "selection covers no rich-text content",
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_selection(state.selection.clone())
                    .force_new_group(),
            ))
        }
        Selection::None | Selection::Block(_) => Err(EditorError::CannotExecute {
            command: "ApplyLink",
            reason: "requires a text selection",
        }),
    }
}

pub fn plan_remove_link(state: &EditorState) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;
    match &state.selection {
        Selection::Collapsed(_) => {
            let mut next_marks = state.stored_marks.clone();
            next_marks.remove_kind(MarkKind::Link);
            Ok(PlannedAction::StateOnly {
                selection: None,
                stored_marks: Some(next_marks),
            })
        }
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let ops = build_cross_block_mark_ops(
                start,
                end,
                &state.doc,
                &state.registry,
                MarkOpKind::Remove(MarkKind::Link),
            )?;
            if ops.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "RemoveLink",
                    reason: "selection covers no rich-text content",
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_selection(state.selection.clone())
                    .force_new_group(),
            ))
        }
        Selection::None | Selection::Block(_) => Err(EditorError::CannotExecute {
            command: "RemoveLink",
            reason: "requires a text selection",
        }),
    }
}

fn build_cross_block_mark_ops(
    start: TextPosition,
    end: TextPosition,
    doc: &Document,
    registry: &BlockRegistry,
    kind: MarkOpKind,
) -> Result<Vec<Operation>, EditorError> {
    let order = doc.traverse_preorder();
    let s_idx = order.iter().position(|&id| id == start.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: start.block_id.as_u128(),
        },
    )?;
    let e_idx = order.iter().position(|&id| id == end.block_id).ok_or(
        EditorError::InvalidSelectionBlock {
            raw_id: end.block_id.as_u128(),
        },
    )?;

    let mut ops = Vec::new();
    for &bid in &order[s_idx..=e_idx] {
        let Some(block) = doc.block(bid) else {
            continue;
        };
        let Some(def) = registry.get(&block.block_type) else {
            continue;
        };
        if def.text_capability != TextCapability::RichText {
            continue;
        }
        let s_off = if bid == start.block_id {
            start.offset
        } else {
            0
        };
        let e_off = if bid == end.block_id {
            end.offset
        } else {
            block.content.len_utf8()
        };
        if s_off >= e_off {
            continue;
        }
        match &kind {
            MarkOpKind::Apply(m) => ops.push(Operation::ApplyMark {
                block_id: bid,
                start: s_off,
                end: e_off,
                mark: m.clone(),
            }),
            MarkOpKind::Remove(mk) => ops.push(Operation::RemoveMark {
                block_id: bid,
                start: s_off,
                end: e_off,
                mark_kind: *mk,
            }),
        }
    }
    Ok(ops)
}

fn simple_mark_from_kind(kind: MarkKind) -> Result<Mark, EditorError> {
    match kind {
        MarkKind::Bold => Ok(Mark::Bold),
        MarkKind::Italic => Ok(Mark::Italic),
        MarkKind::Underline => Ok(Mark::Underline),
        MarkKind::Strikethrough => Ok(Mark::Strikethrough),
        MarkKind::InlineCode => Ok(Mark::InlineCode),
        MarkKind::Link | MarkKind::TextColor | MarkKind::Highlight => {
            Err(EditorError::CannotExecute {
                command: "ToggleMark",
                reason: "use ApplyMark / ApplyLink for parameterized marks",
            })
        }
    }
}

pub fn plan_apply_mark(state: &EditorState, mark: Mark) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;
    mark.validate()?;

    match &state.selection {
        Selection::Collapsed(pos) => {
            let block =
                state
                    .doc
                    .block(pos.block_id)
                    .ok_or(EditorError::InvalidSelectionBlock {
                        raw_id: pos.block_id.as_u128(),
                    })?;
            let def = state.registry.get(&block.block_type).ok_or_else(|| {
                EditorError::SelectionCapabilityInvalid {
                    type_id: block.block_type.as_str().to_owned(),
                }
            })?;
            if def.text_capability != TextCapability::RichText {
                return Err(EditorError::CannotExecute {
                    command: "ApplyMark",
                    reason: "block does not support rich-text marks",
                });
            }
            let mut next_marks = state.stored_marks.clone();
            next_marks.insert(mark)?;
            Ok(PlannedAction::StateOnly {
                selection: None,
                stored_marks: Some(next_marks),
            })
        }
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let ops = build_cross_block_mark_ops(
                start,
                end,
                &state.doc,
                &state.registry,
                MarkOpKind::Apply(mark),
            )?;
            if ops.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "ApplyMark",
                    reason: "selection covers no rich-text content",
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(ravz_doc::kernel::TransactionKind::Formatting)
                    .with_selection(state.selection.clone())
                    .force_new_group(),
            ))
        }
        Selection::None | Selection::Block(_) => Err(EditorError::CannotExecute {
            command: "ApplyMark",
            reason: "requires a text selection",
        }),
    }
}

pub fn plan_remove_mark(
    state: &EditorState,
    mark_kind: MarkKind,
) -> Result<PlannedAction, EditorError> {
    validate_selection(&state.selection, &state.doc, &state.registry)?;

    match &state.selection {
        Selection::Collapsed(_) => {
            let mut next_marks = state.stored_marks.clone();
            next_marks.remove_kind(mark_kind);
            Ok(PlannedAction::StateOnly {
                selection: None,
                stored_marks: Some(next_marks),
            })
        }
        Selection::TextRange { anchor, focus, .. } => {
            let (start, end) = ordered_range_endpoints(*anchor, *focus, &state.doc)?;
            let ops = build_cross_block_mark_ops(
                start,
                end,
                &state.doc,
                &state.registry,
                MarkOpKind::Remove(mark_kind),
            )?;
            if ops.is_empty() {
                return Err(EditorError::CannotExecute {
                    command: "RemoveMark",
                    reason: "selection covers no rich-text content",
                });
            }
            Ok(PlannedAction::Transaction(
                TransactionPlan::new(ops)
                    .with_kind(ravz_doc::kernel::TransactionKind::Formatting)
                    .with_selection(state.selection.clone())
                    .force_new_group(),
            ))
        }
        Selection::None | Selection::Block(_) => Err(EditorError::CannotExecute {
            command: "RemoveMark",
            reason: "requires a text selection",
        }),
    }
}
