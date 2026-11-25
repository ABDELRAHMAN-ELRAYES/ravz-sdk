#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-editor` — Headless pure-Rust `std` editor engine: `state`, block-addressed `selection`,
//! two-phase `commands` and editing policies, `dispatch` (`EditorEngine`), `input` intents and
//! composition, `clipboard` slices, inverse-operation `history`, and `plugins` (extension hooks).

pub mod clipboard;
pub mod commands;
pub mod dispatch;
pub mod error;
pub mod history;
pub mod input;
pub mod plugins;
pub mod selection;
pub mod state;

pub use clipboard::slice::{DocumentSlice, SliceNode, MAX_PASTE_BLOCKS, MAX_SLICE_DEPTH};
pub use commands::{Command, CommandRegistry};
pub use dispatch::{ChangeSubscriber, EditorEngine, SubscriberTopics};
pub use error::EditorError;
pub use input::composition::{minimal_common_diff, CompositionConflictPolicy, CompositionState};
pub use input::intents::{DeleteUnit, InputIntent};
pub use selection::{
    marks_at_position, ordered_range_endpoints, range_has_mark_everywhere, resolve_selection_marks,
    text_position_from_utf16, text_position_to_utf16, validate_selection, validate_text_position,
    Selection, SelectionDirection, TextPosition,
};
pub use state::{EditorConfig, EditorMode, EditorState};
