//! Epoch-governed stateful render session (`RenderSession`), multi-`ChangeSet` coalescing,
//! economy reset rule, and subtree windowing pulls (`§9`, `§13.2`, `ADR R02`, `ADR R11`).

pub mod compact;
pub mod driver;
pub mod epoch;

pub use compact::{should_emit_economy_reset, CompactedChanges};
pub use driver::RenderSession;
pub use epoch::{
    encode_reset_update_canonical, encode_selection_view_json, encode_update_canonical,
    ContextSignals, RenderEpoch, ResetReason, ResetUpdate, Update, UpdateBody,
};
