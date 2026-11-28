//! Re-exports generated seed token constants from `contracts/tokens/tokens.json`.

#[path = "tokens_generated.rs"]
mod tokens_generated;

pub use tokens_generated::{
    GeneratedTokenEntry, RawTokenValue, GENERATED_TOKENS, SUPPORTED_TOKEN_MODES,
    TOKEN_CONTRACT_VERSION,
};

use crate::config::ThemeMode;

/// Looks up a resolved seed semantic token by `(mode, semantic_key)` from the generated contract table.
#[must_use]
pub fn lookup_semantic_token(
    mode: ThemeMode,
    semantic_key: &str,
) -> Option<&'static GeneratedTokenEntry> {
    let mode_str = mode.as_str();
    GENERATED_TOKENS
        .iter()
        .find(|entry| entry.mode == mode_str && entry.key == semantic_key)
}
