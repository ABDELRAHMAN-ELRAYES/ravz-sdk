//! Headless Release C-ABI FFI Latency & Payload Benchmarks (`tests/perf/harness/ffi/`).

use std::ptr;
use std::time::Instant;

use ravz_conformance::DeterministicIdGenerator;
use ravz_doc::richtext::RichText;
use ravz_doc::{
    builtin, encode_document, BlockId, BlockRegistry, BlockTypeId, Document, NewBlock, ParentId,
    PropertyMap, PropertyValue,
};
use ravz_ffi::buffer::RavzOwnedBuffer;
use ravz_ffi::error::RavzStatus;
use ravz_ffi::handle::RavzEditorHandle;
use ravz_ffi::{
    ravz_buffer_free, ravz_editor_create, ravz_editor_destroy, ravz_editor_dispatch_command,
    ravz_editor_dispatch_intent, ravz_editor_export_serialized, ravz_editor_get_state_snapshot,
    ravz_editor_load_serialized, ravz_editor_redo, ravz_editor_set_selection, ravz_editor_undo,
};

#[derive(Clone, Debug)]
pub struct FfiBenchStats {
    pub scale: usize,
    pub snapshot_ms: f64,
    pub insert_text_p50_us: f64,
    pub insert_text_p95_us: f64,
    pub insert_text_p99_us: f64,
    pub split_us: f64,
    pub undo_us: f64,
    pub redo_us: f64,
    pub delta_bytes: usize,
    pub split_delta_bytes: usize,
    pub full_export_bytes: usize,
}

fn build_doc(scale: usize) -> (String, BlockId) {
    let reg = BlockRegistry::with_builtins();
    let mut ids = DeterministicIdGenerator::new();
    let mut doc = Document::with_generator(&mut ids);
    let mut last_root = None;
    let mut target_id = BlockId::MIN;

    for i in 0..scale {
        let mut props = PropertyMap::new();
        let (bt, text) = if i % 5 == 1 {
            props.insert("level".to_owned(), PropertyValue::Int(2));
            (
                BlockTypeId::from_static(builtin::HEADING),
                format!("Section {i}"),
            )
        } else {
            (
                BlockTypeId::from_static(builtin::PARAGRAPH),
                format!("Synthetic paragraph block #{i} — مرحبا 👋"),
            )
        };
        let id = doc
            .insert_block(
                ParentId::Root,
                last_root,
                NewBlock {
                    id: None,
                    block_type: bt,
                    content: RichText::plain(text),
                    properties: if props.is_empty() { None } else { Some(props) },
                },
                &reg,
                &mut ids,
            )
            .expect("insert bench block");
        if i == scale / 2 {
            target_id = id;
        }
        last_root = Some(id);
    }
    let json = encode_document(&doc).expect("encode bench doc");
    (json, target_id)
}

fn percentile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

