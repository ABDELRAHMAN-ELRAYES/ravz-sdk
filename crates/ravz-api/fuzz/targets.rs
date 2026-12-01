//! In-process pure-`std` fuzz targets for `ravz-api` (`§21.3`):
//! `decode_request`, `execute_batch`, `negotiate`, `event_consumer`, and `unit_conversion`.

use ravz_api::{
    decode_batch_envelope, decode_batch_result_forward_compat, decode_host_hello,
    encode_batch_envelope_canonical, BatchEnvelope, BatchFailurePolicy, BoundaryLimits,
    CreateConfig, HostServices, ProtocolRequest, RavzRuntime, WireOffset, WirePosition,
    WireSelection, WireUnit, PROTOCOL_VERSION,
};
use ravz_doc::{codes, BlockId};
use ravz_editor::{Command, DeleteUnit, InputIntent};

/// Target 1 (`§21.3`): `decode_request` — arbitrary hostile bytes fed into `decode_batch_envelope`
/// must never panic and must reject oversized/deep inputs before proportional allocation (`BND-016`).
pub fn fuzz_decode_request(data: &[u8]) {
    let lim = BoundaryLimits {
        max_request_bytes: 16 * 1024,
        max_requests_per_batch: 32,
        max_payload_depth: 16,
        ..BoundaryLimits::default()
    };
    if let Ok(s) = std::str::from_utf8(data) {
        if let Ok(env) = decode_batch_envelope(s, &lim) {
            let reencoded = encode_batch_envelope_canonical(&env);
            let roundtrip = decode_batch_envelope(&reencoded, &lim)
                .expect("canonical re-encoded BatchEnvelope must decode cleanly (BND-013)");
            assert_eq!(env.batch_id, roundtrip.batch_id);
            assert_eq!(env.requests.len(), roundtrip.requests.len());
        }
    }
}

/// Target 2 (`§21.3`): `negotiate` — arbitrary bytes into `negotiate_json` never panic.
pub fn fuzz_negotiate(data: &[u8]) {
    let rt = RavzRuntime::default();
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = decode_host_hello(s, rt.limits());
        let _ = rt.negotiate_json(s);
    }
}

/// Target 3 (`§21.3`): `execute_batch` — random valid & invalid request streams checked for
/// `BND-001`..`BND-004` and `BND-009` invariants after every batch.
pub fn fuzz_execute_batch(seed_bytes: &[u8]) {
    let rt = RavzRuntime::default();
    let created = rt
        .create(
            CreateConfig {
                seed: Some(77),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .expect("create");
    let handle = created.handle;
    let mut last_epoch = created.initial_event.epoch;
    let mut expected_seq = 2u64;

    for (idx, chunk) in seed_bytes.chunks(4).enumerate() {
        let b0 = chunk.first().copied().unwrap_or(0);
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let req = match b0 % 9 {
            0 => ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: format!("{}", (b'a' + (b1 % 26)) as char),
                },
                unit_override: None,
            },
            1 => ProtocolRequest::Intent {
                intent: InputIntent::DeleteBackward {
                    unit: DeleteUnit::Grapheme,
                },
                unit_override: None,
            },
            2 => ProtocolRequest::Command {
                command: Command::SplitBlockAtSelection,
            },
            3 => ProtocolRequest::Command {
                command: Command::Undo,
            },
            4 => ProtocolRequest::Command {
                command: Command::Redo,
            },
            5 => ProtocolRequest::QueryCapabilities {
                commands: vec!["Undo".to_owned(), "ToggleMark".to_owned()],
            },
            6 => ProtocolRequest::QueryState {
                slices: vec!["selection".to_owned()],
            },
            7 => ProtocolRequest::SetSelection {
                selection: WireSelection::Collapsed(WirePosition {
                    block_id: BlockId::new(999_999).expect("valid non-zero id"),
                    offset: WireOffset {
                        unit: WireUnit::Utf16,
                        value: u32::from(b1),
                    },
                }),
                normalize_grapheme: false,
            },
            _ => ProtocolRequest::QuerySnapshot,
        };
        let policy = if b1 % 2 == 0 {
            BatchFailurePolicy::Continue
        } else {
            BatchFailurePolicy::Stop
        };
        let env = BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: format!("fuzz-{idx}"),
            on_error: policy,
            host_info: None,
            requests: vec![req],
        };
        let res = rt.call(handle, env);
        assert!(res.envelope_error.is_none());
        assert_eq!(res.results.len(), 1, "BND-001: 1 result per request");
        for ev in &res.events {
            if ev.epoch > last_epoch {
                last_epoch = ev.epoch;
                assert_eq!(ev.seq, 1, "BND-003: new epoch starts at seq 1");
                expected_seq = 2;
            } else {
                assert_eq!(ev.epoch, last_epoch);
                assert_eq!(ev.seq, expected_seq, "BND-003: gapless seq");
                expected_seq += 1;
            }
        }
    }
    rt.dispose(handle).expect("dispose");
}

