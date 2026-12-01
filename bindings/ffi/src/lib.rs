#![deny(unsafe_op_in_unsafe_fn)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-ffi` — Legacy prototype `extern "C"` C-ABI binding routed exclusively through
//! `ravz-api` (`Phase 4 §3.2` Rule 1: bindings depend only on `ravz-api`).

pub(crate) use ravz_api::legacy_ffi_seam::{doc as ravz_doc, editor as ravz_editor};

pub mod abi;
pub mod buffer;
pub mod error;
pub mod handle;
pub mod wire;

pub use abi::{
    ravz_abi_version, ravz_buffer_free, ravz_buffer_free_parts, ravz_editor_can_execute,
    ravz_editor_create, ravz_editor_create_with_extensions, ravz_editor_destroy,
    ravz_editor_dispatch_command, ravz_editor_dispatch_intent, ravz_editor_export_serialized,
    ravz_editor_extract_slice, ravz_editor_get_state_snapshot, ravz_editor_load_serialized,
    ravz_editor_redo, ravz_editor_set_clock_ms, ravz_editor_set_mode, ravz_editor_set_selection,
    ravz_editor_undo, ravz_editor_validate_serialized, ravz_extension_abi_version,
    ravz_ffi_selftest_panic, ravz_wasm_alloc, ravz_wasm_dealloc, RAVZ_EXTENSION_ABI_VERSION,
    RAVZ_FFI_ABI_VERSION,
};
