//! Bounded JSON wire codec between the headless Rust engine and platform JSI/native bridges.

mod decode;
mod encode;
mod helpers;

use crate::ravz_doc::UnknownBlockPolicy;
use crate::ravz_editor::{EditorConfig, EditorMode};

pub use decode::{decode_command, decode_create_config, decode_intent, decode_selection};
pub use encode::{encode_delta, encode_full_snapshot, encode_slice};

/// Maximum input payload accepted for commands, intents, or selections (`4 MiB`).
pub const MAX_FFI_COMMAND_BYTES: usize = 4 * 1024 * 1024;
/// Sibling count above which `encode_delta` switches to `O(touched)` `parentPatches` (`ADR-P07`).
pub const INLINE_PARENT_CHILDREN_THRESHOLD: usize = 256;
/// Maximum per-transaction inserted/removed IDs in a single `parentPatches` entry before falling back to full list.
pub const MAX_PARENT_PATCH_ITEMS: usize = 64;

#[derive(Clone, Debug)]
pub struct CreateConfig {
    pub seed_hi: u64,
    pub seed_lo: u64,
    pub empty_document: bool,
    pub editor_config: EditorConfig,
    pub initial_mode: EditorMode,
    pub manual_clock_ms: Option<u64>,
    pub unknown_block_policy: UnknownBlockPolicy,
}

impl Default for CreateConfig {
    fn default() -> Self {
        Self {
            seed_hi: 0x5241_565A_0000_0001,
            seed_lo: 0x5241_565A_0000_0002,
            empty_document: false,
            editor_config: EditorConfig::default(),
            initial_mode: EditorMode::Editable,
            manual_clock_ms: None,
            unknown_block_policy: UnknownBlockPolicy::Reject,
        }
    }
}
