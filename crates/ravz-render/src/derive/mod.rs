//! Derived list ordinals/markers (`list`), table coordinates (`table`), and nesting depth +
//! dependency-closure dirty expansion (`context`, `§7`, `ADR R10`).

pub mod context;
pub mod list;
pub mod table;

pub use context::{
    compute_block_context, compute_dependency_closure, compute_depths_for_block,
    BlockDerivedContext,
};
pub use list::{
    derive_list_item_local, derive_list_runs_for_siblings, ListItemDerived, Marker, MarkerStyle,
};
pub use table::{
    derive_container_table_pos, derive_property_matrix_table, DerivedTableCell, DerivedTableGrid,
    DerivedTableRow, TablePos,
};
