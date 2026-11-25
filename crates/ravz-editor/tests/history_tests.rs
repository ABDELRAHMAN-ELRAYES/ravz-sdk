use ravz_doc::kernel::{CoalesceHint, ExecutedOp, MarkSet, Operation, Selection, TextPosition};
use ravz_doc::BlockId;
use ravz_editor::history::*;

fn dummy_exec(block_id: BlockId, offset: usize, text: &str) -> ExecutedOp {
    ExecutedOp {
        forward: Operation::InsertText {
            block_id,
            offset,
            text: text.to_owned(),
            marks: MarkSet::new(),
        },
        inverse: Operation::DeleteText {
            block_id,
            start: offset,
            end: offset + text.len(),
        },
    }
}

#[test]
fn coalesces_within_clock_window_and_splits_on_expiry_or_cursor_jump() {
    let b1 = BlockId::new(1).unwrap();
    let mut stack = HistoryStack::new(HistoryConfig {
        max_depth: 50,
        max_bytes: 1024 * 1024,
        group_window_ms: 500,
    });

    // Keystroke 1 at t=100ms
    stack.record_commit(
        100,
        vec![dummy_exec(b1, 0, "h")],
        Selection::Collapsed(TextPosition::new(b1, 0)),
        Selection::Collapsed(TextPosition::new(b1, 1)),
        CoalesceHint::Typing {
            block_id: b1,
            end_offset: 1,
        },
        false,
    );
    // Keystroke 2 at t=350ms (within 500ms, contiguous offset 1) -> coalesces
    stack.record_commit(
        350,
        vec![dummy_exec(b1, 1, "i")],
        Selection::Collapsed(TextPosition::new(b1, 1)),
        Selection::Collapsed(TextPosition::new(b1, 2)),
        CoalesceHint::Typing {
            block_id: b1,
            end_offset: 2,
        },
        false,
    );
    assert_eq!(stack.undo_len(), 1);
    let top = stack.top_undo().unwrap();
    assert_eq!(top.forward_ops.len(), 2);
    assert_eq!(top.inverse_ops.len(), 2);
    assert_eq!(
        top.selection_before,
        Selection::Collapsed(TextPosition::new(b1, 0))
    );
    assert_eq!(
        top.selection_after,
        Selection::Collapsed(TextPosition::new(b1, 2))
    );

    // Keystroke 3 at t=900ms (900 - 350 = 550ms > 500ms) -> new group!
    stack.record_commit(
        900,
        vec![dummy_exec(b1, 2, "!")],
        Selection::Collapsed(TextPosition::new(b1, 2)),
        Selection::Collapsed(TextPosition::new(b1, 3)),
        CoalesceHint::Typing {
            block_id: b1,
            end_offset: 3,
        },
        false,
    );
    assert_eq!(stack.undo_len(), 2);

    // Cursor jump to offset 0 even within 10ms -> new group!
    stack.record_commit(
        910,
        vec![dummy_exec(b1, 0, ">")],
        Selection::Collapsed(TextPosition::new(b1, 0)),
        Selection::Collapsed(TextPosition::new(b1, 1)),
        CoalesceHint::Typing {
            block_id: b1,
            end_offset: 1,
        },
        false,
    );
    assert_eq!(stack.undo_len(), 3);
}

#[test]
fn enforces_max_depth_and_byte_budget_eviction() {
    let b1 = BlockId::new(1).unwrap();
    let mut stack = HistoryStack::new(HistoryConfig {
        max_depth: 3,
        max_bytes: 2048,
        group_window_ms: 500,
    });

    for i in 0..10 {
        stack.record_commit(
            (i as u64) * 1000,
            vec![dummy_exec(b1, i, "x")],
            Selection::Collapsed(TextPosition::new(b1, i)),
            Selection::Collapsed(TextPosition::new(b1, i + 1)),
            CoalesceHint::Typing {
                block_id: b1,
                end_offset: i + 1,
            },
            true,
        );
    }
    assert_eq!(stack.undo_len(), 3);
    assert!(stack.tracked_bytes() <= 2048);
}

#[test]
fn empty_undo_redo_returns_his_error_codes() {
    let mut stack = HistoryStack::default();
    assert_eq!(stack.pop_undo().unwrap_err().code(), "HIS-NOTHING-TO-UNDO");
    assert_eq!(stack.pop_redo().unwrap_err().code(), "HIS-NOTHING-TO-REDO");
}