pub fn measure_ffi_scale(scale: usize, samples: usize) -> FfiBenchStats {
    let (doc_json, mid_id) = build_doc(scale);
    let full_export_bytes = doc_json.len();

    let mut handle: *mut RavzEditorHandle = ptr::null_mut();
    let mut err = RavzOwnedBuffer::empty();
    let cfg = br#"{"seed":42,"emptyDocument":true}"#;
    let st = unsafe { ravz_editor_create(cfg.as_ptr(), cfg.len(), &mut handle, &mut err) };
    assert_eq!(st, RavzStatus::Ok);
    unsafe { ravz_buffer_free(err) };

    let mut snap = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    let st = unsafe {
        ravz_editor_load_serialized(
            handle,
            doc_json.as_bytes().as_ptr(),
            doc_json.len(),
            &mut snap,
            &mut err,
        )
    };
    assert_eq!(st, RavzStatus::Ok);
    unsafe {
        ravz_buffer_free(snap);
        ravz_buffer_free(err);
    }

    let t_snap = Instant::now();
    let mut snap2 = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    let st = unsafe { ravz_editor_get_state_snapshot(handle, &mut snap2, &mut err) };
    assert_eq!(st, RavzStatus::Ok);
    let snapshot_ms = t_snap.elapsed().as_secs_f64() * 1000.0;
    unsafe {
        ravz_buffer_free(snap2);
        ravz_buffer_free(err);
    }

    // Move selection to mid block end (UTF-16 10)
    let sel = format!(
        "{{\"kind\":\"collapsed\",\"blockId\":\"{}\",\"offsetUtf16\":5}}",
        mid_id.to_wire_string()
    );
    let mut delta = RavzOwnedBuffer::empty();
    let mut err = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_set_selection(
                handle,
                sel.as_bytes().as_ptr(),
                sel.len(),
                &mut delta,
                &mut err,
            )
        },
        RavzStatus::Ok
    );
    unsafe {
        ravz_buffer_free(delta);
        ravz_buffer_free(err);
    }

    let insert_intent = br#"{"type":"InsertText","text":"a"}"#;
    let mut insert_us = Vec::with_capacity(samples);
    let mut delta_bytes = 0usize;
    for _ in 0..samples {
        let t0 = Instant::now();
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
        let elapsed = t0.elapsed().as_secs_f64() * 1_000_000.0;
        assert_eq!(rc, RavzStatus::Ok);
        delta_bytes = d.len;
        unsafe {
            ravz_buffer_free(d);
            ravz_buffer_free(e);
        }
        insert_us.push(elapsed);
    }
    insert_us.sort_by(|a, b| a.total_cmp(b));

    let split_cmd = br#"{"type":"SplitBlockAtSelection"}"#;
    let t_split = Instant::now();
    let mut d = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe {
            ravz_editor_dispatch_command(
                handle,
                split_cmd.as_ptr(),
                split_cmd.len(),
                &mut d,
                &mut e,
            )
        },
        RavzStatus::Ok
    );
    let split_us = t_split.elapsed().as_secs_f64() * 1_000_000.0;
    let split_delta_bytes = d.len;
    unsafe {
        ravz_buffer_free(d);
        ravz_buffer_free(e);
    }

    let t_undo = Instant::now();
    let mut d = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_undo(handle, &mut d, &mut e) },
        RavzStatus::Ok
    );
    let undo_us = t_undo.elapsed().as_secs_f64() * 1_000_000.0;
    unsafe {
        ravz_buffer_free(d);
        ravz_buffer_free(e);
    }

    let t_redo = Instant::now();
    let mut d = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_redo(handle, &mut d, &mut e) },
        RavzStatus::Ok
    );
    let redo_us = t_redo.elapsed().as_secs_f64() * 1_000_000.0;
    unsafe {
        ravz_buffer_free(d);
        ravz_buffer_free(e);
    }

    let mut exported = RavzOwnedBuffer::empty();
    let mut e = RavzOwnedBuffer::empty();
    assert_eq!(
        unsafe { ravz_editor_export_serialized(handle, &mut exported, &mut e) },
        RavzStatus::Ok
    );
    unsafe {
        ravz_buffer_free(exported);
        ravz_buffer_free(e);
        ravz_editor_destroy(handle);
    }

    FfiBenchStats {
        scale,
        snapshot_ms,
        insert_text_p50_us: percentile(&insert_us, 0.50),
        insert_text_p95_us: percentile(&insert_us, 0.95),
        insert_text_p99_us: percentile(&insert_us, 0.99),
        split_us,
        undo_us,
        redo_us,
        delta_bytes,
        split_delta_bytes,
        full_export_bytes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_ffi_benchmarks() {
        let scales: &[usize] = if cfg!(debug_assertions) {
            &[100, 500]
        } else {
            &[100, 1_000, 10_000, 50_000]
        };
        let iters = if cfg!(debug_assertions) { 10 } else { 100 };
        println!();
        println!("| Blocks | Snapshot (ms) | InsertText p50 (µs) | InsertText p95 (µs) | InsertText p99 (µs) | Split (µs) | Undo (µs) | Redo (µs) | Delta (B) | SplitDelta (B) | Full Export (B) |");
        println!("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
        for &scale in scales {
            let s = measure_ffi_scale(scale, iters);
            println!(
                "| {} | {:.3} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {} | {} | {} |",
                s.scale,
                s.snapshot_ms,
                s.insert_text_p50_us,
                s.insert_text_p95_us,
                s.insert_text_p99_us,
                s.split_us,
                s.undo_us,
                s.redo_us,
                s.delta_bytes,
                s.split_delta_bytes,
                s.full_export_bytes
            );
            if !cfg!(debug_assertions) {
                assert!(
                    s.insert_text_p95_us < 10_000.0,
                    "PERF-001 InsertText p95 < 10ms exceeded at {scale}: {:.2}µs",
                    s.insert_text_p95_us
                );
                let structural_limit_us = if scale <= 10_000 { 10_000.0 } else { 75_000.0 };
                assert!(
                    s.split_us < structural_limit_us
                        && s.undo_us < structural_limit_us
                        && s.redo_us < structural_limit_us,
                    "PERF-001 structural op budget ({structural_limit_us}µs) exceeded at {scale}: split={:.2}µs undo={:.2}µs redo={:.2}µs",
                    s.split_us,
                    s.undo_us,
                    s.redo_us
                );
                let split_limit = if scale > 256 { 4_096 } else { 8_192 };
                assert!(
                    s.delta_bytes < 4_096 && s.split_delta_bytes < split_limit,
                    "PERF-001 delta wire ceiling exceeded at {scale}: text={}B split={}B",
                    s.delta_bytes,
                    s.split_delta_bytes
                );
            }
        }
    }
}
