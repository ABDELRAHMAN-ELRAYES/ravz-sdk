//! Deterministic test doubles, independent naive oracles, and seeded PRNG session drivers
//! (`#[cfg(any(test, feature = "testing"))]`, `§12.6`, `§14.5`, `§18`).

pub mod fake_layout;
pub mod generators;
pub mod oracles;

pub use fake_layout::{FakeLayout, FakeLayoutConfig};
pub use generators::{run_random_editor_render_session, SessionRunSummary};
pub use oracles::{
    naive_list_ordinals, naive_per_scalar_segments, naive_selection_fragments,
    naive_semantics_role_for_kind,
};
