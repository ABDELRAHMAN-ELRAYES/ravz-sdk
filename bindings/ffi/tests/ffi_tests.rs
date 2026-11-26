use std::ptr;

use ravz_ffi::buffer::RavzOwnedBuffer;
use ravz_ffi::error::RavzStatus;
use ravz_ffi::handle::RavzEditorHandle;
use ravz_ffi::*;

fn buf_to_string_and_free(buf: RavzOwnedBuffer) -> String {
    if buf.ptr.is_null() || buf.len == 0 {
        unsafe { ravz_buffer_free(buf) };
        return String::new();
    }
    let s = unsafe {
        let slice = std::slice::from_raw_parts(buf.ptr, buf.len);
        std::str::from_utf8(slice).unwrap().to_owned()
    };
    unsafe { ravz_buffer_free(buf) };
    s
}

#[test]
fn ffi_roundtrip_delta_size_errors_and_panic_fence() {
    assert_eq!(ravz_abi_version(), 1);

    // Null handle & null out_err are caught cleanly
    let mut handle: *mut RavzEditorHandle = ptr::null_mut();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_create(ptr::null(), 0, ptr::null_mut(), &mut err) },
        RavzStatus::InvalidArg
    );
    let err_s = buf_to_string_and_free(err);
    assert!(err_s.contains("FFI-NULL-POINTER"));

    // Create handle
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_create(ptr::null(), 0, &mut handle, &mut err) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };
    assert!(!handle.is_null());

    // Panic fence selftest returns RAVZ_INTERNAL_PANIC cleanly
    let mut panic_err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_ffi_selftest_panic(&mut panic_err) },
        RavzStatus::InternalPanic
    );
    assert!(buf_to_string_and_free(panic_err).contains("FFI-PANIC-CAUGHT"));

    // Dispatch InsertText with Astral Emoji ("Hi 👋") and verify UTF-16 offset = 5
    let intent = r#"{"type":"InsertText","text":"Hi 👋"}"#.as_bytes();
    let mut delta = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_dispatch_intent(handle, intent.as_ptr(), intent.len(), &mut delta, &mut err)
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };
    let delta_str = buf_to_string_and_free(delta);
    assert!(delta_str.contains("\"offsetUtf16\":5")); // H(1) i(1) ' '(1) 👋(2) = 5

    // Verify compact delta vs full export on 200 blocks
    for _ in 0..199 {
        let add_cmd = br#"{"type":"SplitBlockAtSelection"}"#;
        let mut d = RavzOwnedBuffer::empty();
        let mut e = RavzOwnedBuffer::empty();
        assert_eq!(
            unsafe {
                ravz_editor_dispatch_command(
                    handle,
                    add_cmd.as_ptr(),
                    add_cmd.len(),
                    &mut d,
                    &mut e,
                )
            },
            RavzStatus::Ok
        );
        unsafe {
            ravz_buffer_free(d);
            ravz_buffer_free(e);
        }
    }
    let mut full_doc = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_export_serialized(handle, &mut full_doc, &mut e) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(e) };
    let full_len = full_doc.len;
    unsafe { ravz_buffer_free(full_doc) };

    let type_cmd = br#"{"type":"InsertText","text":"x"}"#;
    let mut small_delta = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_dispatch_intent(
                handle,
                type_cmd.as_ptr(),
                type_cmd.len(),
                &mut small_delta,
                &mut e,
            )
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(e) };
    let delta_len = small_delta.len;
    unsafe { ravz_buffer_free(small_delta) };
    assert!(
        delta_len * 10 < full_len,
        "delta ({delta_len}) should be tiny vs full ({full_len})"
    );

    unsafe { ravz_editor_destroy(handle) };
    unsafe { ravz_editor_destroy(ptr::null_mut()) };
}

