#![deny(unsafe_op_in_unsafe_fn)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-wasm` — Thin pure-`std` WebAssembly narrow carrier over [`ravz_api::RavzRuntime`] (`§13.1`).
//!
//! Contains zero editing, diffing, or schema logic. Exports only memory allocation helpers and the
//! five narrow carrier entry points (`negotiate`, `create`, `call`, `drain`, `dispose`) plus
//! crossing-counter inspection.

use std::sync::{Arc, OnceLock};

use ravz_api::{
    catch_panic, encode_api_error_json, ApiError, HandleId, HostCaretMoveAnswer,
    HostCaretMoveQuery, HostEntropySource, HostExtensionService, HostGeometryService,
    HostNotifyService, HostServices, RavzRuntime,
};

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "ravz_host")]
unsafe extern "C" {
    fn ravz_host_entropy(dest_ptr: *mut u8, dest_len: usize) -> i32;
    fn ravz_host_geometry(
        query_ptr: *const u8,
        query_len: usize,
        ans_ptr: *mut u8,
        ans_cap: usize,
    ) -> i32;
    fn ravz_host_notify(handle_lo: u32, handle_hi: u32, rev_lo: u32, rev_hi: u32);
    fn ravz_host_ext_identity(
        ext_ptr: *const u8,
        ext_len: usize,
        out_ptr: *mut u8,
        out_cap: usize,
    ) -> i32;
    fn ravz_host_ext_handler(
        req_ptr: *const u8,
        req_len: usize,
        resp_ptr: *mut u8,
        resp_cap: usize,
    ) -> i32;
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn ravz_host_entropy(dest_ptr: *mut u8, dest_len: usize) -> i32 {
    // Host-target fallback for unit tests on x86_64: deterministic non-zero fill.
    if dest_ptr.is_null() {
        return -1;
    }
    // SAFETY: Caller passes valid writable slice `dest_ptr..dest_ptr+dest_len`.
    let slice = unsafe { std::slice::from_raw_parts_mut(dest_ptr, dest_len) };
    for (i, b) in slice.iter_mut().enumerate() {
        *b = (i as u8).wrapping_add(1);
    }
    0
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn ravz_host_geometry(
    _query_ptr: *const u8,
    _query_len: usize,
    _ans_ptr: *mut u8,
    _ans_cap: usize,
) -> i32 {
    0
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn ravz_host_notify(_handle_lo: u32, _handle_hi: u32, _rev_lo: u32, _rev_hi: u32) {}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn ravz_host_ext_identity(
    _ext_ptr: *const u8,
    _ext_len: usize,
    _out_ptr: *mut u8,
    _out_cap: usize,
) -> i32 {
    0
}

#[cfg(not(target_arch = "wasm32"))]
unsafe fn ravz_host_ext_handler(
    _req_ptr: *const u8,
    _req_len: usize,
    _resp_ptr: *mut u8,
    _resp_cap: usize,
) -> i32 {
    0
}

static GLOBAL_RUNTIME: OnceLock<RavzRuntime> = OnceLock::new();

fn runtime() -> &'static RavzRuntime {
    GLOBAL_RUNTIME.get_or_init(RavzRuntime::default)
}

/// Boxed result buffer returned across WebAssembly linear memory.
#[repr(C)]
#[derive(Debug)]
pub struct WasmResultBuf {
    data: Vec<u8>,
    is_err: u32,
}

impl WasmResultBuf {
    fn ok(json: String) -> *mut Self {
        Box::into_raw(Box::new(Self {
            data: json.into_bytes(),
            is_err: 0,
        }))
    }

    fn err(err: &ApiError) -> *mut Self {
        Box::into_raw(Box::new(Self {
            data: encode_api_error_json(err).into_bytes(),
            is_err: 1,
        }))
    }
}

struct WasmEntropyShim;
impl HostEntropySource for WasmEntropyShim {
    fn fill_seed_bytes(&self, dest: &mut [u8; 16]) -> Result<(), String> {
        // SAFETY: `dest` is a valid 16-byte stack array. JS shim catches all exceptions and returns `< 0` on error.
        let rc = unsafe { ravz_host_entropy(dest.as_mut_ptr(), dest.len()) };
        if rc < 0 {
            Err("host entropy callback failed or threw exception".to_owned())
        } else {
            Ok(())
        }
    }
}

struct WasmGeometryShim;
impl HostGeometryService for WasmGeometryShim {
    fn resolve_caret_move(
        &self,
        query: &HostCaretMoveQuery,
    ) -> Result<Option<HostCaretMoveAnswer>, String> {
        let q_json = format!(
            "{{\"blockId\":\"{}\",\"direction\":\"{}\",\"epoch\":\"{}\",\"offset\":{}}}",
            query.block_id.as_u128(),
            query.direction,
            query.epoch,
            query.current_utf8_offset
        );
        let mut ans_buf = vec![0u8; 1024];
        // SAFETY: `q_json` and `ans_buf` are valid linear-memory slices for the duration of the synchronous import call.
        let written = unsafe {
            ravz_host_geometry(
                q_json.as_ptr(),
                q_json.len(),
                ans_buf.as_mut_ptr(),
                ans_buf.len(),
            )
        };
        if written < 0 {
            return Err("host geometry callback threw or returned error".to_owned());
        }
        if written == 0 {
            return Ok(None);
        }
        let n = written as usize;
        if n > ans_buf.len() {
            return Err("host geometry callback exceeded answer buffer capacity".to_owned());
        }
        let s = std::str::from_utf8(&ans_buf[..n])
            .map_err(|_| "host geometry callback returned invalid UTF-8".to_owned())?;
        // Format: `<epoch>:<block_id_u128>:<utf8_offset>`
        let mut parts = s.split(':');
        let epoch: u64 = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| "invalid epoch in geometry answer".to_owned())?;
        let bid_raw: u128 = parts
            .next()
            .and_then(|v| {
                v.parse::<u128>()
                    .ok()
                    .or_else(|| u128::from_str_radix(v, 16).ok())
            })
            .ok_or_else(|| "invalid blockId in geometry answer".to_owned())?;
        let target_block_id =
            ravz_api::legacy_ffi_seam::doc::BlockId::new(bid_raw).map_err(|e| e.to_string())?;
        let target_utf8_offset: usize = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| "invalid offset in geometry answer".to_owned())?;
        Ok(Some(HostCaretMoveAnswer {
            epoch,
            target_block_id,
            target_utf8_offset,
        }))
    }
}

