//! Closed style-role vocabulary (`roles`), generated seed design tokens (`tokens`), and pure
//! fixed-point role resolution (`resolve`, `ADR R08`).

pub mod resolve;
pub mod roles;
pub mod tokens;

pub use resolve::{resolve_role, ResolvedStyle};
pub use roles::{
    BlockRole, DecorationRole, InlineRole, RoleSpec, StyleRef, StyleSet, ALL_ROLE_SPECS,
};
pub use tokens::{
    lookup_semantic_token, GeneratedTokenEntry, RawTokenValue, TOKEN_CONTRACT_VERSION,
};
