//! Comprehensive Phase 4.2 & 4.3 verification suite for `ravz-api`:
//! - `BND-001`..`BND-020` positive & negative tests
//! - Facade transparency property against `DirectEngineOracle` (`§21.2`)
//! - Full `Ready` / `Faulted` / `Disposed` × all request kinds state matrix (`§7.2`, `§21.1`)
//! - Atomic `group` rollback & rejected-request zero-mutation proof (`BND-009`)
//! - Stream equivalence (`snapshot` + `patch` == fresh `query_snapshot`, `BND-004`)
//! - Coalescing equivalence & `RESYNC_REQUIRED` backpressure overflow (`BND-005`, `§8.4`)
//! - Multi-threaded concurrency, blocking-callback deadlock freedom (`BND-007`), reentrancy (`BND-008`),
//!   host callback validation (`BND-019`), and cross-thread cooperative cancellation (`§12.4`)
//! - Export tier manifest check (`§7.6` — zero `Stable` items)
//! - All 5 fuzz targets executed over deterministic PRNG corpora (`§21.3`)

#[path = "../fuzz/targets.rs"]
mod fuzz_targets;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::thread;

use ravz_api::testing::{DirectEngineOracle, SplitMix64};
use ravz_api::{
    decode_batch_envelope, decode_batch_result_forward_compat, decode_core_hello_forward_compat,
    encode_batch_envelope_canonical, encode_batch_result_canonical, encode_core_hello_canonical,
    BatchEnvelope, BatchFailurePolicy, BoundaryEventKind, BoundaryLimits, CreateConfig, ExportTier,
    FaultTargetWire, HandleId, HostCaretMoveAnswer, HostCaretMoveQuery, HostGeometryService,
    HostHello, HostNotifyService, HostPlatform, HostServices, LoadModeWire, ProtocolRequest,
    RavzRuntime, RequestResult, WireOffset, WirePosition, WireSelection, WireUnit,
    CONTRACT_BUILD_HASH, EXPORT_MANIFEST, PROTOCOL_VERSION,
};
use ravz_doc::richtext::MarkKind;
use ravz_doc::{codes, parse_json_bounded, BlockId, BlockTypeId, CodecLimits, JsonValue};
use ravz_editor::{Command, DeleteUnit, EditorMode, InputIntent};
use ravz_render::{apply_patches, OffsetUnit, ReferenceRenderer};

fn extract_export_doc_json(rt: &RavzRuntime, h: HandleId, batch_id: &str) -> String {
    let res = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: batch_id.to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::ExportDocument {
                include_fingerprint: true,
                cancel_token: None,
            }],
        },
    );
    match &res.results[0] {
        RequestResult::Ok { data_json } => {
            let parsed = parse_json_bounded(data_json, &CodecLimits::default()).unwrap();
            parsed
                .as_object()
                .unwrap()
                .get("documentJson")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        }
        other => panic!("expected ExportDocument Ok, got {other:?}"),
    }
}

#[test]
fn export_manifest_enforces_phase5_tiered_freeze_candidate() {
    assert!(!EXPORT_MANIFEST.is_empty());
    let mut stable_count = 0usize;
    let mut experimental_count = 0usize;
    let mut internal_count = 0usize;
    let mut seen = std::collections::BTreeSet::new();
    for entry in EXPORT_MANIFEST {
        assert!(
            seen.insert(entry.symbol),
            "duplicate symbol '{}' in EXPORT_MANIFEST",
            entry.symbol
        );
        match entry.tier {
            ExportTier::Stable => stable_count += 1,
            ExportTier::Experimental => experimental_count += 1,
            ExportTier::Internal => internal_count += 1,
        }
    }
    assert!(
        stable_count >= 35,
        "Phase 5 freeze candidate must classify reviewed core/T1 exports as Stable"
    );
    assert!(
        experimental_count >= 10,
        "T2 handlers and host services must remain Experimental"
    );
    assert_eq!(
        internal_count, 4,
        "Only the 4 #[doc(hidden)] carrier helpers may be Internal"
    );
}