struct WasmNotifyShim;
impl HostNotifyService for WasmNotifyShim {
    fn on_batch_committed(&self, handle_raw: u64, revision: u64) {
        // SAFETY: Passes scalar `u32` halves only; JS shim swallows any listener error.
        unsafe {
            ravz_host_notify(
                (handle_raw & 0xFFFF_FFFF) as u32,
                (handle_raw >> 32) as u32,
                (revision & 0xFFFF_FFFF) as u32,
                (revision >> 32) as u32,
            );
        }
    }
}

struct WasmExtensionShim;
impl HostExtensionService for WasmExtensionShim {
    fn handler_identity(&self, extension_id: &str) -> Option<String> {
        let mut out_buf = [0u8; 256];
        // SAFETY: `extension_id` and `out_buf` are valid linear-memory slices for the synchronous call.
        let written = unsafe {
            ravz_host_ext_identity(
                extension_id.as_ptr(),
                extension_id.len(),
                out_buf.as_mut_ptr(),
                out_buf.len(),
            )
        };
        if written <= 0 {
            return None;
        }
        let n = written as usize;
        if n > out_buf.len() {
            return None;
        }
        std::str::from_utf8(&out_buf[..n]).ok().map(str::to_owned)
    }

    fn invoke_handler_json(&self, request_json: &str) -> Result<String, String> {
        let cap = runtime().limits().max_callback_result_bytes;
        let mut resp_buf = vec![0u8; cap];
        // SAFETY: `request_json` and `resp_buf` are valid linear-memory buffers; JS shim catches all exceptions.
        let written = unsafe {
            ravz_host_ext_handler(
                request_json.as_ptr(),
                request_json.len(),
                resp_buf.as_mut_ptr(),
                resp_buf.len(),
            )
        };
        if written < 0 {
            return Err("wasm extension handler callback threw or exceeded buffer".to_owned());
        }
        let n = written as usize;
        if n > resp_buf.len() {
            return Err("wasm extension handler callback exceeded response capacity".to_owned());
        }
        std::str::from_utf8(&resp_buf[..n])
            .map(str::to_owned)
            .map_err(|_| "wasm extension handler callback returned invalid UTF-8".to_owned())
    }
}

