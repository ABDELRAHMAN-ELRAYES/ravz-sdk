use std::ptr;

use crate::error::FfiError;

/// Rust-owned UTF-8 byte buffer matching `RavzOwnedBuffer` in `include/ravz_ffi.h`.
#[repr(C)]
#[derive(Debug)]
pub struct RavzOwnedBuffer {
    pub ptr: *mut u8,
    pub len: usize,
    pub cap: usize,
}

impl RavzOwnedBuffer {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            ptr: ptr::null_mut(),
            len: 0,
            cap: 0,
        }
    }
}

/// Transfers ownership of `bytes` into a C-compatible `RavzOwnedBuffer`.
#[must_use]
pub fn into_owned_buffer(bytes: Vec<u8>) -> RavzOwnedBuffer {
    let mut mem = std::mem::ManuallyDrop::new(bytes);
    RavzOwnedBuffer {
        ptr: mem.as_mut_ptr(),
        len: mem.len(),
        cap: mem.capacity(),
    }
}

/// Clears `*out` to `{ null, 0, 0 }` if `out` is non-null.
///
/// # Safety
/// If `out` is non-null, it must be properly aligned and valid for writes to `RavzOwnedBuffer`.
pub unsafe fn zero_out_buffer(out: *mut RavzOwnedBuffer) {
    if !out.is_null() {
        // SAFETY: Caller guarantees `out` points to writable aligned memory.
        unsafe {
            ptr::write(out, RavzOwnedBuffer::empty());
        }
    }
}

/// Writes `bytes` into `*out` if `out` is non-null (otherwise drops `bytes`).
///
/// # Safety
/// If `out` is non-null, it must point to valid, aligned, writable `RavzOwnedBuffer` memory.
pub unsafe fn write_out_buffer(out: *mut RavzOwnedBuffer, bytes: Vec<u8>) {
    if !out.is_null() {
        // SAFETY: Caller guarantees `out` is non-null, aligned, and writable.
        unsafe {
            ptr::write(out, into_owned_buffer(bytes));
        }
    }
}

/// Reclaims a `RavzOwnedBuffer` previously returned by this crate (`FFI-002`).
///
/// # Safety
/// `buf` must either be zeroed (`ptr == null` / `cap == 0`) or have been produced unmodified by
/// [`into_owned_buffer`] in this crate, and must never be freed twice.
pub unsafe fn free_owned_buffer(buf: RavzOwnedBuffer) {
    if buf.ptr.is_null() || buf.cap == 0 || buf.len > buf.cap {
        return;
    }
    // SAFETY: `buf.ptr`, `buf.len`, and `buf.cap` originate from a `ManuallyDrop<Vec<u8>>`
    // allocated via Rust's global allocator in `into_owned_buffer`.
    unsafe {
        let _ = Vec::from_raw_parts(buf.ptr, buf.len, buf.cap);
    }
}

/// Validates and copies a C byte slice as UTF-8, enforcing null checks and `max_bytes`.
///
/// # Safety
/// When `len > 0`, `data` must point to at least `len` readable bytes valid for the call duration.
pub unsafe fn read_input_utf8(
    data: *const u8,
    len: usize,
    arg_name: &'static str,
    max_bytes: usize,
) -> Result<String, FfiError> {
    if len > max_bytes {
        return Err(FfiError::PayloadTooLarge {
            len,
            max: max_bytes,
        });
    }
    if len == 0 {
        return Ok(String::new());
    }
    if data.is_null() {
        return Err(FfiError::NullPointer(arg_name));
    }
    // SAFETY: Caller guarantees `data` points to `len` readable initialized bytes.
    let bytes = unsafe { std::slice::from_raw_parts(data, len) };
    let text = std::str::from_utf8(bytes).map_err(|_| FfiError::InvalidUtf8(arg_name))?;
    Ok(text.to_owned())
}
