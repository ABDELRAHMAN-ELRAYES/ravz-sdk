//! Conformance target adapters executed by `ravz-conformance`.

#[cfg(feature = "api-target")]
pub mod api;
#[cfg(feature = "render-target")]
pub mod render;