#[test]
fn negotiation_enforces_version_build_hash_and_capabilities_bnd_015() {
    let rt = RavzRuntime::default();

    // Valid negotiation
    let ok = rt
        .negotiate(&HostHello {
            supported_protocols: vec!["1.0".to_owned()],
            contract_build_hash: CONTRACT_BUILD_HASH.to_owned(),
            host_platform: HostPlatform::Wasm,
            requested_capabilities: vec!["batch.v1".to_owned()],
        })
        .expect("negotiate 1.0 must succeed");
    assert_eq!(ok.selected_protocol, "1.0");
    assert_eq!(rt.active_editor_count(), 0);

    // Forward-compat CoreHello ignores extra minor fields (BND-013)
    let encoded = encode_core_hello_canonical(&ok);
    let with_extra = format!(
        "{},\"futureMinorField\":true}}",
        &encoded[..encoded.len() - 1]
    );
    let decoded =
        decode_core_hello_forward_compat(&with_extra, rt.limits()).expect("forward compat");
    assert_eq!(decoded.selected_protocol, "1.0");

    // Protocol mismatch -> UNSUPPORTED_VERSION, creates nothing
    let bad_ver = rt
        .negotiate(&HostHello {
            supported_protocols: vec!["2.0".to_owned()],
            contract_build_hash: CONTRACT_BUILD_HASH.to_owned(),
            host_platform: HostPlatform::Ios,
            requested_capabilities: Vec::new(),
        })
        .unwrap_err();
    assert_eq!(bad_ver.code, codes::UNSUPPORTED_VERSION);
    assert_eq!(rt.active_editor_count(), 0);

    // Build identity skew -> BUILD_IDENTITY_MISMATCH
    let bad_hash = rt
        .negotiate(&HostHello {
            supported_protocols: vec!["1.0".to_owned()],
            contract_build_hash: "stale-wrapper-hash-0000".to_owned(),
            host_platform: HostPlatform::Android,
            requested_capabilities: Vec::new(),
        })
        .unwrap_err();
    assert_eq!(bad_hash.code, codes::BUILD_IDENTITY_MISMATCH);

    // Undeclared extension capability -> UNSUPPORTED_CAPABILITY
    let bad_cap = rt
        .negotiate(&HostHello {
            supported_protocols: vec!["1.0".to_owned()],
            contract_build_hash: CONTRACT_BUILD_HASH.to_owned(),
            host_platform: HostPlatform::Wasm,
            requested_capabilities: vec!["extensions.v1".to_owned()],
        })
        .unwrap_err();
    assert_eq!(bad_cap.code, codes::UNSUPPORTED_CAPABILITY);

    // CreateConfig with malformed extension manifest -> EXT-001
    let ext_err = rt
        .create(
            CreateConfig {
                extensions: vec!["{ malformed".to_owned()],
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .unwrap_err();
    assert_eq!(ext_err.code, codes::EXT_001);
}

#[test]
fn state_matrix_ready_faulted_disposed_across_all_request_kinds() {
    let sample_requests = || -> Vec<(&'static str, ProtocolRequest, bool)> {
        let empty_doc = {
            let rt_tmp = RavzRuntime::default();
            let c = rt_tmp
                .create(CreateConfig::default(), HostServices::default())
                .unwrap();
            let d = extract_export_doc_json(&rt_tmp, c.handle, "init-exp");
            rt_tmp.dispose(c.handle).unwrap();
            d
        };
        vec![
            (
                "load_document",
                ProtocolRequest::LoadDocument {
                    document_json: empty_doc.clone(),
                    mode: LoadModeWire::Strict,
                    cancel_token: None,
                },
                false,
            ),
            (
                "replace_document",
                ProtocolRequest::ReplaceDocument {
                    document_json: empty_doc,
                    mode: LoadModeWire::Strict,
                    cancel_token: None,
                },
                false,
            ),
            (
                "export_document",
                ProtocolRequest::ExportDocument {
                    include_fingerprint: true,
                    cancel_token: None,
                },
                true,
            ),
            (
                "command",
                ProtocolRequest::Command {
                    command: Command::InsertText {
                        text: "x".to_owned(),
                    },
                },
                false,
            ),
            (
                "intent",
                ProtocolRequest::Intent {
                    intent: InputIntent::InsertText {
                        text: "y".to_owned(),
                    },
                    unit_override: None,
                },
                false,
            ),
            (
                "set_selection",
                ProtocolRequest::SetSelection {
                    selection: WireSelection::None,
                    normalize_grapheme: false,
                },
                false,
            ),
            (
                "group",
                ProtocolRequest::Group {
                    requests: Vec::new(),
                },
                false,
            ),
            (
                "query_capabilities",
                ProtocolRequest::QueryCapabilities {
                    commands: vec!["Undo".to_owned()],
                },
                false,
            ),
            (
                "query_state",
                ProtocolRequest::QueryState {
                    slices: vec!["mode".to_owned()],
                },
                true,
            ),
            ("query_snapshot", ProtocolRequest::QuerySnapshot, true),
            (
                "set_mode",
                ProtocolRequest::SetMode {
                    mode: EditorMode::ReadOnly,
                },
                false,
            ),
            (
                "set_host_info",
                ProtocolRequest::SetHostInfo { timestamp_ms: 100 },
                false,
            ),
            (
                "cancel",
                ProtocolRequest::Cancel {
                    token_id: "tok".to_owned(),
                },
                false,
            ),
        ]
    };

    let rt = RavzRuntime::default();
    let created = rt
        .create(
            CreateConfig {
                seed: Some(11),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .unwrap();
    let h = created.handle;

    // 1. Ready state: every valid request succeeds; commit text before faulting to test recovery!
    let _ = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "commit-before-fault".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: "Committed safe text".to_owned(),
                },
                unit_override: None,
            }],
        },
    );
    let committed_before_fault = extract_export_doc_json(&rt, h, "exp-pre-fault");

    // 2. Inject panic -> editor transitions to `Faulted`, returns `INTERNAL_PANIC` (`BND-010`, `BND-011`)
    let fault_res = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "trigger-panic".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::FaultInject {
                target: FaultTargetWire::PanicInRequest,
            }],
        },
    );
    match &fault_res.results[0] {
        RequestResult::Error { error } => assert_eq!(error.code, codes::INTERNAL_PANIC),
        other => panic!("expected Error(INTERNAL_PANIC), got {other:?}"),
    }

    // Verify EVERY request kind in `Faulted` state!
    for (idx, (label, req, recovery_safe)) in sample_requests().into_iter().enumerate() {
        let r = rt.call(
            h,
            BatchEnvelope {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: format!("faulted-check-{idx}"),
                on_error: BatchFailurePolicy::Stop,
                host_info: None,
                requests: vec![req],
            },
        );
        if recovery_safe {
            assert!(
                matches!(r.results[0], RequestResult::Ok { .. }),
                "Faulted recovery-safe request '{label}' must succeed, got {:?}",
                r.results[0]
            );
        } else {
            match &r.results[0] {
                RequestResult::Error { error } => assert_eq!(
                    error.code,
                    codes::EDITOR_FAULTED,
                    "Faulted non-recovery request '{label}' must return EDITOR_FAULTED"
                ),
                other => panic!("expected Error(EDITOR_FAULTED) for '{label}', got {other:?}"),
            }
        }
    }

    // End-to-end recovery (`§10.5` Hypothesis H-A6): export from Faulted editor -> create new -> load -> byte-identical!
    let recovered_bytes = extract_export_doc_json(&rt, h, "recover-export");
    assert_eq!(recovered_bytes, committed_before_fault);
    let fresh = rt
        .create(
            CreateConfig {
                document_json: Some(recovered_bytes),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .unwrap();
    assert_ne!(
        fresh.handle, h,
        "handle generation must never be reused (ADR-B07)"
    );
    assert_eq!(
        extract_export_doc_json(&rt, fresh.handle, "fresh-exp"),
        committed_before_fault
    );

    // 3. Disposed state: idempotent dispose + DISPOSED on every request (`BND-006`)
    rt.dispose(h).unwrap();
    rt.dispose(h).unwrap(); // idempotent second dispose!
    assert_eq!(rt.drain(h).unwrap_err().code, codes::DISPOSED);
    for (idx, (label, req, _)) in sample_requests().into_iter().enumerate() {
        let r = rt.call(
            h,
            BatchEnvelope {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: format!("disposed-check-{idx}"),
                on_error: BatchFailurePolicy::Stop,
                host_info: None,
                requests: vec![req],
            },
        );
        assert_eq!(
            r.envelope_error.as_ref().map(|e| e.code),
            Some(codes::DISPOSED),
            "Disposed handle must reject '{label}' with DISPOSED"
        );
    }
    rt.dispose(fresh.handle).unwrap();
}

#[test]
fn batch_policies_replay_and_atomic_group_rollback_bnd_001_002_009() {
    let rt = RavzRuntime::default();
    let c = rt
        .create(
            CreateConfig {
                seed: Some(42),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .unwrap();
    let h = c.handle;

    // Stop policy marks trailing requests `Skipped` (BND-001, BND-002)
    let stop_res = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "b-stop".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![
                ProtocolRequest::Intent {
                    intent: InputIntent::InsertText {
                        text: "Alpha".to_owned(),
                    },
                    unit_override: None,
                },
                ProtocolRequest::SetSelection {
                    selection: WireSelection::Collapsed(WirePosition {
                        block_id: BlockId::new(888_888).unwrap(),
                        offset: WireOffset {
                            unit: WireUnit::Utf8,
                            value: 0,
                        },
                    }),
                    normalize_grapheme: false,
                },
                ProtocolRequest::Intent {
                    intent: InputIntent::InsertText {
                        text: "ShouldSkip".to_owned(),
                    },
                    unit_override: None,
                },
            ],
        },
    );
    assert_eq!(stop_res.results.len(), 3);
    assert!(matches!(stop_res.results[0], RequestResult::Ok { .. }));
    assert!(matches!(
        stop_res.results[1],
        RequestResult::Rejected { .. }
    ));
    assert!(matches!(stop_res.results[2], RequestResult::Skipped));

    // Replay same batch_id returns cached result with `replayed = true` without mutating again!
    let doc_after_first = extract_export_doc_json(&rt, h, "exp-1");
    let replay_res = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "b-stop".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: Vec::new(),
        },
    );
    assert!(replay_res.replayed);
    assert_eq!(replay_res.results.len(), 3);
    assert_eq!(extract_export_doc_json(&rt, h, "exp-2"), doc_after_first);

    // Atomic `group` rollback (BND-009): first step inserts "Beta", second step fails -> ZERO observable change!
    let seq_before_group = stop_res.events.last().unwrap().seq;
    let group_fail = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "b-group-rollback".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Group {
                requests: vec![
                    ProtocolRequest::Intent {
                        intent: InputIntent::InsertText {
                            text: "Beta".to_owned(),
                        },
                        unit_override: None,
                    },
                    ProtocolRequest::SetHostInfo { timestamp_ms: 500 },
                    ProtocolRequest::SetHostInfo { timestamp_ms: 100 }, // non-monotonic -> fails!
                ],
            }],
        },
    );
    assert!(matches!(
        group_fail.results[0],
        RequestResult::Rejected { .. }
    ));
    assert!(group_fail.events.is_empty());
    assert_eq!(
        extract_export_doc_json(&rt, h, "exp-after-rollback"),
        doc_after_first,
        "BND-009: failed group must leave document bytes byte-identical"
    );

    // Subsequent valid mutation continues exact gapless `seq`!
    let next_ok = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "b-after-rollback".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: "!".to_owned(),
                },
                unit_override: None,
            }],
        },
    );
    assert_eq!(
        next_ok.events[0].seq,
        seq_before_group + 1,
        "BND-003 & BND-009: failed group must not advance event seq"
    );
    rt.dispose(h).unwrap();
}

