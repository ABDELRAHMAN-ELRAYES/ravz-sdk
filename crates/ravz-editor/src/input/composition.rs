use ravz_doc::BlockId;

/// Conflict policy when a mutating command targets a block with an active IME composition (`CMP-003`).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum CompositionConflictPolicy {
    /// Rejects conflicting mutations on the composing block with `CMP-ACTIVE-CONFLICT`.
    #[default]
    RejectWithConflict,
    /// Automatically cancels active transient composition state before executing the mutation.
    AutoCancel,
}

/// Active platform IME composition session (`CMP-001`, `CMP-002`).
///
/// Intermediate `UpdateComposition` updates modify ONLY this struct inside `EditorState`,
/// keeping canonical `Document` and `HistoryStack` isolated until `CommitComposition`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CompositionState {
    pub block_id: BlockId,
    /// Canonical UTF-8 byte offset inside `block_id` where composition started.
    pub range_start: usize,
    /// Original UTF-8 end offset in `block_id` at composition start (equals `range_start` for empty).
    pub initial_replaced_end: usize,
    /// Latest uncommitted IME text shown in the platform view.
    pub composing_text: String,
    /// Latest UTF-16 selection offset inside `composing_text`.
    pub selection_utf16: usize,
    pub active: bool,
}

/// Computes a UTF-8 char-boundary-aligned minimal diff between `old` and `new` using common
/// prefix and suffix trimming.
///
/// Returns `(old_diff_start, old_diff_end, new_diff_slice)` where replacing
/// `old[old_diff_start..old_diff_end]` with `new_diff_slice` transforms `old` into `new`.
#[must_use]
pub fn minimal_common_diff<'a>(old: &str, new: &'a str) -> (usize, usize, &'a str) {
    let mut prefix_bytes = 0usize;
    for (c_old, c_new) in old.chars().zip(new.chars()) {
        if c_old == c_new {
            prefix_bytes += c_old.len_utf8();
        } else {
            break;
        }
    }

    let old_rem = &old[prefix_bytes..];
    let new_rem = &new[prefix_bytes..];

    let mut suffix_bytes = 0usize;
    for (c_old, c_new) in old_rem.chars().rev().zip(new_rem.chars().rev()) {
        if c_old == c_new {
            suffix_bytes += c_old.len_utf8();
        } else {
            break;
        }
    }

    let old_end = old.len().saturating_sub(suffix_bytes);
    let new_end = new.len().saturating_sub(suffix_bytes);
    (prefix_bytes, old_end, &new[prefix_bytes..new_end])
}
