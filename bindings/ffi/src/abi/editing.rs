use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use crate::ravz_doc::kernel::ChangeSet;
use crate::ravz_editor::EditorMode;

use crate::buffer::{read_input_utf8, write_out_buffer, zero_out_buffer, RavzOwnedBuffer};
use crate::error::{FfiError, RavzStatus};
use crate::handle::RavzEditorHandle;
use crate::wire::{
    decode_command, decode_intent, decode_selection, encode_delta, MAX_FFI_COMMAND_BYTES,
};

use super::{finish_buffer_result, handle_mut, handle_ref};

/// Dispatches a JSON-encoded high-level `Command`, returning ONLY a compact delta (`FFI-003`).
///
/// # Safety
/// `handle` must be live and uniquely accessed; `cmd_ptr` must be readable for `cmd_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_dispatch_command(
    handle: *mut RavzEditorHandle,
    cmd_ptr: *const u8,
    cmd_len: usize,
    out_delta: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_delta);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_delta.is_null() {
            return Err(FfiError::NullPointer("out_delta"));
        }
        let raw = unsafe { read_input_utf8(cmd_ptr, cmd_len, "cmd_ptr", MAX_FFI_COMMAND_BYTES)? };
        let cmd = decode_command(&raw)?;
        let cs = h.engine.dispatch_command(cmd)?;
        Ok(encode_delta(&h.engine, &cs))
    }));
    finish_buffer_result(res, out_delta, out_err)
}

/// Dispatches a JSON-encoded platform `InputIntent`, returning ONLY a compact delta (`FFI-003`).
///
/// # Safety
/// `handle` must be live and uniquely accessed; `intent_ptr` readable for `intent_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_dispatch_intent(
    handle: *mut RavzEditorHandle,
    intent_ptr: *const u8,
    intent_len: usize,
    out_delta: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_delta);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_delta.is_null() {
            return Err(FfiError::NullPointer("out_delta"));
        }
        let raw = unsafe {
            read_input_utf8(intent_ptr, intent_len, "intent_ptr", MAX_FFI_COMMAND_BYTES)?
        };
        let intent = decode_intent(&raw)?;
        let cs = h.engine.dispatch_intent(intent)?;
        Ok(encode_delta(&h.engine, &cs))
    }));
    finish_buffer_result(res, out_delta, out_err)
}

/// Updates editor selection (supports UTF-16 or UTF-8 offsets) and returns a delta.
///
/// # Safety
/// `handle` must be live and uniquely accessed; `sel_ptr` readable for `sel_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_set_selection(
    handle: *mut RavzEditorHandle,
    sel_ptr: *const u8,
    sel_len: usize,
    out_delta: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_delta);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_delta.is_null() {
            return Err(FfiError::NullPointer("out_delta"));
        }
        let raw = unsafe { read_input_utf8(sel_ptr, sel_len, "sel_ptr", MAX_FFI_COMMAND_BYTES)? };
        let sel = decode_selection(&raw, h.engine.document(), &h.engine.state().registry)?;
        let cs = h.engine.set_selection(sel)?;
        Ok(encode_delta(&h.engine, &cs))
    }));
    finish_buffer_result(res, out_delta, out_err)
}

/// Switches editor mode (`0` = Editable, `1` = ReadOnly) and returns a delta.
///
/// # Safety
/// `handle` must be live and uniquely accessed; output pointers writable if non-null.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_set_mode(
    handle: *mut RavzEditorHandle,
    mode_code: u8,
    out_delta: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_delta);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_delta.is_null() {
            return Err(FfiError::NullPointer("out_delta"));
        }
        let mode = match mode_code {
            0 => EditorMode::Editable,
            1 => EditorMode::ReadOnly,
            other => return Err(FfiError::InvalidMode(other)),
        };
        h.engine.set_mode(mode);
        let cs = ChangeSet {
            revision: h.engine.state().revision,
            active_marks_changed: true,
            ..ChangeSet::default()
        };
        Ok(encode_delta(&h.engine, &cs))
    }));
    finish_buffer_result(res, out_delta, out_err)
}

/// Undoes the top history group and returns ONLY a compact delta.
///
/// # Safety
/// `handle` must be live and uniquely accessed.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_undo(
    handle: *mut RavzEditorHandle,
    out_delta: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_delta);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_delta.is_null() {
            return Err(FfiError::NullPointer("out_delta"));
        }
        let cs = h.engine.undo()?;
        Ok(encode_delta(&h.engine, &cs))
    }));
    finish_buffer_result(res, out_delta, out_err)
}

/// Redoes the top history group and returns ONLY a compact delta.
///
/// # Safety
/// `handle` must be live and uniquely accessed.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_redo(
    handle: *mut RavzEditorHandle,
    out_delta: *mut RavzOwnedBuffer,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees output pointers are writable if non-null.
    unsafe {
        zero_out_buffer(out_delta);
        zero_out_buffer(out_err);
    }
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<Vec<u8>, FfiError> {
        let h = unsafe { handle_mut(handle)? };
        if out_delta.is_null() {
            return Err(FfiError::NullPointer("out_delta"));
        }
        let cs = h.engine.redo()?;
        Ok(encode_delta(&h.engine, &cs))
    }));
    finish_buffer_result(res, out_delta, out_err)
}

/// Evaluates `Command::can_execute` without mutating state (`1` = true, `0` = false).
///
/// # Safety
/// `handle` must be live; `out_can_execute` must be writable; `cmd_ptr` readable for `cmd_len`.
#[no_mangle]
pub unsafe extern "C" fn ravz_editor_can_execute(
    handle: *const RavzEditorHandle,
    cmd_ptr: *const u8,
    cmd_len: usize,
    out_can_execute: *mut u8,
    out_err: *mut RavzOwnedBuffer,
) -> RavzStatus {
    // SAFETY: Caller guarantees `out_err` is writable if non-null.
    unsafe { zero_out_buffer(out_err) };
    if out_can_execute.is_null() {
        unsafe {
            write_out_buffer(
                out_err,
                FfiError::NullPointer("out_can_execute").to_error_json(),
            );
        }
        return RavzStatus::InvalidArg;
    }
    // SAFETY: `out_can_execute` verified non-null above.
    unsafe { ptr::write(out_can_execute, 0) };

    let res = catch_unwind(AssertUnwindSafe(|| -> Result<u8, FfiError> {
        let h = unsafe { handle_ref(handle)? };
        let raw = unsafe { read_input_utf8(cmd_ptr, cmd_len, "cmd_ptr", MAX_FFI_COMMAND_BYTES)? };
        let cmd = decode_command(&raw)?;
        Ok(u8::from(h.engine.can_execute(&cmd)))
    }));

    match res {
        Ok(Ok(flag)) => {
            // SAFETY: `out_can_execute` verified non-null above.
            unsafe { ptr::write(out_can_execute, flag) };
            RavzStatus::Ok
        }
        Ok(Err(err)) => {
            unsafe { write_out_buffer(out_err, err.to_error_json()) };
            err.status()
        }
        Err(_) => {
            unsafe { write_out_buffer(out_err, FfiError::PanicCaught.to_error_json()) };
            RavzStatus::InternalPanic
        }
    }
}
