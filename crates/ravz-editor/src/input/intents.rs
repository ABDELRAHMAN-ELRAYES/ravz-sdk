use ravz_doc::BlockId;

use crate::clipboard::slice::DocumentSlice;

/// Granularity unit for backward/forward deletion intents.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DeleteUnit {
    Grapheme,
    Word,
    Line,
}

/// Platform-neutral native input & IME intents dispatched from platform adapters (`Stage 2 §10`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InputIntent {
    InsertText {
        text: String,
    },
    /// Autocorrect / predictive text range replacement carrying UTF-16 code-unit offsets.
    ReplaceRange {
        block_id: BlockId,
        start_utf16: usize,
        end_utf16: usize,
        text: String,
    },
    DeleteBackward {
        unit: DeleteUnit,
    },
    DeleteForward {
        unit: DeleteUnit,
    },
    InsertParagraph,
    InsertHardBreak,
    StartComposition {
        block_id: BlockId,
        offset_utf16: usize,
    },
    UpdateComposition {
        text: String,
        selection_utf16: usize,
    },
    CommitComposition {
        final_text: String,
    },
    CancelComposition,
    PastePlainText {
        text: String,
    },
    PasteSlice {
        slice: DocumentSlice,
    },
}