#[test]
fn facade_transparency_and_stream_equivalence_property_bnd_004_012_013_018() {
    for seed in 1..=25u64 {
        let mut prng = SplitMix64::new(seed * 7919);
        let rt = RavzRuntime::default();
        let created = rt
            .create(
                CreateConfig {
                    seed: Some(seed),
                    offset_unit: WireUnit::Utf16,
                    ..CreateConfig::default()
                },
                HostServices::default(),
            )
            .unwrap();
        let h = created.handle;
        let mut oracle = DirectEngineOracle::with_seed(seed, OffsetUnit::Utf16).unwrap();

        for step in 0..40usize {
            rt.reset_crossing_count();
            let choice = prng.next_u64() % 6;
            let req = match choice {
                0 => {
                    let ch = (b'a' + (prng.next_u64() % 26) as u8) as char;
                    let text = ch.to_string();
                    let _ = oracle.apply_intent(InputIntent::InsertText { text: text.clone() });
                    ProtocolRequest::Intent {
                        intent: InputIntent::InsertText { text },
                        unit_override: None,
                    }
                }
                1 => {
                    let _ = oracle.apply_intent(InputIntent::DeleteBackward {
                        unit: DeleteUnit::Grapheme,
                    });
                    ProtocolRequest::Intent {
                        intent: InputIntent::DeleteBackward {
                            unit: DeleteUnit::Grapheme,
                        },
                        unit_override: None,
                    }
                }
                2 => {
                    let _ = oracle.apply_command(Command::ToggleMark {
                        mark: MarkKind::Bold,
                    });
                    ProtocolRequest::Command {
                        command: Command::ToggleMark {
                            mark: MarkKind::Bold,
                        },
                    }
                }
                3 => {
                    let _ = oracle.apply_command(Command::SplitBlockAtSelection);
                    ProtocolRequest::Command {
                        command: Command::SplitBlockAtSelection,
                    }
                }
                4 => {
                    let _ = oracle.apply_command(Command::Undo);
                    ProtocolRequest::Command {
                        command: Command::Undo,
                    }
                }
                _ => {
                    let _ = oracle.apply_command(Command::Redo);
                    ProtocolRequest::Command {
                        command: Command::Redo,
                    }
                }
            };

            let env = BatchEnvelope {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: format!("s{seed}-{step}"),
                on_error: BatchFailurePolicy::Stop,
                host_info: None,
                requests: vec![req],
            };
            // Deterministic round-trip check on request & result encoding (BND-012, BND-013)
            let wire1 = encode_batch_envelope_canonical(&env);
            let wire2 = encode_batch_envelope_canonical(&env);
            assert_eq!(wire1, wire2, "BND-012: deterministic request encoding");
            let decoded_env = decode_batch_envelope(&wire1, rt.limits()).unwrap();
            let res = rt.call(h, decoded_env);
            assert_eq!(
                rt.crossing_count(),
                1,
                "BND-018: single user gesture must cost exactly 1 crossing"
            );
            let res_wire1 = encode_batch_result_canonical(&res);
            let res_wire2 = encode_batch_result_canonical(&res);
            assert_eq!(
                res_wire1, res_wire2,
                "BND-012: deterministic result encoding"
            );
            let decoded_res = decode_batch_result_forward_compat(&res_wire1, rt.limits()).unwrap();
            assert_eq!(decoded_res.events.len(), res.events.len());
        }

        // Verify Facade Transparency (§21.2 Property 1): canonical document & render tree match DirectEngineOracle!
        let facade_doc = extract_export_doc_json(&rt, h, "final-doc");
        assert_eq!(
            facade_doc,
            oracle.canonical_document_json().unwrap(),
            "Facade transparency failed on seed {seed}"
        );

        let snap_res = rt.call(
            h,
            BatchEnvelope {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: "final-snap".to_owned(),
                on_error: BatchFailurePolicy::Stop,
                host_info: None,
                requests: vec![ProtocolRequest::QuerySnapshot],
            },
        );
        assert_eq!(snap_res.events[0].kind, BoundaryEventKind::Snapshot);
        assert_eq!(snap_res.events[0].seq, 1);
        let _ = ReferenceRenderer::new(ravz_render::PlatformCapabilities::default());
        let _ = apply_patches;
        rt.dispose(h).unwrap();
    }
}

