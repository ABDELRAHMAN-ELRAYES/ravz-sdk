//! Policy enums and structural/content transformations on [`crate::Document`].

mod content;
mod split_merge;
mod tree;

/// Policy governing existing child blocks when deleting a block (`remove_block`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeletePolicy {
    /// Deletes the target block and recursively deletes its entire descendant subtree.
    Cascade,
    /// Deletes only the target block and lifts its direct children into the target's parent
    /// at the target's former sibling position (validated against grandparent schema).
    ReparentChildren,
}

/// Policy governing existing child blocks when `change_block_type` converts to a type that
/// disallows or restricts those children.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChildConversionPolicy {
    /// Rejects the conversion if existing children violate the target block's `ChildConstraint`.
    RejectIfDisallowed,
    /// Lifts disallowed children into the converted block's parent (validated against parent schema).
    LiftToParent,
    /// Cascade-deletes existing children of the converted block.
    CascadeDelete,
}
