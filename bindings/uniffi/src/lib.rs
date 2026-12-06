#![deny(unsafe_op_in_unsafe_fn)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]
//! `ravz-uniffi` — Pure-`std` UniFFI-shaped `RustBuffer` / `RustCallStatus` narrow native carrier
//! over [`ravz_api::RavzRuntime`] (`Phase 4 §14.1`, `SYS-ADR-001`, `ADR-S01`).
//!
//! Contains zero domain or editing logic. Consumed identically by generated Swift (`RavzCore`),
//! Kotlin (`dev.ravz.core`), Dart (`dart:ffi` readiness), and native C/C++ conformance harnesses.

use std::sync::{Arc, OnceLock};

use ravz_api::{
    catch_panic, encode_api_error_json, ApiError, HandleId, HostCaretMoveAnswer,
    HostCaretMoveQuery, HostEntropySource, HostExtensionService, HostGeometryService,
    HostNotifyService, HostServices, RavzRuntime,
};

static GLOBAL_RUNTIME: OnceLock<RavzRuntime> = OnceLock::new();

fn runtime() -> &'static RavzRuntime {
    GLOBAL_RUNTIME.get_or_init(RavzRuntime::default)
}

/// UniFFI-compatible owned byte buffer crossing the C-ABI boundary.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RavzRustBuffer {
    pub capacity: u64,
    pub len: u64,
    pub data: *mut u8,
}

impl RavzRustBuffer {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            capacity: 0,
            len: 0,
            data: std::ptr::null_mut(),
        }
    }

    fn from_vec(mut vec: Vec<u8>) -> Self {
        if vec.is_empty() {
            return Self::empty();
        }
        let len = vec.len() as u64;
        let capacity = vec.capacity() as u64;
        let data = vec.as_mut_ptr();
        std::mem::forget(vec);
        Self {
            capacity,
            len,
            data,
        }
    }

    fn from_string(s: String) -> Self {
        Self::from_vec(s.into_bytes())
    }

    unsafe fn into_string_and_free(self) -> Result<String, ApiError> {
        if self.data.is_null() || self.capacity == 0 {
            return Ok(String::new());
        }
        let len = usize::try_from(self.len)
            .map_err(|_| ApiError::invalid_arg("RavzRustBuffer len overflow"))?;
        let cap = usize::try_from(self.capacity)
            .map_err(|_| ApiError::invalid_arg("RavzRustBuffer capacity overflow"))?;
        if len > cap {
            return Err(ApiError::invalid_arg("RavzRustBuffer len > capacity"));
        }
        // SAFETY: Buffer was allocated by `ravz_uniffi_rustbuffer_from_bytes` or `from_vec`.
        let vec = unsafe { Vec::from_raw_parts(self.data, len, cap) };
        if vec.len() > runtime().limits().max_request_bytes {
            return Err(ApiError::limit_exceeded(
                "maxRequestBytes",
                runtime().limits().max_request_bytes,
                vec.len(),
            ));
        }
        String::from_utf8(vec)
            .map_err(|_| ApiError::invalid_arg("RavzRustBuffer payload is invalid UTF-8"))
    }
}

/// UniFFI-compatible call status envelope (`0 = OK`, `1 = ApiError`, `2 = ContainedPanic`).
#[repr(C)]
#[derive(Debug)]
pub struct RavzRustCallStatus {
    pub code: i8,
    pub error_buf: RavzRustBuffer,
}

unsafe fn init_status_ok(out: *mut RavzRustCallStatus) {
    if !out.is_null() {
        // SAFETY: Caller passes writable status struct.
        unsafe {
            (*out).code = 0;
            (*out).error_buf = RavzRustBuffer::empty();
        }
    }
}

unsafe fn write_status_err(out: *mut RavzRustCallStatus, code: i8, err: &ApiError) {
    if !out.is_null() {
        // SAFETY: Caller passes writable status struct.
        unsafe {
            (*out).code = code;
            (*out).error_buf = RavzRustBuffer::from_string(encode_api_error_json(err));
        }
    }
}