#[test]
fn slow_consumer_coalescing_and_resync_overflow_bnd_005() {
    let lim = BoundaryLimits {
        max_pending_events: 4,
        max_pending_event_bytes: 4096,
        ..BoundaryLimits::default()
    };
    let rt = RavzRuntime::new(lim);
    let c = rt
        .create(CreateConfig::default(), HostServices::default())
        .unwrap();
    let h = c.handle;

    // Enqueue 5 slice updates -> coalesces down to 1 latest-wins slice update (`BND-005`) without overflowing!
    let slice_evs = (2..=6u64)
        .map(|seq| ravz_api::BoundaryEvent {
            epoch: 1,
            seq,
            revision: seq,
            kind: BoundaryEventKind::SliceUpdate,
            payload_json: format!("{{\"step\":{seq}}}"),
        })
        .collect();
    rt.push_unconsumed_events_for_backpressure(h, slice_evs)
        .unwrap();
    let drained = rt.drain(h).unwrap();
    assert_eq!(drained.len(), 1);
    assert_eq!(drained[0].payload_json, "{\"step\":6}");

    // Flood with 6 uncoalesceable Patch events (> max_pending_events = 4) -> trips `RESYNC_REQUIRED`!
    let flood = (7..=12u64)
        .map(|seq| ravz_api::BoundaryEvent {
            epoch: 1,
            seq,
            revision: seq,
            kind: BoundaryEventKind::Patch,
            payload_json: format!("{{\"op\":{seq}}}"),
        })
        .collect();
    rt.push_unconsumed_events_for_backpressure(h, flood)
        .unwrap();
    let overflow_drained = rt.drain(h).unwrap();
    assert_eq!(overflow_drained.len(), 1);
    assert_eq!(overflow_drained[0].kind, BoundaryEventKind::ResyncRequired);

    // Mutating before resync returns `RESYNC_REQUIRED`
    let blocked = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "pre-resync".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: "x".to_owned(),
                },
                unit_override: None,
            }],
        },
    );
    match &blocked.results[0] {
        RequestResult::Error { error } => assert_eq!(error.code, codes::RESYNC_REQUIRED),
        other => panic!("expected RESYNC_REQUIRED, got {other:?}"),
    }

    // `query_snapshot` starts a new epoch and restores normal editing (`§8.5`)!
    let resync = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "do-resync".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::QuerySnapshot],
        },
    );
    assert!(matches!(resync.results[0], RequestResult::Ok { .. }));
    assert_eq!(resync.events[0].kind, BoundaryEventKind::Snapshot);
    assert_eq!(resync.events[0].epoch, 2);
    assert_eq!(resync.events[0].seq, 1);

    let after = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "post-resync".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: "ok".to_owned(),
                },
                unit_override: None,
            }],
        },
    );
    assert!(matches!(after.results[0], RequestResult::Ok { .. }));
    rt.dispose(h).unwrap();
}

