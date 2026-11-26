//! `ravz-editor` — Platform-independent [`Extension`] contract, bounded normalizer runner
//! (`MAX_NORMALIZE_PASSES`), and transient mapped [`DecorationSet`].

pub mod constraints;
pub mod declarative;
pub mod decorations;
pub mod error;
pub mod extension;
pub mod keymap;
pub mod registry;
pub mod search;

pub use constraints::{
    DeclarativeInlineValidator, DeclarativePropertyValidator, PropertyConstraint,
    PropertyFieldSpec, EXTENSION_ABI_VERSION, MAX_CUSTOM_BLOCKS, MAX_CUSTOM_COMMANDS,
    MAX_CUSTOM_INLINES, MAX_ENUM_VARIANTS, MAX_MANIFEST_BYTES, MAX_PROPS_PER_SPEC,
    MAX_PROP_STRING_BYTES,
};
pub use declarative::{
    parse_extension_manifest, CustomBlockSpec, CustomCommandSpec, CustomInlineSpec,
    DeclarativeCommandAction, DeclarativeExtension, ExtensionManifest,
};
pub use decorations::{Decoration, DecorationId, DecorationSet, DecorationTarget};
pub use error::ExtensionError;
pub use extension::{Extension, MAX_NORMALIZE_PASSES};
pub use keymap::{KeyChord, KeyPlatform, KeyStroke, Keymap};
pub use registry::ExtensionRegistry;
pub use search::{SearchMatch, SearchPlugin, SEARCH_ACTIVE_KIND, SEARCH_MATCH_KIND};