pub type RavzHostEntropyFn = Option<
    unsafe extern "C" fn(user_data: *mut std::ffi::c_void, dest: *mut u8, len: usize) -> i32,
>;
pub type RavzHostGeometryFn = Option<
    unsafe extern "C" fn(
        user_data: *mut std::ffi::c_void,
        query_ptr: *const u8,
        query_len: usize,
        ans_ptr: *mut u8,
        ans_cap: usize,
    ) -> i32,
>;
pub type RavzHostNotifyFn =
    Option<unsafe extern "C" fn(user_data: *mut std::ffi::c_void, handle_id: u64, revision: u64)>;
pub type RavzHostDropUserDataFn = Option<unsafe extern "C" fn(user_data: *mut std::ffi::c_void)>;
pub type RavzHostExtIdentityFn = Option<
    unsafe extern "C" fn(
        user_data: *mut std::ffi::c_void,
        ext_ptr: *const u8,
        ext_len: usize,
        out_ptr: *mut u8,
        out_cap: usize,
    ) -> i32,
>;
pub type RavzHostExtHandlerFn = Option<
    unsafe extern "C" fn(
        user_data: *mut std::ffi::c_void,
        req_ptr: *const u8,
        req_len: usize,
        resp_ptr: *mut u8,
        resp_cap: usize,
    ) -> i32,
>;

/// Host-supplied C callback table with Swift/Kotlin exception-catching shims on the host side
/// (`§9.3`, `§14.2`, `BND-011`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RavzHostServicesVTable {
    pub user_data: *mut std::ffi::c_void,
    pub on_entropy: RavzHostEntropyFn,
    pub on_geometry: RavzHostGeometryFn,
    pub on_notify: RavzHostNotifyFn,
    pub on_drop: RavzHostDropUserDataFn,
    pub on_ext_identity: RavzHostExtIdentityFn,
    pub on_ext_handler: RavzHostExtHandlerFn,
}

struct SharedVTable(RavzHostServicesVTable);

// SAFETY: Host Swift/Kotlin wrappers synchronize or hold immutable context inside `user_data` per
// the documented `RavzHostServicesVTable` contract (`§14.2`).
unsafe impl Send for SharedVTable {}
// SAFETY: Callback function pointers are stateless and `user_data` is thread-safe per host contract.
unsafe impl Sync for SharedVTable {}

impl Drop for SharedVTable {
    fn drop(&mut self) {
        if let Some(drop_fn) = self.0.on_drop {
            // SAFETY: Invokes host cleanup once when all `Arc<SharedVTable>` clones drop on `dispose`.
            unsafe { drop_fn(self.0.user_data) };
        }
    }
}

struct NativeEntropyShim(Arc<SharedVTable>);
impl HostEntropySource for NativeEntropyShim {
    fn fill_seed_bytes(&self, dest: &mut [u8; 16]) -> Result<(), String> {
        let Some(cb) = self.0 .0.on_entropy else {
            return Err("missing on_entropy callback".to_owned());
        };
        // SAFETY: `dest` is a valid 16-byte stack slice; host shim catches exceptions and returns `< 0`.
        let rc = unsafe { cb(self.0 .0.user_data, dest.as_mut_ptr(), dest.len()) };
        if rc < 0 {
            Err("native entropy callback failed or threw".to_owned())
        } else {
            Ok(())
        }
    }
}