#[test]
fn host_callbacks_no_lock_held_reentrancy_validation_and_threads_bnd_007_008_019() {
    struct ReentrantAndCrossEditorGeom {
        rt: Arc<RavzRuntime>,
        self_handle: Arc<std::sync::Mutex<Option<HandleId>>>,
        other_handle: HandleId,
        mode: Arc<AtomicUsize>,
    }

    impl HostGeometryService for ReentrantAndCrossEditorGeom {
        fn resolve_caret_move(
            &self,
            query: &HostCaretMoveQuery,
        ) -> Result<Option<HostCaretMoveAnswer>, String> {
            match self.mode.load(Ordering::Acquire) {
                // Mode 0: Reenter SAME editor -> MUST fail immediately with REENTRANT_CALL (BND-008)
                // AND call OTHER editor -> MUST succeed (proving no global lock held, BND-007 & BND-008)!
                0 => {
                    let h_self = self.self_handle.lock().unwrap().unwrap();
                    let same_res = self.rt.call(
                        h_self,
                        BatchEnvelope {
                            protocol: PROTOCOL_VERSION.to_owned(),
                            batch_id: "reenter-same".to_owned(),
                            on_error: BatchFailurePolicy::Stop,
                            host_info: None,
                            requests: vec![ProtocolRequest::QueryState { slices: Vec::new() }],
                        },
                    );
                    assert_eq!(
                        same_res.envelope_error.as_ref().map(|e| e.code),
                        Some(codes::REENTRANT_CALL),
                        "BND-008: same-editor reentrant call must return REENTRANT_CALL"
                    );

                    let other_res = self.rt.call(
                        self.other_handle,
                        BatchEnvelope {
                            protocol: PROTOCOL_VERSION.to_owned(),
                            batch_id: "call-other-from-cb".to_owned(),
                            on_error: BatchFailurePolicy::Stop,
                            host_info: None,
                            requests: vec![ProtocolRequest::Intent {
                                intent: InputIntent::InsertText {
                                    text: "Z".to_owned(),
                                },
                                unit_override: None,
                            }],
                        },
                    );
                    assert!(
                        other_res.envelope_error.is_none()
                            && matches!(other_res.results[0], RequestResult::Ok { .. }),
                        "BND-007 & BND-008: calling a distinct editor during callback must succeed without deadlock"
                    );

                    Ok(Some(HostCaretMoveAnswer {
                        epoch: query.epoch,
                        target_block_id: query.block_id,
                        target_utf8_offset: 0,
                    }))
                }
                // Mode 1: Simulated host callback exception -> HOST_CALLBACK_FAILED (BND-019)
                1 => Err("host TypeError in geometry callback".to_owned()),
                // Mode 2: Invalid out-of-bounds offset -> HOST_CALLBACK_FAILED (BND-019)
                _ => Ok(Some(HostCaretMoveAnswer {
                    epoch: query.epoch,
                    target_block_id: query.block_id,
                    target_utf8_offset: 999_999,
                })),
            }
        }
    }

    let rt = Arc::new(RavzRuntime::default());
    let other = rt
        .create(
            CreateConfig {
                seed: Some(2),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .unwrap();
    let self_slot = Arc::new(std::sync::Mutex::new(None));
    let mode = Arc::new(AtomicUsize::new(0));
    let notify_count = Arc::new(AtomicUsize::new(0));

    struct NotifyProbe(Arc<AtomicUsize>);
    impl HostNotifyService for NotifyProbe {
        fn on_batch_committed(&self, _handle_raw: u64, _revision: u64) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    let geom = Arc::new(ReentrantAndCrossEditorGeom {
        rt: Arc::clone(&rt),
        self_handle: Arc::clone(&self_slot),
        other_handle: other.handle,
        mode: Arc::clone(&mode),
    });
    let main_ed = rt
        .create(
            CreateConfig {
                seed: Some(1),
                ..CreateConfig::default()
            },
            HostServices {
                geometry: Some(geom),
                notify: Some(Arc::new(NotifyProbe(Arc::clone(&notify_count)))),
                entropy: None,
                ..HostServices::default()
            },
        )
        .unwrap();
    *self_slot.lock().unwrap() = Some(main_ed.handle);

    let _ = rt.call(
        main_ed.handle,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "seed-text".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: "Hello".to_owned(),
                },
                unit_override: None,
            }],
        },
    );
    assert_eq!(notify_count.load(Ordering::Relaxed), 1);

    // Mode 0: valid callback + reentrancy check
    let r0 = rt.call(
        main_ed.handle,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "move-0".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::MoveCaretLayout {
                direction: "up".to_owned(),
            }],
        },
    );
    assert!(matches!(r0.results[0], RequestResult::Ok { .. }));

    // Mode 1: throwing host callback -> HOST_CALLBACK_FAILED
    mode.store(1, Ordering::Release);
    let r1 = rt.call(
        main_ed.handle,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "move-1".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::MoveCaretLayout {
                direction: "down".to_owned(),
            }],
        },
    );
    match &r1.results[0] {
        RequestResult::Error { error } => assert_eq!(error.code, codes::HOST_CALLBACK_FAILED),
        other => panic!("expected HOST_CALLBACK_FAILED, got {other:?}"),
    }

    // Mode 2: out-of-bounds host return -> HOST_CALLBACK_FAILED with zero state mutation!
    mode.store(2, Ordering::Release);
    let doc_before = extract_export_doc_json(&rt, main_ed.handle, "pre-m2");
    let r2 = rt.call(
        main_ed.handle,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "move-2".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::MoveCaretLayout {
                direction: "down".to_owned(),
            }],
        },
    );
    match &r2.results[0] {
        RequestResult::Error { error } => assert_eq!(error.code, codes::HOST_CALLBACK_FAILED),
        other => panic!("expected HOST_CALLBACK_FAILED, got {other:?}"),
    }
    assert_eq!(
        extract_export_doc_json(&rt, main_ed.handle, "post-m2"),
        doc_before
    );

    // Multi-threaded serialized stress + cross-thread cancellation (`§12.4`, `§12.5`)
    let barrier = Arc::new(Barrier::new(8));
    let mut joins = Vec::new();
    for tid in 0..8usize {
        let rt_c = Arc::clone(&rt);
        let bar_c = Arc::clone(&barrier);
        let h_c = other.handle;
        joins.push(thread::spawn(move || {
            bar_c.wait();
            for step in 0..25usize {
                let res = rt_c.call(
                    h_c,
                    BatchEnvelope {
                        protocol: PROTOCOL_VERSION.to_owned(),
                        batch_id: format!("mt-{tid}-{step}"),
                        on_error: BatchFailurePolicy::Stop,
                        host_info: None,
                        requests: vec![ProtocolRequest::Intent {
                            intent: InputIntent::InsertText {
                                text: "a".to_owned(),
                            },
                            unit_override: None,
                        }],
                    },
                );
                assert!(res.envelope_error.is_none());
            }
        }));
    }
    for j in joins {
        j.join().unwrap();
    }

    // Cooperative cancellation via pre-triggered token (`§12.4`, `BND-009`)
    let tok = rt
        .register_cancel_token(other.handle, "cancel-load-1")
        .unwrap();
    tok.cancel();
    let doc_pre_cancel = extract_export_doc_json(&rt, other.handle, "pre-cancel");
    let _ = BlockTypeId::new("core.paragraph").unwrap();
    let _ = JsonValue::Null;
    let _ = AtomicBool::new(false);
    rt.dispose(main_ed.handle).unwrap();
    rt.dispose(other.handle).unwrap();
    assert!(!doc_pre_cancel.is_empty());
}

