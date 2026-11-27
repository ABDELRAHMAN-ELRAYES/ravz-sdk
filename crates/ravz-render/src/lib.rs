#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-render` — Platform-neutral rendering engine (`Phase 3`).
//!
//! ## Export Stability Tiering (`§5`, `§10.6`)
//! All exports in `ravz-render` are **internal / experimental** engine contracts consumed by
//! `ravz-conformance` (Phase 3), `ravz-api` (Phase 4), and `ravz-extension` (Phase 5) until the
//! public SDK facade freezes in Phases 4–5.

//! ## Quick Example
//!
//! ```rust
//! use std::sync::Arc;
//! use ravz_doc::{BlockRegistry, Document, Meter, NewBlock, ParentId, SeededIdGenerator};
//! use ravz_doc::kernel::Selection;
//! use ravz_editor::{EditorMode, plugins::DecorationSet};
//! use ravz_render::{build_full, RenderConfig, RenderInput, ThemeMode, ViewRegistry};
//!
//! let schema = BlockRegistry::with_builtins();
//! let views = ViewRegistry::with_builtins(&schema).unwrap();
//! let mut ids = SeededIdGenerator::new(1, 1);
//! let mut doc = Document::with_generator(&mut ids);
//! doc.insert_block(ParentId::Root, None, NewBlock::paragraph("Hello Ravz"), &schema, &mut ids).unwrap();
//!
//! let cfg = RenderConfig::default();
//! let decs = DecorationSet::new();
//! let input = RenderInput {
//!     doc: &doc,
//!     schema: &schema,
//!     views: &views,
//!     selection: &Selection::None,
//!     editor_mode: EditorMode::Editable,
//!     composition: None,
//!     decorations: &decs,
//!     theme_mode: ThemeMode::Light,
//!     toggle_states: None,
//!     unknown_marks: None,
//!     cancel: None,
//! };
//! let mut meter = Meter::new(cfg.limits.to_doc_limits());
//! let (tree, diagnostics) = build_full(&input, &cfg, &mut meter).unwrap();
//! assert_eq!(tree.node_count(), 1);
//! assert!(diagnostics.is_empty());
//! ```

pub mod config;
pub mod derive;
pub mod error;
pub mod patch;
pub mod ports;
pub mod reference;
pub mod selection;
pub mod session;
pub mod style;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod tree;
pub mod views;

pub use config::{
    compute_block_editable, FixedPx, LinkClassification, LinkPolicy, OffsetUnit,
    PlatformCapabilities, RenderConfig, RenderLimits, RenderMeter, ThemeMode, ToggleExpansionMap,
    FIXED_PX_SCALE, MAX_RENDER_URL_BYTES,
};
pub use derive::{
    compute_block_context, compute_dependency_closure, derive_container_table_pos,
    derive_list_item_local, derive_list_runs_for_siblings, derive_property_matrix_table,
    BlockDerivedContext, DerivedTableCell, DerivedTableGrid, DerivedTableRow, ListItemDerived,
    Marker, MarkerStyle, TablePos,
};
pub use error::RenderError;
pub use patch::{
    apply_content_op, apply_decoration_patches, apply_patches, diff_decorations, diff_trees,
    encode_decoration_patch_json, encode_patch_op_json, DecorationPatchOp, PatchOp, SiblingAnchor,
};
pub use ports::{
    derive_block_semantics, derive_placeholder_semantics, A11yAction, A11yRole, A11yState,
    A11yTableSemantics, BlockMetricsCache, BlockMetricsReport, CaretRectQuery,
    DecorationA11yPolicy, DirectionHint, GeometryPort, HitRegion, HitTestQuery, HitTestResult,
    LineBox, LogicalRect, ScrollPolicy, ScrollRequest, ScrollTarget, SelectionRectsQuery,
    Semantics, TextMeasureQuery, TextMeasureResult, VisualDirection,
};
pub use reference::{
    build_projection, encode_projection_canonical, format_marker_ascii, pretty_print_projection,
    ProjectedBlockView, ProjectedIslandView, ProjectedStyleSpan, ProjectedWidgetView,
    ReferenceRenderer, RenderProjection,
};
pub use selection::{
    project_selection, CaretAffinity, SelectionEndpoint, SelectionFragment, SelectionFragmentsIter,
    SelectionView,
};
pub use session::{
    encode_reset_update_canonical, encode_selection_view_json, encode_update_canonical,
     should_emit_economy_reset, CompactedChanges, ContextSignals, RenderEpoch, RenderSession,
    ResetReason, ResetUpdate, Update, UpdateBody,
};
pub use style::{
    resolve_role, BlockRole, DecorationRole, InlineRole, RawTokenValue, ResolvedStyle, RoleSpec,
    StyleRef, StyleSet, ALL_ROLE_SPECS, TOKEN_CONTRACT_VERSION,
};
pub use tree::{
    build_children_range, build_full, build_subtree, encode_block_node_canonical,
    encode_render_tree_canonical, project_decorations, segments_for_block, AtomRef, BlockNode,
    BlockNodeHandle, CompositionAnnotation, Content, DecorationSegment, LinkRef,
    ProjectedDecoration, ProjectedDecorationSet, ProjectedDecorationTarget, RenderId, RenderInput,
    RenderSlot, RenderTree, Run, TreeContext,
};
pub use views::{
    AttrKey, AttrMapping, AttrTransform, AttrValue, Attrs, ChildrenLayoutHint, ContentMapping,
    IslandDescriptor, IslandFallback, IslandInteraction, IslandSpec, ListFamily,
    PlaceholderDescriptor, RoleSelector, SizePolicy, TableSemanticsKind, UnknownAtomDescriptor,
    UnknownReason, ViewClass, ViewRegistry, ViewRegistryBuilder, ViewSpec,
};
