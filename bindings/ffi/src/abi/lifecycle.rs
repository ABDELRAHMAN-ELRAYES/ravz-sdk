use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use crate::ravz_doc::{BlockRegistry, Document, NewBlock, ParentId, SeededIdGenerator};
use crate::ravz_editor::plugins::parse_extension_manifest;
use crate::ravz_editor::EditorEngine;

use crate::buffer::{
    free_owned_buffer, read_input_utf8, write_out_buffer, zero_out_buffer, RavzOwnedBuffer,
};
use crate::error::{FfiError, RavzStatus};
use crate::handle::{FfiClock, RavzEditorHandle};
use crate::wire::{decode_create_config, MAX_FFI_COMMAND_BYTES};

use super::{RAVZ_EXTENSION_ABI_VERSION, RAVZ_FFI_ABI_VERSION};

/// Returns the normative C-ABI version (`1` for Phase 03).
#[no_mangle]
pub extern "C" fn ravz_abi_version() -> u32 {
    RAVZ_FFI_ABI_VERSION
}

/// Returns the normative cross-FFI extension manifest ABI version (`1` for Phase 04).
#[no_mangle]
pub extern "C" fn ravz_extension_abi_version() -> u32 {
    RAVZ_EXTENSION_ABI_VERSION
}

/// Releases a [`RavzOwnedBuffer`] allocated on the Rust heap (`FFI-002`).
///
/// # Safety
/// `buf` must be empty or returned unmodified by a `ravz_*` FFI call, and never freed twice.
#[no_mangle]
pub unsafe extern "C" fn ravz_buffer_free(buf: RavzOwnedBuffer) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Preconditions forwarded verbatim from caller contract.
        unsafe { free_owned_buffer(buf) };
    }));
}

/// Releases a Rust-allocated byte buffer by explicit `(ptr, len, cap)` components (WASM-friendly
/// alternative to pass-by-value struct ABI across linear memory).
///
/// # Safety
/// `(ptr, len, cap)` must be zeroed or originate unmodified from a `RavzOwnedBuffer`, freed once.
#[no_mangle]
pub unsafe extern "C" fn ravz_buffer_free_parts(ptr: *mut u8, len: usize, cap: usize) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Preconditions forwarded verbatim from caller contract.
        unsafe {
            free_owned_buffer(RavzOwnedBuffer { ptr, len, cap });
        }
    }));
}

/// Allocates `size` zero-initialized bytes in Rust/WASM linear memory for input marshaling.
/// Returns NULL when `size == 0` or `size > 64 MiB`. Free via [`ravz_wasm_dealloc`].
#[no_mangle]
pub extern "C" fn ravz_wasm_alloc(size: usize) -> *mut u8 {
    const MAX_ALLOC: usize = 64 * 1024 * 1024;
    if size == 0 || size > MAX_ALLOC {
        return ptr::null_mut();
    }
    catch_unwind(|| {
        let mut buf = vec![0u8; size];
        let ptr = buf.as_mut_ptr();
        std::mem::forget(buf);
        ptr
    })
    .unwrap_or(ptr::null_mut())
}

/// Deallocates a byte buffer previously allocated by [`ravz_wasm_alloc`].
///
/// # Safety
/// `ptr` must be NULL or have been returned by `ravz_wasm_alloc(size)` with the exact same `size`.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_dealloc(ptr: *mut u8, size: usize) {
    if ptr.is_null() || size == 0 {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `(ptr, size)` came from `ravz_wasm_alloc(size)`.
        unsafe {
            let _ = Vec::from_raw_parts(ptr, size, size);
        }
    }));
}

/// Updates the monotonic millisecond clock on a handle using manual/WASM clock mode.
///
/// # Safety
/// `handle` must be null or a valid live `RavzEditorHandle` pointer.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_set_clock_ms(handle: *mut RavzEditorHandle, now_ms: u64) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller guarantees `handle` is live and uniquely accessed.
        let h = unsafe { &*handle };
        h.clock.set_millis(now_ms);
    }));
}

fn create_engine_handle(
    cfg_raw: &str,
    manifest_raw: Option<&str>,
) -> Result<*mut RavzEditorHandle, FfiError> {
    let cfg = decode_create_config(cfg_raw)?;
    let mut registry = BlockRegistry::with_builtins();
    registry.set_unknown_block_policy(cfg.unknown_block_policy);
    let mut id_gen = SeededIdGenerator::new(cfg.seed_hi, cfg.seed_lo);
    let mut doc = Document::with_generator(&mut id_gen);
    if !cfg.empty_document {
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph(""),
            &registry,
            &mut id_gen,
        )?;
    }
    let clock = match cfg.manual_clock_ms {
        Some(ms) => FfiClock::manual(ms),
        None => FfiClock::monotonic(),
    };
    let mut engine = match manifest_raw {
        Some(raw) if !raw.trim().is_empty() => {
            let manifest = parse_extension_manifest(raw)?;
            EditorEngine::new_with_manifest(
                doc,
                registry,
                &manifest,
                id_gen,
                clock.clone(),
                cfg.editor_config,
            )?
        }
        _ => EditorEngine::new(doc, registry, id_gen, clock.clone(), cfg.editor_config)?,
    };
    engine.set_mode(cfg.initial_mode);
    let boxed = Box::new(RavzEditorHandle::new(engine, clock));
    Ok(Box::into_raw(boxed))
}