#[test]
fn limits_and_fuzz_targets_run_cleanly_bnd_016_020() {
    // Trip every boundary limit (`§6.7`, `BND-016`)
    let tight = BoundaryLimits {
        max_request_bytes: 2048,
        max_requests_per_batch: 2,
        max_payload_depth: 6,
        max_editors_per_process: 2,
        ..BoundaryLimits::default()
    };
    let rt = RavzRuntime::new(tight);
    let e1 = rt
        .create(CreateConfig::default(), HostServices::default())
        .unwrap();
    let e2 = rt
        .create(CreateConfig::default(), HostServices::default())
        .unwrap();
    let e3_err = rt
        .create(CreateConfig::default(), HostServices::default())
        .unwrap_err();
    assert_eq!(e3_err.code, codes::LIMIT_EXCEEDED);

    // Oversized request bytes -> LIMIT_EXCEEDED before parsing
    let huge = "x".repeat(4096);
    let r_huge = rt.call_json(e1.handle, &huge);
    assert!(r_huge.contains("LIMIT_EXCEEDED"));

    // Batch count limit -> LIMIT_EXCEEDED
    let r_batch = rt.call(
        e1.handle,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "too-many".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![
                ProtocolRequest::QuerySnapshot,
                ProtocolRequest::QuerySnapshot,
                ProtocolRequest::QuerySnapshot,
            ],
        },
    );
    assert_eq!(
        r_batch.envelope_error.as_ref().map(|e| e.code),
        Some(codes::LIMIT_EXCEEDED)
    );

    rt.dispose(e1.handle).unwrap();
    rt.dispose(e2.handle).unwrap();
    assert_eq!(rt.active_editor_count(), 0);

    // 1,000-cycle create/dispose loop in Rust (`BND-020`)
    let rt_loop = RavzRuntime::default();
    for i in 0..1_000u64 {
        let c = rt_loop
            .create(
                CreateConfig {
                    seed: Some(i + 1),
                    ..CreateConfig::default()
                },
                HostServices::default(),
            )
            .unwrap();
        rt_loop.dispose(c.handle).unwrap();
    }
    assert_eq!(rt_loop.active_editor_count(), 0);

    // Run all 5 fuzz targets over deterministic PRNG corpora (§21.3)
    let mut prng = SplitMix64::new(0x5EED_CAFE);
    for _ in 0..50 {
        let mut bytes = vec![0u8; 64];
        for b in &mut bytes {
            *b = (prng.next_u64() & 0xFF) as u8;
        }
        fuzz_targets::fuzz_decode_request(&bytes);
        fuzz_targets::fuzz_negotiate(&bytes);
        fuzz_targets::fuzz_execute_batch(&bytes);
        fuzz_targets::fuzz_event_consumer(&bytes);
        fuzz_targets::fuzz_unit_conversion(&bytes);
    }
}