unsafe fn read_utf8_arg<'a>(ptr: *const u8, len: usize) -> Result<&'a str, ApiError> {
    if len == 0 {
        return Ok("");
    }
    if ptr.is_null() {
        return Err(ApiError::invalid_arg("null pointer with non-zero length"));
    }
    if len > runtime().limits().max_request_bytes {
        return Err(ApiError::limit_exceeded(
            "maxRequestBytes",
            runtime().limits().max_request_bytes,
            len,
        ));
    }
    // SAFETY: Caller allocated `len` initialized bytes in WASM linear memory at `ptr`.
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    std::str::from_utf8(bytes).map_err(|_| ApiError::invalid_arg("wire input is not valid UTF-8"))
}

/// Allocates `len` bytes in WASM linear memory for host-to-core request input.
#[no_mangle]
pub extern "C" fn ravz_wasm_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Frees a buffer previously allocated by [`ravz_wasm_alloc`].
///
/// # Safety
/// `ptr` and `cap` must match a prior [`ravz_wasm_alloc`] call and must not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_dealloc(ptr: *mut u8, cap: usize) {
    if !ptr.is_null() && cap > 0 {
        // SAFETY: Matches `Vec::with_capacity(cap)` from `ravz_wasm_alloc`.
        unsafe {
            let _ = Vec::from_raw_parts(ptr, 0, cap);
        }
    }
}

/// Returns the byte pointer of a [`WasmResultBuf`].
///
/// # Safety
/// `res` must be a live pointer returned by a `ravz_wasm_*` entry point.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_result_ptr(res: *const WasmResultBuf) -> *const u8 {
    if res.is_null() {
        return std::ptr::null();
    }
    // SAFETY: `res` was created via `Box::into_raw` and not yet freed.
    unsafe { (*res).data.as_ptr() }
}

/// Returns the byte length of a [`WasmResultBuf`].
///
/// # Safety
/// `res` must be a live pointer returned by a `ravz_wasm_*` entry point.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_result_len(res: *const WasmResultBuf) -> usize {
    if res.is_null() {
        return 0;
    }
    // SAFETY: `res` is valid.
    unsafe { (*res).data.len() }
}

/// Returns `1` if [`WasmResultBuf`] holds an error JSON payload, or `0` on success.
///
/// # Safety
/// `res` must be a live pointer returned by a `ravz_wasm_*` entry point.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_result_is_err(res: *const WasmResultBuf) -> u32 {
    if res.is_null() {
        return 1;
    }
    // SAFETY: `res` is valid.
    unsafe { (*res).is_err }
}

/// Releases a [`WasmResultBuf`] allocated by Rust.
///
/// # Safety
/// `res` must be either null or a live pointer returned once by a `ravz_wasm_*` entry point.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_result_free(res: *mut WasmResultBuf) {
    if !res.is_null() {
        // SAFETY: Reclaims `Box<WasmResultBuf>`.
        unsafe {
            let _ = Box::from_raw(res);
        }
    }
}

