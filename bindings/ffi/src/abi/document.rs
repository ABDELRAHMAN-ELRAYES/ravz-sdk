use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::ravz_doc::{decode_document, encode_document, CodecLimits};

use crate::buffer::{read_input_utf8, zero_out_buffer, RavzOwnedBuffer};
use crate::error::{FfiError, RavzStatus};
use crate::handle::RavzEditorHandle;
use crate::wire::{encode_full_snapshot, encode_slice};

use super::{finish_buffer_result, handle_mut, handle_ref};

/// Writes a full UI hydration snapshot into `*out_snapshot` (mount / reload only).
///
/// # Safety
/// `handle` must be a live pointer from [`crate::ravz_editor_create`]; output buffers must be writable.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_get_state_snapshot(
    handle: *const RavzEditorHandle,
    out_snapshot: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Helper zeroes non-null output buffer pointers before executing body.
    unsafe {
        zero_out_buffer(out_snapshot);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_ref(handle)? };
        if out_snapshot.is_null() {
            return Err(FfiError::NullPointer("out_snapshot"));
        }
        Ok(encode_full_snapshot(&h.engine))
    }));
    finish_buffer_result(res, out_snapshot, out_err)
}

/// Replaces the document inside an existing handle from canonical JSON (`FFI-004`).
///
/// # Safety
/// `handle` must be exclusively accessible; `doc_ptr` must be readable for `doc_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_load_serialized(
    handle: *mut RavzEditorHandle,
    doc_ptr: *const u8,
    doc_len: usize,
    out_snapshot: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_snapshot);
        zero_out_buffer(out_err);
    }
    let max_bytes = CodecLimits::default().max_payload_bytes;
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_snapshot.is_null() {
            return Err(FfiError::NullPointer("out_snapshot"));
        }
        let raw = unsafe { read_input_utf8(doc_ptr, doc_len, "doc_ptr", max_bytes)? };
        let doc = decode_document(&raw, &h.engine.state().registry)?;
        h.engine.replace_document(doc)?;
        Ok(encode_full_snapshot(&h.engine))
    }));
    finish_buffer_result(res, out_snapshot, out_err)
}

/// Exports the canonical serialized JSON document (`FFI-004`).
///
/// # Safety
/// `handle` must be a live pointer from [`crate::ravz_editor_create`].
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_export_serialized(
    handle: *const RavzEditorHandle,
    out_doc: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_doc);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_ref(handle)? };
        if out_doc.is_null() {
            return Err(FfiError::NullPointer("out_doc"));
        }
        let json = encode_document(h.engine.document())?;
        Ok(json.into_bytes())
    }));
    finish_buffer_result(res, out_doc, out_err)
}

/// Extracts a JSON-encoded `DocumentSlice` from the active selection for rich Copy/Cut.
///
/// # Safety
/// `handle` must be live and `out_slice` must be writable.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_extract_slice(
    handle: *const RavzEditorHandle,
    out_slice: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_slice);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_ref(handle)? };
        if out_slice.is_null() {
            return Err(FfiError::NullPointer("out_slice"));
        }
        let slice = h.engine.extract_selection_slice()?;
        Ok(encode_slice(&slice))
    }));
    finish_buffer_result(res, out_slice, out_err)
}

/// Validates a serialized JSON document against the editor's sealed [`crate::ravz_doc::BlockRegistry`]
/// and `UnknownBlockPolicy` without mutating the active document (`§8.2`).
///
/// Writes `{"valid":true,"documentId":"...","blockCount":N}` or `{"valid":false,"code":"...","message":"..."}`
/// into `*out_result`.
///
/// # Safety
/// `handle` must be live; `doc_ptr` readable for `doc_len` bytes; `out_result` writable.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_validate_serialized(
    handle: *const RavzEditorHandle,
    doc_ptr: *const u8,
    doc_len: usize,
    out_result: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_result);
        zero_out_buffer(out_err);
    }
    let max_bytes = CodecLimits::default().max_payload_bytes;
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_ref(handle)? };
        if out_result.is_null() {
            return Err(FfiError::NullPointer("out_result"));
        }
        let raw = unsafe { read_input_utf8(doc_ptr, doc_len, "doc_ptr", max_bytes)? };
        match decode_document(&raw, &h.engine.state().registry) {
            Ok(doc) => {
                let mut out = String::with_capacity(128);
                out.push_str("{\"valid\":true,\"documentId\":");
                crate::error::push_json_escaped(&mut out, &doc.id.to_wire_string());
                out.push_str(",\"blockCount\":");
                out.push_str(&doc.block_count().to_string());
                out.push('}');
                Ok(out.into_bytes())
            }
            Err(doc_err) => {
                let mut out = String::with_capacity(160);
                out.push_str("{\"valid\":false,\"code\":");
                crate::error::push_json_escaped(&mut out, doc_err.code());
                out.push_str(",\"message\":");
                crate::error::push_json_escaped(&mut out, &doc_err.to_string());
                out.push('}');
                Ok(out.into_bytes())
            }
        }
    }));
    finish_buffer_result(res, out_result, out_err)
}
