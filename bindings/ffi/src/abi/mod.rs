//! Panic-safe `extern "C"` FFI entrypoints grouped by lifecycle, document I/O, and editing.

mod document;
mod editing;
mod lifecycle;

use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::ravz_editor::plugins::EXTENSION_ABI_VERSION;

use crate::buffer::{write_out_buffer, zero_out_buffer, RavzOwnedBuffer};
use crate::error::{FfiError, RavzStatus};
use crate::handle::RavzEditorHandle;

pub use document::{
    ravz_editor_export_serialized, ravz_editor_extract_slice, ravz_editor_get_state_snapshot,
    ravz_editor_load_serialized, ravz_editor_validate_serialized,
};
pub use editing::{
    ravz_editor_can_execute, ravz_editor_dispatch_command, ravz_editor_dispatch_intent,
    ravz_editor_redo, ravz_editor_set_mode, ravz_editor_set_selection, ravz_editor_undo,
};
pub use lifecycle::{
    ravz_abi_version, ravz_buffer_free, ravz_buffer_free_parts, ravz_editor_create,
    ravz_editor_create_with_extensions, ravz_editor_destroy, ravz_editor_set_clock_ms,
    ravz_extension_abi_version, ravz_wasm_alloc, ravz_wasm_dealloc,
};

pub const RAVZ_FFI_ABI_VERSION: u32 = 1;
pub const RAVZ_EXTENSION_ABI_VERSION: u32 = EXTENSION_ABI_VERSION;

/// Diagnostic panic-fence test probe verifying `catch_unwind` maps Rust panics to
/// `RAVZ_INTERNAL_PANIC` + `FFI-PANIC-CAUGHT` cleanly without unwinding across C-ABI.
///
/// # Safety
/// If `out_err` is non-null, it must be writable for `RavzOwnedBuffer`.
#[no_mangle]
pub unsafe extern "C" fn ravz_ffi_selftest_panic(out_err: *mut RavzOwnedBuffer) -> RavzStatus {
    // SAFETY: Caller guarantees `out_err` is writable if non-null.
    unsafe { zero_out_buffer(out_err) };
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let res = catch_unwind(AssertUnwindSafe(|| -> RavzStatus {
        intentional_panic_for_selftest();
        RavzStatus::Ok
    }));
    std::panic::set_hook(prev_hook);

    match res {
        Ok(status) => status,
        Err(_) => {
            // SAFETY: Caller guarantees `out_err` is writable if non-null.
            unsafe { write_out_buffer(out_err, FfiError::PanicCaught.to_error_json()) };
            RavzStatus::InternalPanic
        }
    }
}

#[allow(clippy::panic)]
#[inline(never)]
fn intentional_panic_for_selftest() {
    panic!("ravz FFI panic-fence selftest probe");
}

pub(super) unsafe fn handle_ref<'a>(
    handle: *const RavzEditorHandle,
) -> Result<&'a RavzEditorHandle, FfiError> {
    if handle.is_null() {
        return Err(FfiError::NullPointer("handle"));
    }
    // SAFETY: Caller guarantees `handle` is live, aligned, and initialized by `ravz_editor_create`.
    Ok(unsafe { &*handle })
}

pub(super) unsafe fn handle_mut<'a>(
    handle: *mut RavzEditorHandle,
) -> Result<&'a mut RavzEditorHandle, FfiError> {
    if handle.is_null() {
        return Err(FfiError::NullPointer("handle"));
    }
    // SAFETY: Caller guarantees `handle` is live, aligned, and uniquely accessed.
    Ok(unsafe { &mut *handle })
}

pub(super) fn finish_buffer_result(
    res: std::thread::Result<Result<Vec<u8>, FfiError>>,
    out_ok: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    match res {
        Ok(Ok(bytes)) => {
            // SAFETY: Caller guarantees `out_ok` was verified non-null in inner closure.
            unsafe { write_out_buffer(out_ok, bytes) };
            RavzStatus::Ok
        }
        Ok(Err(err)) => {
            // SAFETY: Caller guarantees `out_err` is writable if non-null.
            unsafe { write_out_buffer(out_err, err.to_error_json()) };
            err.status()
        }
        Err(_) => {
            // SAFETY: Caller guarantees `out_err` is writable if non-null.
            unsafe { write_out_buffer(out_err, FfiError::PanicCaught.to_error_json()) };
            RavzStatus::InternalPanic
        }
    }
}
