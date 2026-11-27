//! Declarative block view registry (`registry`), native island contract (`island`), and
//! deterministic unknown-content fallbacks (`unknown`, `ADR R06`).

pub mod island;
pub mod registry;
pub mod unknown;

pub use island::{IslandDescriptor, IslandFallback, IslandInteraction, IslandSpec, SizePolicy};
pub use registry::{
    AttrKey, AttrMapping, AttrTransform, AttrValue, Attrs, ChildrenLayoutHint, ContentMapping,
    ListFamily, RoleSelector, TableSemanticsKind, ViewClass, ViewRegistry, ViewRegistryBuilder,
    ViewSpec,
};
pub use unknown::{PlaceholderDescriptor, UnknownAtomDescriptor, UnknownReason};