struct NativeGeometryShim(Arc<SharedVTable>);
impl HostGeometryService for NativeGeometryShim {
    fn resolve_caret_move(
        &self,
        query: &HostCaretMoveQuery,
    ) -> Result<Option<HostCaretMoveAnswer>, String> {
        let Some(cb) = self.0 .0.on_geometry else {
            return Ok(None);
        };
        let q_json = format!(
            "{{\"blockId\":\"{}\",\"direction\":\"{}\",\"epoch\":\"{}\",\"offset\":{}}}",
            query.block_id.as_u128(),
            query.direction,
            query.epoch,
            query.current_utf8_offset
        );
        let mut ans_buf = vec![0u8; 1024];
        // SAFETY: `q_json` and `ans_buf` are valid buffers for the duration of the synchronous C call.
        let written = unsafe {
            cb(
                self.0 .0.user_data,
                q_json.as_ptr(),
                q_json.len(),
                ans_buf.as_mut_ptr(),
                ans_buf.len(),
            )
        };
        if written < 0 {
            return Err(
                "native geometry callback threw host exception or returned error".to_owned(),
            );
        }
        if written == 0 {
            return Ok(None);
        }
        let n = written as usize;
        if n > ans_buf.len() {
            return Err("native geometry callback exceeded buffer capacity".to_owned());
        }
        let s = std::str::from_utf8(&ans_buf[..n])
            .map_err(|_| "native geometry callback returned invalid UTF-8".to_owned())?;
        let mut parts = s.split(':');
        let epoch: u64 = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| "invalid epoch".to_owned())?;
        let bid_raw: u128 = parts
            .next()
            .and_then(|v| {
                v.parse::<u128>()
                    .ok()
                    .or_else(|| u128::from_str_radix(v, 16).ok())
            })
            .ok_or_else(|| "invalid blockId".to_owned())?;
        let target_block_id =
            ravz_api::legacy_ffi_seam::doc::BlockId::new(bid_raw).map_err(|e| e.to_string())?;
        let target_utf8_offset: usize = parts
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| "invalid offset".to_owned())?;
        Ok(Some(HostCaretMoveAnswer {
            epoch,
            target_block_id,
            target_utf8_offset,
        }))
    }
}

struct NativeNotifyShim(Arc<SharedVTable>);
impl HostNotifyService for NativeNotifyShim {
    fn on_batch_committed(&self, handle_raw: u64, revision: u64) {
        if let Some(cb) = self.0 .0.on_notify {
            // SAFETY: Scalar arguments only; host shim catches any observer exception.
            unsafe { cb(self.0 .0.user_data, handle_raw, revision) };
        }
    }
}

struct NativeExtensionShim(Arc<SharedVTable>);
impl HostExtensionService for NativeExtensionShim {
    fn handler_identity(&self, extension_id: &str) -> Option<String> {
        let cb = self.0 .0.on_ext_identity?;
        let mut out_buf = [0u8; 256];
        // SAFETY: `extension_id` and `out_buf` are valid buffers for synchronous C callback.
        let written = unsafe {
            cb(
                self.0 .0.user_data,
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
        let Some(cb) = self.0 .0.on_ext_handler else {
            return Err("missing on_ext_handler callback".to_owned());
        };
        let cap = runtime().limits().max_callback_result_bytes;
        let mut resp_buf = vec![0u8; cap];
        // SAFETY: `request_json` and `resp_buf` are valid buffers; host C/Swift/Kotlin shim catches all exceptions.
        let written = unsafe {
            cb(
                self.0 .0.user_data,
                request_json.as_ptr(),
                request_json.len(),
                resp_buf.as_mut_ptr(),
                resp_buf.len(),
            )
        };
        if written < 0 {
            return Err("native extension handler callback threw or returned error".to_owned());
        }
        let n = written as usize;
        if n > resp_buf.len() {
            return Err("native extension handler callback exceeded response capacity".to_owned());
        }
        std::str::from_utf8(&resp_buf[..n])
            .map(str::to_owned)
            .map_err(|_| "native extension handler callback returned invalid UTF-8".to_owned())
    }
}

/// Allocates a [`RavzRustBuffer`] copying `len` bytes from `bytes`.
///
/// # Safety
/// If `len > 0`, `bytes` must point to `len` readable bytes; `out_status` must be null or writable.
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_rustbuffer_from_bytes(
    bytes: *const u8,
    len: u64,
    out_status: *mut RavzRustCallStatus,
) -> RavzRustBuffer {
    // SAFETY: Caller guarantees `out_status` is writable when non-null.
    unsafe { init_status_ok(out_status) };
    if len == 0 {
        return RavzRustBuffer::empty();
    }
    if bytes.is_null() {
        let err = ApiError::invalid_arg("null bytes pointer with non-zero len");
        // SAFETY: `out_status` validated above.
        unsafe { write_status_err(out_status, 1, &err) };
        return RavzRustBuffer::empty();
    }
    let Ok(n) = usize::try_from(len) else {
        let err = ApiError::invalid_arg("len overflows usize");
        // SAFETY: `out_status` validated above.
        unsafe { write_status_err(out_status, 1, &err) };
        return RavzRustBuffer::empty();
    };
    // SAFETY: Caller guarantees `bytes..bytes+n` is readable.
    let slice = unsafe { std::slice::from_raw_parts(bytes, n) };
    RavzRustBuffer::from_vec(slice.to_vec())
}

/// Frees a [`RavzRustBuffer`] previously allocated by Rust.
///
/// # Safety
/// `buf` must be empty or returned once by a `ravz_uniffi_*` function.
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_rustbuffer_free(
    buf: RavzRustBuffer,
    out_status: *mut RavzRustCallStatus,
) {
    // SAFETY: Caller guarantees `out_status` is writable when non-null.
    unsafe { init_status_ok(out_status) };
    if !buf.data.is_null() && buf.capacity > 0 {
        if let (Ok(len), Ok(cap)) = (usize::try_from(buf.len), usize::try_from(buf.capacity)) {
            if len <= cap {
                // SAFETY: Reclaims owned `Vec<u8>`.
                unsafe {
                    let _ = Vec::from_raw_parts(buf.data, len, cap);
                }
            }
        }
    }
}

/// Narrow carrier `negotiate` (`§6.1`, `BND-015`).
///
/// # Safety
/// `hello_json` must be a valid owned [`RavzRustBuffer`] (consumed by this call).
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_negotiate(
    hello_json: RavzRustBuffer,
    out_status: *mut RavzRustCallStatus,
) -> RavzRustBuffer {
    // SAFETY: `out_status` initialized before work.
    unsafe { init_status_ok(out_status) };
    let res = catch_panic(|| {
        // SAFETY: Consumes owned `hello_json`.
        let raw = unsafe { hello_json.into_string_and_free() }?;
        runtime().negotiate_json(&raw)
    });
    match res {
        Ok(Ok(json)) => RavzRustBuffer::from_string(json),
        Ok(Err(err)) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 1, &err) };
            RavzRustBuffer::empty()
        }
        Err(panic_err) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 2, &panic_err) };
            RavzRustBuffer::empty()
        }
    }
}

