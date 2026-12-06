//! Conformance target adapters executed by `ravz-conformance`.

#[cfg(feature = "api-target")]
pub mod api;
#[cfg(feature = "ext-target")]
pub mod ext;
#[cfg(feature = "render-target")]
pub mod render;
