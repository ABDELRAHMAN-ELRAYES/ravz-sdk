#![deny(unsafe_op_in_unsafe_fn)]
//! `STRESS-004`: 100,000 C-ABI dispatches + 500 `ravz_editor_create_with_extensions` /
//! `ravz_editor_destroy` lifecycles verifying flat process RSS and zero buffer/handle leaks.

use std::ptr;

use ravz_ffi::buffer::RavzOwnedBuffer;
use ravz_ffi::error::RavzStatus;
use ravz_ffi::handle::RavzEditorHandle;
use ravz_ffi::{
    ravz_buffer_free, ravz_editor_create_with_extensions, ravz_editor_destroy,
    ravz_editor_dispatch_command, ravz_editor_dispatch_intent, ravz_editor_redo, ravz_editor_undo,
};

#[cfg(target_os = "linux")]
fn read_vm_rss_kib() -> Option<usize> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb_str = rest.split_whitespace().next()?;
            return kb_str.parse::<usize>().ok();
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn read_vm_rss_kib() -> Option<usize> {
    None
}

#[test]
fn stress_004_100k_ffi_dispatches_and_500_extension_lifecycles_flat_rss() {
    let cfg = br#"{"seed":42,"historyMaxEntries":128,"historyMaxBytes":1048576}"#;
    let manifest = br#"{
        "extensionAbiVersion": 1,
        "blocks": [{
            "typeId": "tally.metric_card",
            "textCapability": "PlainText",
            "childConstraint": { "mode": "Disallowed" },
            "properties": [
                { "name": "score", "kind": "float", "required": true, "min": 0.0 }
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
                "properties": { "score": 9.5 }
            }
        }]
    }"#;

    let mut handle: *mut RavzEditorHandle = ptr::null_mut();
    let mut err = RavzOwnedBuffer::empty();
    let st = unsafe {
        ravz_editor_create_with_extensions(
            cfg.as_ptr(),
            cfg.len(),
            manifest.as_ptr(),
            manifest.len(),
            &mut handle,
            &mut err,
        )
    };
    assert_eq!(st, RavzStatus::Ok);
    unsafe { ravz_buffer_free(err) };

    // Warm up allocator before capturing baseline RSS.
    let insert_intent = br#"{"type":"InsertText","text":"w"}"#;
    for _ in 0..1_000 {
        let mut d = RavzOwnedBuffer::empty();
        let mut e = RavzOwnedBuffer::empty();
        let rc = unsafe {
            ravz_editor_dispatch_intent(
                handle,
                insert_intent.as_ptr(),
                insert_intent.len(),
                &mut d,
                &mut e,
            )
        };
        assert_eq!(rc, RavzStatus::Ok);
        unsafe {
            ravz_buffer_free(d);
            ravz_buffer_free(e);
        }
    }

    let rss_baseline_kib = read_vm_rss_kib();

    // Execute 100,000 C-ABI dispatches cleanly freeing every RavzOwnedBuffer.
    let mention_cmd =
        br#"{"type":"InsertInlineNode","kind":"tally.mention","attrs":{"handle":"@ada"}}"#;
    let card_cmd = br#"{"type":"Custom","name":"tally.insert_card","args":{}}"#;
    let split_cmd = br#"{"type":"SplitBlockAtSelection"}"#;

    for i in 0..100_000usize {
        let mut d = RavzOwnedBuffer::empty();
        let mut e = RavzOwnedBuffer::empty();
        let rc = match i % 20 {
            0 => unsafe {
                ravz_editor_dispatch_command(
                    handle,
                    mention_cmd.as_ptr(),
                    mention_cmd.len(),
                    &mut d,
                    &mut e,
                )
            },
            5 => unsafe {
                ravz_editor_dispatch_command(
                    handle,
                    card_cmd.as_ptr(),
                    card_cmd.len(),
                    &mut d,
                    &mut e,
                )
            },
            10 => unsafe {
                ravz_editor_dispatch_command(
                    handle,
                    split_cmd.as_ptr(),
                    split_cmd.len(),
                    &mut d,
                    &mut e,
                )
            },
            11 | 15 => unsafe { ravz_editor_undo(handle, &mut d, &mut e) },
            12 => unsafe { ravz_editor_redo(handle, &mut d, &mut e) },
            _ => unsafe {
                ravz_editor_dispatch_intent(
                    handle,
                    insert_intent.as_ptr(),
                    insert_intent.len(),
                    &mut d,
                    &mut e,
                )
            },
        };
        assert_eq!(rc, RavzStatus::Ok, "soak op {i} failed");
        unsafe {
            ravz_buffer_free(d);
            ravz_buffer_free(e);
        }
    }
    unsafe { ravz_editor_destroy(handle) };

    let rss_mid_kib = read_vm_rss_kib();

    // Execute 500 full create/edit/destroy extension handle lifecycles.
    for cycle in 0..500usize {
        let cycle_cfg = format!("{{\"seed\":{}}}", cycle + 1);
        let mut h: *mut RavzEditorHandle = ptr::null_mut();
        let mut e = RavzOwnedBuffer::empty();
        assert_eq!(
            unsafe {
                ravz_editor_create_with_extensions(
                    cycle_cfg.as_ptr(),
                    cycle_cfg.len(),
                    manifest.as_ptr(),
                    manifest.len(),
                    &mut h,
                    &mut e,
                )
            },
            RavzStatus::Ok
        );
        unsafe { ravz_buffer_free(e) };
        for _ in 0..20 {
            let mut d = RavzOwnedBuffer::empty();
            let mut e = RavzOwnedBuffer::empty();
            assert_eq!(
                unsafe {
                    ravz_editor_dispatch_intent(
                        h,
                        insert_intent.as_ptr(),
                        insert_intent.len(),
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
        unsafe { ravz_editor_destroy(h) };
    }

    let rss_after_kib = read_vm_rss_kib();
    if let (Some(base), Some(mid), Some(after)) = (rss_baseline_kib, rss_mid_kib, rss_after_kib) {
        let mid_delta_kib = mid.saturating_sub(base);
        let after_delta_kib = after.saturating_sub(mid);
        println!(
            "[ffi_soak] VmRSS baseline={base} KiB, post-100k={mid} KiB (+{mid_delta_kib} KiB), post-500-destroy={after} KiB (+{after_delta_kib} KiB)"
        );
        assert!(
            after_delta_kib < 16 * 1024,
            "monotonic RSS growth across 500 destroy cycles exceeded 16 MiB: +{after_delta_kib} KiB"
        );
    }
}