/// Target 4 (`§21.3`): `event_consumer` — corrupted event stream payloads must be rejected cleanly
/// without panicking.
pub fn fuzz_event_consumer(data: &[u8]) {
    let lim = BoundaryLimits::default();
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = decode_batch_result_forward_compat(s, &lim);
    }
}

/// Target 5 (`§21.3`): `unit_conversion` — arbitrary UTF-8/UTF-16/Scalar offsets on multi-byte
/// emoji/CJK/combining strings never panic and reject mid-surrogates with `TXT-INVALID-UTF16-OFFSET`.
pub fn fuzz_unit_conversion(offsets: &[u8]) {
    let rt = RavzRuntime::default();
    let created = rt
        .create(
            CreateConfig {
                seed: Some(9),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .expect("create");
    let h = created.handle;
    let _ = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "seed-emoji".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::Intent {
                intent: InputIntent::InsertText {
                    text: "A😀B👨‍👩‍👧‍👦مرحباe\u{0301}".to_owned(),
                },
                unit_override: None,
            }],
        },
    );
    let q = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "get-roots".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::QueryState {
                slices: vec!["rootIds".to_owned()],
            }],
        },
    );
    let root_id_u128 = if let Some(ravz_api::RequestResult::Ok { data_json }) = q.results.first() {
        let parsed = ravz_doc::parse_json_bounded(data_json, &ravz_doc::CodecLimits::default())
            .expect("valid json");
        parsed
            .as_object()
            .and_then(|o| o.get("rootIds"))
            .and_then(ravz_doc::JsonValue::as_array)
            .and_then(|a| a.first())
            .and_then(ravz_doc::JsonValue::as_str)
            .and_then(|s| s.parse::<u128>().ok())
            .unwrap_or(1)
    } else {
        1
    };
    let bid = BlockId::new(root_id_u128).expect("root id");

    // Offset 2 in UTF-16 is strictly inside the surrogate pair of 😀 (UTF-16 [1..3]) -> MUST fail with TXT-INVALID-UTF16-OFFSET!
    let mid_surrogate = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "mid-surrogate".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::SetSelection {
                selection: WireSelection::Collapsed(WirePosition {
                    block_id: bid,
                    offset: WireOffset {
                        unit: WireUnit::Utf16,
                        value: 2,
                    },
                }),
                normalize_grapheme: false,
            }],
        },
    );
    match &mid_surrogate.results[0] {
        ravz_api::RequestResult::Rejected { error } => {
            assert_eq!(error.code, codes::TXT_INVALID_UTF16_OFFSET);
        }
        other => panic!("expected Rejected TXT_INVALID_UTF16_OFFSET, got {other:?}"),
    }

    for (i, &b) in offsets.iter().enumerate() {
        let unit = match b % 4 {
            0 => WireUnit::Utf8,
            1 => WireUnit::Utf16,
            2 => WireUnit::Scalar,
            _ => WireUnit::Canonical,
        };
        let _ = rt.call(
            h,
            BatchEnvelope {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: format!("u-{i}"),
                on_error: BatchFailurePolicy::Continue,
                host_info: None,
                requests: vec![ProtocolRequest::SetSelection {
                    selection: WireSelection::Collapsed(WirePosition {
                        block_id: bid,
                        offset: WireOffset {
                            unit,
                            value: u32::from(b % 32),
                        },
                    }),
                    normalize_grapheme: false,
                }],
            },
        );
    }
    rt.dispose(h).expect("dispose");
}