/// Narrow carrier `negotiate(host_hello_json)` (`§6.1`, `BND-015`).
///
/// # Safety
/// `ptr..ptr+len` must be readable for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_negotiate(ptr: *const u8, len: usize) -> *mut WasmResultBuf {
    match catch_panic(|| {
        // SAFETY: Validated by `read_utf8_arg`.
        let raw = unsafe { read_utf8_arg(ptr, len) }?;
        runtime().negotiate_json(raw)
    }) {
        Ok(Ok(json)) => WasmResultBuf::ok(json),
        Ok(Err(err)) | Err(err) => WasmResultBuf::err(&err),
    }
}

/// Narrow carrier `create(config_json, service_flags)` (`§6.1`).
///
/// # Safety
/// `ptr..ptr+len` must be readable for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_create(
    ptr: *const u8,
    len: usize,
    has_geom: u32,
    has_notify: u32,
    has_entropy: u32,
    has_ext_handlers: u32,
) -> *mut WasmResultBuf {
    // SAFETY: Validated by `read_utf8_arg`.
    let raw = match unsafe { read_utf8_arg(ptr, len) } {
        Ok(s) => s,
        Err(e) => return WasmResultBuf::err(&e),
    };
    let services = HostServices {
        geometry: if has_geom != 0 {
            Some(Arc::new(WasmGeometryShim))
        } else {
            None
        },
        notify: if has_notify != 0 {
            Some(Arc::new(WasmNotifyShim))
        } else {
            None
        },
        entropy: if has_entropy != 0 {
            Some(Arc::new(WasmEntropyShim))
        } else {
            None
        },
        extensions: if has_ext_handlers != 0 {
            Some(Arc::new(WasmExtensionShim))
        } else {
            None
        },
        ..HostServices::default()
    };
    match runtime().create_json(raw, services) {
        Ok(json) => WasmResultBuf::ok(json),
        Err(err) => WasmResultBuf::err(&err),
    }
}

/// Narrow carrier `call(handle, batch_json)` (`§6.1`, `BND-001`..`002`).
///
/// # Safety
/// `ptr..ptr+len` must be readable for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_wasm_call(
    handle_raw: u64,
    ptr: *const u8,
    len: usize,
) -> *mut WasmResultBuf {
    let handle = match HandleId::from_raw(handle_raw) {
        Ok(h) => h,
        Err(e) => return WasmResultBuf::err(&e),
    };
    // SAFETY: Validated by `read_utf8_arg`.
    let raw = match unsafe { read_utf8_arg(ptr, len) } {
        Ok(s) => s,
        Err(e) => return WasmResultBuf::err(&e),
    };
    WasmResultBuf::ok(runtime().call_json(handle, raw))
}

/// Narrow carrier `drain(handle)` (`§6.1`, `§8.3`).
#[no_mangle]
pub extern "C" fn ravz_wasm_drain(handle_raw: u64) -> *mut WasmResultBuf {
    let handle = match HandleId::from_raw(handle_raw) {
        Ok(h) => h,
        Err(e) => return WasmResultBuf::err(&e),
    };
    match runtime().drain_json(handle) {
        Ok(json) => WasmResultBuf::ok(json),
        Err(err) => WasmResultBuf::err(&err),
    }
}

/// Narrow carrier `dispose(handle)` (`§6.1`, `BND-006`, `BND-020`).
#[no_mangle]
pub extern "C" fn ravz_wasm_dispose(handle_raw: u64) -> *mut WasmResultBuf {
    let handle = match HandleId::from_raw(handle_raw) {
        Ok(h) => h,
        Err(e) => return WasmResultBuf::err(&e),
    };
    match runtime().dispose(handle) {
        Ok(()) => WasmResultBuf::ok("{\"disposed\":true}".to_owned()),
        Err(err) => WasmResultBuf::err(&err),
    }
}

/// Returns total boundary crossings observed by this WASM module (`BND-018`).
#[no_mangle]
pub extern "C" fn ravz_wasm_crossing_count() -> u64 {
    runtime().crossing_count()
}

/// Resets the boundary crossing counter (`BND-018`).
#[no_mangle]
pub extern "C" fn ravz_wasm_reset_crossing_count() {
    runtime().reset_crossing_count();
}
