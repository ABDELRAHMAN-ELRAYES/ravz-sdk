//! Render tree representation (`node`), full/subtree/range builders + canonical JSON (`build`),
//! and decoration validation/merging (`decorations`, `§6`, `§8`, `ADR R07`, `ADR R09`).

pub mod build;
pub mod decorations;
pub mod node;

pub use build::{
    build_children_range, build_full, build_subtree, encode_block_node_canonical,
    encode_render_tree_canonical, RenderInput,
};
pub use decorations::{
    project_decorations, segments_for_block, DecorationSegment, ProjectedDecoration,
    ProjectedDecorationSet, ProjectedDecorationTarget,
};
pub use node::{
    AtomRef, BlockNode, BlockNodeHandle, CompositionAnnotation, Content, LinkRef, RenderId,
    RenderSlot, RenderTree, Run, TreeContext,
};