/// Narrow carrier `create` (`§6.1`).
///
/// # Safety
/// `config_json` must be a valid owned [`RavzRustBuffer`]; `services_opt` may be null or point to a
/// valid [`RavzHostServicesVTable`].
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_create(
    config_json: RavzRustBuffer,
    services_opt: *const RavzHostServicesVTable,
    out_status: *mut RavzRustCallStatus,
) -> RavzRustBuffer {
    // SAFETY: `out_status` initialized.
    unsafe { init_status_ok(out_status) };
    let services = if services_opt.is_null() {
        HostServices::default()
    } else {
        // SAFETY: Caller guarantees `services_opt` is readable during `create`.
        let vt = unsafe { *services_opt };
        let shared = Arc::new(SharedVTable(vt));
        HostServices {
            geometry: vt.on_geometry.map(|_| {
                Arc::new(NativeGeometryShim(Arc::clone(&shared))) as Arc<dyn HostGeometryService>
            }),
            notify: vt.on_notify.map(|_| {
                Arc::new(NativeNotifyShim(Arc::clone(&shared))) as Arc<dyn HostNotifyService>
            }),
            entropy: vt.on_entropy.map(|_| {
                Arc::new(NativeEntropyShim(Arc::clone(&shared))) as Arc<dyn HostEntropySource>
            }),
            extensions: if vt.on_ext_handler.is_some() || vt.on_ext_identity.is_some() {
                Some(Arc::new(NativeExtensionShim(shared)) as Arc<dyn HostExtensionService>)
            } else {
                None
            },
            ..HostServices::default()
        }
    };
    let res = catch_panic(|| {
        // SAFETY: Consumes owned `config_json`.
        let raw = unsafe { config_json.into_string_and_free() }?;
        runtime().create_json(&raw, services)
    });
    match res {
        Ok(Ok(json)) => RavzRustBuffer::from_string(json),
        Ok(Err(err)) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 1, &err) };
            RavzRustBuffer::empty()
        }
        Err(panic_err) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 2, &panic_err) };
            RavzRustBuffer::empty()
        }
    }
}

