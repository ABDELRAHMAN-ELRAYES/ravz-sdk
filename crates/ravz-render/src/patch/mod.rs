//! Incremental render patch operations (`op`), `O(tree)` tree diff (`diff`), and total atomic
//! patch application (`apply`, `§9.2`..`§9.4`, `ADR R02`).

pub mod apply;
pub mod diff;
pub mod op;

pub use apply::{apply_content_op, apply_decoration_patches, apply_patches};
pub use diff::{diff_decorations, diff_trees};
pub use op::{
    encode_decoration_patch_json, encode_patch_op_json, DecorationPatchOp, PatchOp, SiblingAnchor,
};
