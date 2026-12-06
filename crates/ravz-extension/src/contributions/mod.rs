//! Validated, bounded extension contribution points (`Phase 5 §9`).

pub mod commands;
pub mod decorations;
pub mod events;
pub mod input_rules;
pub mod keymaps;
pub mod node_views;
pub mod schema;
pub mod templates;
pub mod ui_items;

pub use commands::{CommandExecKind, ExtCommandSpec};
pub use decorations::ExtDecorationProviderSpec;
pub use events::{ExtEventSubscriptionSpec, ExtEventTopic};
pub use input_rules::{
    CaptureCharClass, ExtInputRuleSpec, InputPattern, InputRuleAction, LinearMatch, LinearPattern,
};
pub use keymaps::{Chord, ChordSequence, ExtKeybindingSpec};
pub use node_views::{assemble_view_registry, ExtNodeViewKind, ExtNodeViewSpec};
pub use schema::{
    assemble_schema, inspect_document_extension_compat, stamp_document_extension_requirements,
    validate_namespaced_contribution_id, AssembledSchema, ExtBlockSpec, ExtInlineAtomSpec,
    ExtMarkSpec, ExtensionSchemaSlice, DOC_META_KIND_VERSIONS_KEY,
};
pub use templates::{
    CommandTemplate, InsertRelativePos, SelectionKindMatch, TemplateStep, ValueExpr, WhenCondition,
};
pub use ui_items::{ExtUiItemSpec, PlatformTarget, ResolvedUiItem, UiItemKind};