/// Narrow carrier `call` (`§6.1`, `BND-001`..`002`).
///
/// # Safety
/// `batch_json` must be a valid owned [`RavzRustBuffer`] (consumed by this call).
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_call(
    handle_id: u64,
    batch_json: RavzRustBuffer,
    out_status: *mut RavzRustCallStatus,
) -> RavzRustBuffer {
    // SAFETY: `out_status` initialized.
    unsafe { init_status_ok(out_status) };
    let res = catch_panic(|| -> Result<String, ApiError> {
        // SAFETY: Consumes `batch_json` first so it never leaks even on invalid `handle_id`.
        let raw = unsafe { batch_json.into_string_and_free() }?;
        let handle = HandleId::from_raw(handle_id)?;
        Ok(runtime().call_json(handle, &raw))
    });
    match res {
        Ok(Ok(json)) => RavzRustBuffer::from_string(json),
        Ok(Err(err)) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 1, &err) };
            RavzRustBuffer::empty()
        }
        Err(panic_err) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 2, &panic_err) };
            RavzRustBuffer::empty()
        }
    }
}

/// Narrow carrier `drain` (`§6.1`, `§8.3`).
///
/// # Safety
/// `out_status` must be null or writable.
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_drain(
    handle_id: u64,
    out_status: *mut RavzRustCallStatus,
) -> RavzRustBuffer {
    // SAFETY: `out_status` initialized.
    unsafe { init_status_ok(out_status) };
    let res = catch_panic(|| {
        let handle = HandleId::from_raw(handle_id)?;
        runtime().drain_json(handle)
    });
    match res {
        Ok(Ok(json)) => RavzRustBuffer::from_string(json),
        Ok(Err(err)) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 1, &err) };
            RavzRustBuffer::empty()
        }
        Err(panic_err) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 2, &panic_err) };
            RavzRustBuffer::empty()
        }
    }
}

/// Narrow carrier `dispose` (`§6.1`, `BND-006`, `BND-020`).
///
/// # Safety
/// `out_status` must be null or writable.
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_dispose(handle_id: u64, out_status: *mut RavzRustCallStatus) {
    // SAFETY: `out_status` initialized.
    unsafe { init_status_ok(out_status) };
    let res = catch_panic(|| {
        let handle = HandleId::from_raw(handle_id)?;
        runtime().dispose(handle)
    });
    match res {
        Ok(Ok(())) => {}
        Ok(Err(err)) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 1, &err) };
        }
        Err(panic_err) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 2, &panic_err) };
        }
    }
}

/// Cooperative cross-thread cancellation (`§12.4`).
///
/// # Safety
/// `token_id_utf8` must be a valid owned [`RavzRustBuffer`].
#[no_mangle]
pub unsafe extern "C" fn ravz_uniffi_cancel(
    handle_id: u64,
    token_id_utf8: RavzRustBuffer,
    out_status: *mut RavzRustCallStatus,
) -> u8 {
    // SAFETY: `out_status` initialized.
    unsafe { init_status_ok(out_status) };
    let res = catch_panic(|| {
        // SAFETY: Consumes `token_id_utf8`.
        let tok = unsafe { token_id_utf8.into_string_and_free() }?;
        let handle = HandleId::from_raw(handle_id)?;
        runtime().cancel(handle, &tok)
    });
    match res {
        Ok(Ok(cancelled)) => u8::from(cancelled),
        Ok(Err(err)) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 1, &err) };
            0
        }
        Err(panic_err) => {
            // SAFETY: `out_status` writable.
            unsafe { write_status_err(out_status, 2, &panic_err) };
            0
        }
    }
}

#[no_mangle]
pub extern "C" fn ravz_uniffi_crossing_count() -> u64 {
    runtime().crossing_count()
}

#[no_mangle]
pub extern "C" fn ravz_uniffi_reset_crossing_count() {
    runtime().reset_crossing_count();
}