unsafe fn finish_create_handle(
    res: std::thread::Result<Result<*mut RavzEditorHandle, FfiError>>,
    out_handle: *mut *mut RavzEditorHandle,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    match res {
        Ok(Ok(ptr_handle)) => {
            // SAFETY: Non-null `out_handle` verified by caller.
            unsafe { ptr::write(out_handle, ptr_handle) };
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

/// Allocates and initializes a new [`RavzEditorHandle`] from an optional JSON config (`FFI-001`).
///
/// # Safety
/// - `out_handle` must be non-null and writable for `*mut RavzEditorHandle`.
/// - When `config_len > 0`, `config_ptr` must be valid for `config_len` bytes.
/// - If `out_err` is non-null, it must be writable for `RavzOwnedBuffer`.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_create(
    config_ptr: *const u8,
    config_len: usize,
    out_handle: *mut *mut RavzEditorHandle,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees `out_err` is writable if non-null.
    unsafe { zero_out_buffer(out_err) };
    if out_handle.is_null() {
        // SAFETY: Caller guarantees `out_err` is writable if non-null.
        unsafe {
            write_out_buffer(out_err, FfiError::NullPointer("out_handle").to_error_json());
        }
        return RavzStatus::InvalidArg;
    }
    // SAFETY: Non-null `out_handle` verified above.
    unsafe { ptr::write(out_handle, ptr::null_mut()) };

    let res = catch_unwind(AssertUnwindSafe(
        || -> Result<*mut RavzEditorHandle, FfiError> {
            // SAFETY: Caller guarantees `config_ptr` points to `config_len` bytes when non-zero.
            let cfg_raw = unsafe {
                read_input_utf8(config_ptr, config_len, "config_ptr", MAX_FFI_COMMAND_BYTES)?
            };
            create_engine_handle(&cfg_raw, None)
        },
    ));

    // SAFETY: `out_handle` verified non-null and `out_err` validity guaranteed by caller.
    unsafe { finish_create_handle(res, out_handle, out_err) }
}

/// Allocates and initializes a new [`RavzEditorHandle`] with a declarative extension manifest
/// validated and sealed pre-init (`EXT-REG-SEALED`).
///
/// # Safety
/// - `out_handle` must be non-null and writable for `*mut RavzEditorHandle`.
/// - When `config_len > 0`, `config_ptr` must be valid for `config_len` bytes.
/// - When `manifest_len > 0`, `manifest_ptr` must be valid for `manifest_len` bytes.
/// - If `out_err` is non-null, it must be writable for `RavzOwnedBuffer`.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_create_with_extensions(
    config_ptr: *const u8,
    config_len: usize,
    manifest_ptr: *const u8,
    manifest_len: usize,
    out_handle: *mut *mut RavzEditorHandle,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees `out_err` is writable if non-null.
    unsafe { zero_out_buffer(out_err) };
    if out_handle.is_null() {
        // SAFETY: Caller guarantees `out_err` is writable if non-null.
        unsafe {
            write_out_buffer(out_err, FfiError::NullPointer("out_handle").to_error_json());
        }
        return RavzStatus::InvalidArg;
    }
    // SAFETY: Non-null `out_handle` verified above.
    unsafe { ptr::write(out_handle, ptr::null_mut()) };

    let res = catch_unwind(AssertUnwindSafe(
        || -> Result<*mut RavzEditorHandle, FfiError> {
            // SAFETY: Caller guarantees `config_ptr` points to `config_len` bytes when non-zero.
            let cfg_raw = unsafe {
                read_input_utf8(config_ptr, config_len, "config_ptr", MAX_FFI_COMMAND_BYTES)?
            };
            // SAFETY: Caller guarantees `manifest_ptr` points to `manifest_len` bytes when non-zero.
            let manifest_raw = unsafe {
                read_input_utf8(
                    manifest_ptr,
                    manifest_len,
                    "manifest_ptr",
                    MAX_FFI_COMMAND_BYTES,
                )?
            };
            create_engine_handle(&cfg_raw, Some(&manifest_raw))
        },
    ));

    // SAFETY: `out_handle` verified non-null and `out_err` validity guaranteed by caller.
    unsafe { finish_create_handle(res, out_handle, out_err) }
}

/// Destroys a [`RavzEditorHandle`] allocated by [`ravz_editor_create`]. Safe on NULL.
///
/// # Safety
/// If `handle` is non-null, it must be exclusively owned, returned by [`ravz_editor_create`],
/// and never destroyed twice.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_destroy(handle: *mut RavzEditorHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: Caller transfers exclusive ownership of valid heap Box pointer.
        unsafe {
            drop(Box::from_raw(handle));
        }
    }));
}
