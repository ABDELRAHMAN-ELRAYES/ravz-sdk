//! Platform boundary ports: accessibility semantics (`a11y`), text/block measurement (`measure`),
//! and hit-testing / caret / selection / scroll geometry (`geometry`, `ADR R04`, `ADR R05`).

pub mod a11y;
pub mod geometry;
pub mod measure;

pub use a11y::{
    derive_block_semantics, derive_placeholder_semantics, A11yAction, A11yRole, A11yState,
    A11yTableSemantics, DecorationA11yPolicy, DirectionHint, Semantics,
};
pub use geometry::{
    CaretRectQuery, GeometryPort, HitRegion, HitTestQuery, HitTestResult, LineBox, LogicalRect,
    ScrollPolicy, ScrollRequest, ScrollTarget, SelectionRectsQuery, VisualDirection,
};
pub use measure::{BlockMetricsCache, BlockMetricsReport, TextMeasureQuery, TextMeasureResult};