#[test]
fn ffi_extension_manifest_inline_node_float_props_and_unknown_policy() {
    assert_eq!(ravz_extension_abi_version(), 1);

    // Reject reserved core.* prefix across FFI boundary.
    let bad_manifest = br#"{"extensionAbiVersion":1,"blocks":[{"typeId":"core.fake","textCapability":"PlainText","childConstraint":{"mode":"Disallowed"}}]}"#;
    let mut handle: *mut RavzEditorHandle = ptr::null_mut();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_create_with_extensions(
                ptr::null(),
                0,
                bad_manifest.as_ptr(),
                bad_manifest.len(),
                &mut handle,
                &mut err,
            )
        },
        RavzStatus::EditorError
    );
    assert!(handle.is_null());
    assert!(buf_to_string_and_free(err).contains("EXT-REG-RESERVED-PREFIX"));

    // Valid manifest with Float property, custom inline node, and custom block command.
    let manifest = br#"{
        "extensionAbiVersion": 1,
        "blocks": [{
            "typeId": "tally.metric_card",
            "textCapability": "PlainText",
            "childConstraint": { "mode": "Disallowed" },
            "properties": [
                { "name": "score", "kind": "float", "required": true, "min": 0.0 },
                { "name": "label", "kind": "string", "default": "KPI" }
            ]
        }],
        "inlines": [{
            "kind": "tally.mention",
            "attributes": [{ "name": "handle", "kind": "string", "required": true }]
        }],
        "commands": [{
            "id": "tally.insert_card",
            "action": {
                "type": "InsertBlockAfter",
                "blockType": "tally.metric_card",
                "properties": { "score": 8.5 }
            }
        }]
    }"#;
    let cfg = br#"{"unknownBlockPolicy":"preserve"}"#;
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_create_with_extensions(
                cfg.as_ptr(),
                cfg.len(),
                manifest.as_ptr(),
                manifest.len(),
                &mut handle,
                &mut err,
            )
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };

    // Insert custom inline node + verify U+FFFC / utf16Len=1 and attr fidelity.
    let inline_cmd =
        br#"{"type":"InsertInlineNode","kind":"tally.mention","attrs":{"handle":"@ada"}}"#;
    let mut delta = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_dispatch_command(
                handle,
                inline_cmd.as_ptr(),
                inline_cmd.len(),
                &mut delta,
                &mut err,
            )
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };
    let delta_s = buf_to_string_and_free(delta);
    assert!(delta_s.contains("\"nodeType\":\"tally.mention\""));
    assert!(delta_s.contains("\"utf16Len\":1"));

    // Execute custom command and read float prop.
    let custom_cmd = br#"{"type":"Custom","name":"tally.insert_card","args":{}}"#;
    let mut delta = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_dispatch_command(
                handle,
                custom_cmd.as_ptr(),
                custom_cmd.len(),
                &mut delta,
                &mut err,
            )
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };
    let card_delta = buf_to_string_and_free(delta);
    assert!(card_delta.contains("tally.metric_card"));
    assert!(card_delta.contains("8.5"));

    // Export document, load into bare handle with unknownBlockPolicy="preserve", and verify preserved.
    let mut doc_buf = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_export_serialized(handle, &mut doc_buf, &mut err) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };
    let exported = buf_to_string_and_free(doc_buf);

    let mut bare_preserve: *mut RavzEditorHandle = ptr::null_mut();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_create(cfg.as_ptr(), cfg.len(), &mut bare_preserve, &mut err) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };

    let mut snap = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_load_serialized(
                bare_preserve,
                exported.as_ptr(),
                exported.len(),
                &mut snap,
                &mut err,
            )
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };
    let snap_s = buf_to_string_and_free(snap);
    assert!(snap_s.contains("tally.metric_card"));

    unsafe {
        ravz_editor_destroy(handle);
        ravz_editor_destroy(bare_preserve);
    }
}

#[test]
fn ffi_large_parent_split_undo_redo_emits_compact_parent_patches() {
    let mut handle: *mut RavzEditorHandle = ptr::null_mut();
    let mut err = RavzOwnedBuffer::empty();
    let cfg = br#"{"seed":77}"#;
    assert_eq!(
        unsafe { ravz_editor_create(cfg.as_ptr(), cfg.len(), &mut handle, &mut err) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(err) };

    for _ in 0..350 {
        let cmd = br#"{"type":"SplitBlockAtSelection"}"#;
        let mut d = RavzOwnedBuffer::empty();
        let mut e = RavzOwnedBuffer::empty();
        assert_eq!(
            unsafe {
                ravz_editor_dispatch_command(handle, cmd.as_ptr(), cmd.len(), &mut d, &mut e)
            },
            RavzStatus::Ok
        );
        unsafe {
            ravz_buffer_free(d);
            ravz_buffer_free(e);
        }
    }

    // Next SplitBlockAtSelection exceeds INLINE_PARENT_CHILDREN_THRESHOLD (256)
    // and emits O(touched) `parentPatches` instead of a 352-element `parentChildren` array.
    let cmd = br#"{"type":"SplitBlockAtSelection"}"#;
    let mut delta = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_dispatch_command(handle, cmd.as_ptr(), cmd.len(), &mut delta, &mut e)
        },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(e) };
    let delta_len = delta.len;
    let delta_s = buf_to_string_and_free(delta);
    assert!(
        delta_s.contains("\"parentPatches\""),
        "expected parentPatches in {delta_s}"
    );
    assert!(
        delta_s.contains("\"parentChildren\":{}"),
        "expected empty parentChildren"
    );
    assert!(
        delta_len < 2500,
        "compact split delta was {delta_len} bytes"
    );

    // Undo and Redo also use parentPatches cleanly.
    let mut undo_buf = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_undo(handle, &mut undo_buf, &mut e) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(e) };
    let undo_s = buf_to_string_and_free(undo_buf);
    assert!(undo_s.contains("\"parentPatches\""));

    let mut redo_buf = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_redo(handle, &mut redo_buf, &mut e) },
        RavzStatus::Ok
    );
    unsafe { ravz_buffer_free(e) };
    let redo_s = buf_to_string_and_free(redo_buf);
    assert!(redo_s.contains("\"parentPatches\""));

    unsafe { ravz_editor_destroy(handle) };
}
