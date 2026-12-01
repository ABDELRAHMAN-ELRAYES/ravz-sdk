//! Production `ravz-api` conformance target (`§18.4`, `BND-017`) driving both:
//! 1. `contracts/vectors/api/**/*.json` (20 boundary protocol vectors)
//! 2. `contracts/vectors/skeleton/*.json` (Phase 0 skeleton vectors re-targeted from `spikes/toy-engine` to `ravz-api`)
//!
//! Also emits a canonical JSON report (`run_api_and_skeleton_canonical_report`) so WASM and Native
//! C-ABI conformance runners verify byte-identical `actual` outputs across every platform (`BND-017`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ravz_api::{
    BatchEnvelope, BatchFailurePolicy, CreateConfig, HandleId, HostServices, ProtocolRequest,
    RavzRuntime, RequestResult, WireOffset, WirePosition, WireSelection, WireUnit,
    PROTOCOL_VERSION,
};
use ravz_doc::richtext::MarkKind;
use ravz_doc::{
    decode_document, parse_json_bounded, BlockId, BlockRegistry, CodecLimits, JsonValue, ParentId,
};
use ravz_editor::{Command, InputIntent};

use crate::conformance::load_json;

/// Executes a single `area == "api"` conformance vector file against [`RavzRuntime`] and returns `1`.
pub fn run_api_vector_file(path: &Path) -> usize {
    let vec = load_json(path);
    let _ = evaluate_api_vector(&vec, false);
    1
}

/// Executes a single re-targeted `area == "skeleton"` conformance vector file through [`RavzRuntime`].
pub fn run_skeleton_vector_file(path: &Path) -> usize {
    let vec = load_json(path);
    let _ = evaluate_skeleton_vector(&vec, false);
    1
}

/// Negative verification (`§18.4`, `§24.4`): proves a deliberately wrong target output is caught
/// and rejected by the skeleton conformance comparator.
pub fn verify_deliberate_wrong_target_fails(vectors_root: &Path) {
    let batch_path = vectors_root.join("skeleton/skeleton-batch-001.json");
    let vec = load_json(&batch_path);
    let panicked = std::panic::catch_unwind(|| {
        let _ = evaluate_skeleton_vector(&vec, true);
    });
    assert!(
        panicked.is_err(),
        "deliberately wrong conformance target MUST fail assertion (§18.4)"
    );
}

/// Produces a deterministic canonical JSON report for all `skeleton` + `api` vectors so JS/WASM
/// and Native C-ABI runners can compare their canonical results byte-for-byte (`BND-017`).
#[must_use]
pub fn run_api_and_skeleton_canonical_report(vectors_root: &Path) -> String {
    let mut entries = Vec::new();
    for file in walk_sorted_json(&vectors_root.join("skeleton")) {
        let vec = load_json(&file);
        let id = vec
            .as_object()
            .and_then(|o| o.get("id"))
            .and_then(JsonValue::as_str)
            .expect("vector id")
            .to_owned();
        let summary = evaluate_skeleton_vector(&vec, false);
        entries.push((id, summary));
    }
    for file in walk_sorted_json(&vectors_root.join("api")) {
        let vec = load_json(&file);
        let id = vec
            .as_object()
            .and_then(|o| o.get("id"))
            .and_then(JsonValue::as_str)
            .expect("vector id")
            .to_owned();
        let summary = evaluate_api_vector(&vec, false);
        entries.push((id, summary));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = format!("{{\"count\":{},\"vectors\":[", entries.len());
    for (i, (id, actual_json)) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"actual\":");
        out.push_str(actual_json);
        out.push_str(",\"id\":\"");
        out.push_str(id);
        out.push_str("\"}");
    }
    out.push_str("]}");
    out
}

fn evaluate_api_vector(vec_val: &JsonValue, _tamper: bool) -> String {
    let obj = vec_val.as_object().expect("vector object");
    let id = obj
        .get("id")
        .and_then(JsonValue::as_str)
        .expect("vector id");
    let input = obj
        .get("input")
        .and_then(JsonValue::as_object)
        .expect("vector input");
    let mode = input
        .get("mode")
        .and_then(JsonValue::as_str)
        .expect("input.mode");

    let rt = RavzRuntime::default();

    match mode {
        "negotiate" => {
            let hello_raw = encode_val(input.get("hello").expect("hello"));
            match rt.negotiate_json(&hello_raw) {
                Ok(core_json) => {
                    let expected = obj
                        .get("expected")
                        .and_then(JsonValue::as_object)
                        .unwrap_or_else(|| {
                            panic!("{id}: unexpected negotiate success {core_json}")
                        });
                    let parsed = parse_json_bounded(&core_json, &CodecLimits::default()).unwrap();
                    let p_obj = parsed.as_object().unwrap();
                    let sel = p_obj.get("selectedProtocol").unwrap().as_str().unwrap();
                    let hash = p_obj.get("contractBuildHash").unwrap().as_str().unwrap();
                    assert_eq!(
                        sel,
                        expected.get("selectedProtocol").unwrap().as_str().unwrap(),
                        "{id}: selectedProtocol"
                    );
                    assert_eq!(
                        hash,
                        expected.get("contractBuildHash").unwrap().as_str().unwrap(),
                        "{id}: contractBuildHash"
                    );
                    format!("{{\"contractBuildHash\":\"{hash}\",\"selectedProtocol\":\"{sel}\"}}")
                }
                Err(err) => {
                    let exp_err = obj
                        .get("expected_error")
                        .and_then(JsonValue::as_str)
                        .unwrap_or_else(|| panic!("{id}: unexpected negotiate error {err}"));
                    assert_eq!(err.code.id, exp_err, "{id}: expected error code");
                    format!("{{\"error\":\"{}\"}}", err.code.id)
                }
            }
        }
        "foreign_handle_call" => {
            let h_str = input
                .get("handle")
                .and_then(JsonValue::as_str)
                .expect("handle");
            let h = HandleId::from_wire_str(h_str).unwrap();
            let batch_raw = encode_val(input.get("batch").expect("batch"));
            let res_raw = rt.call_json(h, &batch_raw);
            let parsed = parse_json_bounded(&res_raw, &CodecLimits::default()).unwrap();
            let code = parsed
                .as_object()
                .and_then(|o| o.get("envelopeError"))
                .and_then(JsonValue::as_object)
                .and_then(|e| e.get("code"))
                .and_then(JsonValue::as_str)
                .expect("envelopeError.code");
            let exp_err = obj
                .get("expected_error")
                .and_then(JsonValue::as_str)
                .expect("expected_error");
            assert_eq!(code, exp_err, "{id}: foreign handle error");
            format!("{{\"error\":\"{code}\"}}")
        }
        "raw_call" => {
            let cfg_raw = encode_val(input.get("config").expect("config"));
            let created_raw = rt
                .create_json(&cfg_raw, HostServices::default())
                .expect("create_json");
            let h = extract_handle_from_create(&created_raw);
            let ch = input
                .get("rawRepeatChar")
                .and_then(JsonValue::as_str)
                .unwrap_or("A");
            let count = input
                .get("rawRepeatCount")
                .and_then(JsonValue::as_i64)
                .unwrap_or(2048) as usize;
            let raw_payload = ch.repeat(count);
            let res_raw = rt.call_json(h, &raw_payload);
            let parsed = parse_json_bounded(&res_raw, &CodecLimits::default()).unwrap();
            let code = parsed
                .as_object()
                .and_then(|o| o.get("envelopeError"))
                .and_then(JsonValue::as_object)
                .and_then(|e| e.get("code"))
                .and_then(JsonValue::as_str)
                .expect("envelopeError.code");
            let exp_err = obj
                .get("expected_error")
                .and_then(JsonValue::as_str)
                .expect("expected_error");
            assert_eq!(code, exp_err, "{id}: raw_call error");
            rt.dispose(h).unwrap();
            format!("{{\"error\":\"{code}\"}}")
        }
        "session" => {
            let cfg_raw = encode_val(input.get("config").expect("config"));
            let created_raw = rt
                .create_json(&cfg_raw, HostServices::default())
                .unwrap_or_else(|e| panic!("{id}: create failed: {e}"));
            let h = extract_handle_from_create(&created_raw);

            let batches = input
                .get("batches")
                .and_then(JsonValue::as_array)
                .expect("batches");
            let mut batch_statuses: Vec<Vec<String>> = Vec::new();
            let mut result_err_codes: Vec<Vec<Option<String>>> = Vec::new();
            let mut event_seqs: Vec<Vec<String>> = Vec::new();
            let mut replayed_flags: Vec<bool> = Vec::new();
            let mut env_err_codes: Vec<Option<String>> = Vec::new();

            for b_val in batches {
                let b_raw = encode_val(b_val);
                let out_raw = rt.call_json(h, &b_raw);
                let parsed = parse_json_bounded(&out_raw, &CodecLimits::default()).unwrap();
                let o = parsed.as_object().unwrap();

                replayed_flags.push(
                    o.get("replayed")
                        .and_then(JsonValue::as_bool)
                        .unwrap_or(false),
                );
                let env_code = o
                    .get("envelopeError")
                    .and_then(JsonValue::as_object)
                    .and_then(|e| e.get("code"))
                    .and_then(JsonValue::as_str)
                    .map(str::to_owned);
                env_err_codes.push(env_code);

                let mut statuses = Vec::new();
                let mut codes_row = Vec::new();
                for r_item in o.get("results").and_then(JsonValue::as_array).unwrap() {
                    let ro = r_item.as_object().unwrap();
                    statuses.push(ro.get("status").unwrap().as_str().unwrap().to_owned());
                    let c = ro
                        .get("error")
                        .and_then(JsonValue::as_object)
                        .and_then(|e| e.get("code"))
                        .and_then(JsonValue::as_str)
                        .map(str::to_owned);
                    codes_row.push(c);
                }
                batch_statuses.push(statuses);
                result_err_codes.push(codes_row);

                let mut seqs = Vec::new();
                for ev_item in o.get("events").and_then(JsonValue::as_array).unwrap() {
                    let eo = ev_item.as_object().unwrap();
                    let ep = eo.get("epoch").unwrap().as_str().unwrap();
                    let sq = eo.get("seq").unwrap().as_str().unwrap();
                    seqs.push(format!("{ep}:{sq}"));
                }
                event_seqs.push(seqs);
            }

            let mut final_plain: Option<String> = None;
            if input
                .get("verifyFinalText")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false)
            {
                let exp_call = rt.call_json(
                    h,
                    "{\"protocol\":\"1.0\",\"batchId\":\"__vec_export\",\"onError\":\"stop\",\"requests\":[{\"kind\":\"export_document\",\"payload\":{\"includeFingerprint\":false}}]}",
                );
                let p = parse_json_bounded(&exp_call, &CodecLimits::default()).unwrap();
                let doc_str = p
                    .as_object()
                    .unwrap()
                    .get("results")
                    .unwrap()
                    .as_array()
                    .unwrap()[0]
                    .as_object()
                    .unwrap()
                    .get("data")
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .get("documentJson")
                    .unwrap()
                    .as_str()
                    .unwrap();
                let reg = BlockRegistry::with_builtins();
                let doc = decode_document(doc_str, &reg).unwrap();
                let mut texts = Vec::new();
                for bid in doc.children_of(ParentId::Root) {
                    if let Some(blk) = doc.block(*bid) {
                        texts.push(blk.content.to_plain_text());
                    }
                }
                final_plain = Some(texts.join("\n"));
            }

            if input
                .get("disposeAfter")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false)
            {
                rt.dispose(h).unwrap();
                if input
                    .get("doubleDispose")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false)
                {
                    rt.dispose(h).unwrap();
                }
            }

            let mut disposed_env_err: Option<String> = None;
            if let Some(after_b) = input.get("callAfterDispose") {
                let raw = rt.call_json(h, &encode_val(after_b));
                let p = parse_json_bounded(&raw, &CodecLimits::default()).unwrap();
                disposed_env_err = p
                    .as_object()
                    .and_then(|o| o.get("envelopeError"))
                    .and_then(JsonValue::as_object)
                    .and_then(|e| e.get("code"))
                    .and_then(JsonValue::as_str)
                    .map(str::to_owned);
            }

            let expected = obj
                .get("expected")
                .and_then(JsonValue::as_object)
                .expect("expected object");

            if let Some(exp_bs) = expected.get("batchStatuses").and_then(JsonValue::as_array) {
                assert_eq!(batch_statuses.len(), exp_bs.len(), "{id}: batch count");
                for (i, row) in exp_bs.iter().enumerate() {
                    let want: Vec<String> = row
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned())
                        .collect();
                    assert_eq!(batch_statuses[i], want, "{id}: batchStatuses[{i}]");
                }
            }
            if let Some(exp_seqs) = expected.get("eventSeqs").and_then(JsonValue::as_array) {
                for (i, row) in exp_seqs.iter().enumerate() {
                    let want: Vec<String> = row
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_owned())
                        .collect();
                    assert_eq!(event_seqs[i], want, "{id}: eventSeqs[{i}]");
                }
            }
            if let Some(exp_rep) = expected.get("replayedFlags").and_then(JsonValue::as_array) {
                let want: Vec<bool> = exp_rep.iter().map(|v| v.as_bool().unwrap()).collect();
                assert_eq!(replayed_flags, want, "{id}: replayedFlags");
            }
            if let Some(exp_rc) = expected
                .get("resultErrorCodes")
                .and_then(JsonValue::as_array)
            {
                for (i, row) in exp_rc.iter().enumerate() {
                    let want: Vec<Option<String>> = row
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().map(str::to_owned))
                        .collect();
                    assert_eq!(result_err_codes[i], want, "{id}: resultErrorCodes[{i}]");
                }
            }
            if let Some(exp_ec) = expected
                .get("envelopeErrorCodes")
                .and_then(JsonValue::as_array)
            {
                let want: Vec<Option<String>> = exp_ec
                    .iter()
                    .map(|v| v.as_str().map(str::to_owned))
                    .collect();
                assert_eq!(env_err_codes, want, "{id}: envelopeErrorCodes");
            }
            if let Some(exp_txt) = expected.get("finalPlainText").and_then(JsonValue::as_str) {
                assert_eq!(
                    final_plain.as_deref(),
                    Some(exp_txt),
                    "{id}: finalPlainText"
                );
            }
            if let Some(exp_disp) = expected
                .get("disposedEnvelopeError")
                .and_then(JsonValue::as_str)
            {
                assert_eq!(
                    disposed_env_err.as_deref(),
                    Some(exp_disp),
                    "{id}: disposedEnvelopeError"
                );
            }

            // Build canonical deterministic summary JSON for cross-binding comparison (`BND-017`)
            let mut summary = String::from("{\"statuses\":[");
            for (i, row) in batch_statuses.iter().enumerate() {
                if i > 0 {
                    summary.push(',');
                }
                summary.push('[');
                for (j, st) in row.iter().enumerate() {
                    if j > 0 {
                        summary.push(',');
                    }
                    summary.push('"');
                    summary.push_str(st);
                    summary.push('"');
                }
                summary.push(']');
            }
            summary.push(']');
            if let Some(txt) = &final_plain {
                summary.push_str(",\"text\":");
                push_escaped(txt, &mut summary);
            }
            summary.push('}');
            summary
        }
        other => panic!("{id}: unknown api vector mode '{other}'"),
    }
}

fn evaluate_skeleton_vector(vec_val: &JsonValue, tamper: bool) -> String {
    let obj = vec_val.as_object().expect("skeleton vector object");
    let id = obj.get("id").unwrap().as_str().unwrap();
    let input = obj.get("input").unwrap().as_object().unwrap();
    let unit_str = input.get("unit").unwrap().as_str().unwrap();
    let wire_unit = WireUnit::parse(unit_str).unwrap();

    // Map symbolic skeleton IDs ("b1", "b2", ...) to deterministic BlockIds (1, 2, ...)
    let mut sym_to_num: BTreeMap<String, u128> = BTreeMap::new();
    let mut num_to_sym: BTreeMap<u128, String> = BTreeMap::new();
    let init_blocks = input.get("initialBlocks").unwrap().as_array().unwrap();
    let mut blocks_json_items = Vec::new();
    for (idx, b) in init_blocks.iter().enumerate() {
        let bo = b.as_object().unwrap();
        let sym = bo.get("id").unwrap().as_str().unwrap().to_owned();
        let num = (idx as u128) + 1;
        sym_to_num.insert(sym.clone(), num);
        num_to_sym.insert(num, sym);
        let text = bo.get("text").unwrap().as_str().unwrap();
        let pos_ch = (b'F' + (idx as u8)) as char;
        let mut content_str = String::new();
        if !text.is_empty() {
            content_str.push_str("{\"kind\":\"text\",\"marks\":[],\"text\":");
            push_escaped(text, &mut content_str);
            content_str.push('}');
        }
        blocks_json_items.push(format!(
            "{{\"content\":[{content_str}],\"id\":\"{num:032x}\",\"parentId\":null,\"position\":\"{pos_ch}\",\"properties\":{{}},\"type\":\"core.paragraph\"}}"
        ));
    }
    let init_doc_json = format!(
        "{{\"blocks\":[{}],\"deletedBlockIds\":[],\"documentId\":\"00000000000000000000000000000001\",\"metadata\":{{}},\"schemaVersion\":1}}",
        blocks_json_items.join(",")
    );

    let rt = RavzRuntime::default();
    let created = rt
        .create(
            CreateConfig {
                document_json: Some(init_doc_json),
                offset_unit: wire_unit,
                seed: Some(100),
                ..CreateConfig::default()
            },
            HostServices::default(),
        )
        .unwrap();
    let h = created.handle;

    let ops = input.get("ops").unwrap().as_array().unwrap();
    let mut touched_syms: Vec<String> = Vec::new();
    let mut encountered_error: Option<String> = None;

    for (step_idx, op_val) in ops.iter().enumerate() {
        let oo = op_val.as_object().unwrap();
        let op_name = oo.get("op").unwrap().as_str().unwrap();
        let sym_id = oo.get("blockId").unwrap().as_str().unwrap();
        let bid_num = *sym_to_num.get(sym_id).expect("known symbolic blockId");
        let bid = BlockId::new(bid_num).unwrap();

        let reqs = match op_name {
            "insert_text" => {
                let offset = oo.get("offset").unwrap().as_i64().unwrap();
                if offset < 0 {
                    encountered_error = Some("INVALID_ARGUMENT".to_owned());
                    break;
                }
                let text = oo.get("text").unwrap().as_str().unwrap().to_owned();
                vec![
                    ProtocolRequest::SetSelection {
                        selection: WireSelection::Collapsed(WirePosition {
                            block_id: bid,
                            offset: WireOffset {
                                unit: wire_unit,
                                value: offset as u32,
                            },
                        }),
                        normalize_grapheme: false,
                    },
                    ProtocolRequest::Intent {
                        intent: InputIntent::InsertText { text },
                        unit_override: None,
                    },
                ]
            }
            "repeat_insert" => {
                let offset = oo.get("offset").unwrap().as_i64().unwrap() as u32;
                let chunk = oo.get("chunk").unwrap().as_str().unwrap();
                let repeat = oo.get("repeat").unwrap().as_i64().unwrap() as usize;
                vec![
                    ProtocolRequest::SetSelection {
                        selection: WireSelection::Collapsed(WirePosition {
                            block_id: bid,
                            offset: WireOffset {
                                unit: wire_unit,
                                value: offset,
                            },
                        }),
                        normalize_grapheme: false,
                    },
                    ProtocolRequest::Intent {
                        intent: InputIntent::InsertText {
                            text: chunk.repeat(repeat),
                        },
                        unit_override: None,
                    },
                ]
            }
            "set_bold" => {
                let start = oo.get("start").unwrap().as_i64().unwrap() as u32;
                let end = oo.get("end").unwrap().as_i64().unwrap() as u32;
                vec![
                    ProtocolRequest::SetSelection {
                        selection: WireSelection::Range {
                            anchor: WirePosition {
                                block_id: bid,
                                offset: WireOffset {
                                    unit: wire_unit,
                                    value: start,
                                },
                            },
                            focus: WirePosition {
                                block_id: bid,
                                offset: WireOffset {
                                    unit: wire_unit,
                                    value: end,
                                },
                            },
                        },
                        normalize_grapheme: false,
                    },
                    ProtocolRequest::Command {
                        command: Command::ToggleMark {
                            mark: MarkKind::Bold,
                        },
                    },
                ]
            }
            "split_block" => {
                let offset = oo.get("offset").unwrap().as_i64().unwrap() as u32;
                let new_sym = oo.get("newBlockId").unwrap().as_str().unwrap().to_owned();
                let res = rt.call(
                    h,
                    BatchEnvelope {
                        protocol: PROTOCOL_VERSION.to_owned(),
                        batch_id: format!("skel-split-{step_idx}"),
                        on_error: BatchFailurePolicy::Stop,
                        host_info: None,
                        requests: vec![
                            ProtocolRequest::SetSelection {
                                selection: WireSelection::Collapsed(WirePosition {
                                    block_id: bid,
                                    offset: WireOffset {
                                        unit: wire_unit,
                                        value: offset,
                                    },
                                }),
                                normalize_grapheme: false,
                            },
                            ProtocolRequest::Command {
                                command: Command::SplitBlockAtSelection,
                            },
                            ProtocolRequest::QueryState {
                                slices: vec!["rootIds".to_owned()],
                            },
                        ],
                    },
                );
                if let Some(fail) = res.results.iter().find(|r| r.is_failure()) {
                    encountered_error = Some(map_skeleton_err_code(fail));
                    break;
                }
                if let RequestResult::Ok { data_json } = &res.results[2] {
                    let q = parse_json_bounded(data_json, &CodecLimits::default()).unwrap();
                    for rid_val in q
                        .as_object()
                        .unwrap()
                        .get("rootIds")
                        .unwrap()
                        .as_array()
                        .unwrap()
                    {
                        let n: u128 = rid_val.as_str().unwrap().parse().unwrap();
                        num_to_sym.entry(n).or_insert_with(|| {
                            sym_to_num.insert(new_sym.clone(), n);
                            new_sym.clone()
                        });
                    }
                }
                push_unique(&mut touched_syms, sym_id.to_owned());
                push_unique(&mut touched_syms, new_sym);
                continue;
            }
            other => panic!("{id}: unknown skeleton op '{other}'"),
        };

        let res = rt.call(
            h,
            BatchEnvelope {
                protocol: PROTOCOL_VERSION.to_owned(),
                batch_id: format!("skel-{step_idx}"),
                on_error: BatchFailurePolicy::Stop,
                host_info: None,
                requests: reqs,
            },
        );
        if let Some(fail) = res.results.iter().find(|r| r.is_failure()) {
            encountered_error = Some(map_skeleton_err_code(fail));
            break;
        }
        push_unique(&mut touched_syms, sym_id.to_owned());
    }

    if let Some(exp_err) = obj.get("expected_error").and_then(JsonValue::as_str) {
        let actual_err = encountered_error
            .unwrap_or_else(|| panic!("{id}: expected error {exp_err} but succeeded"));
        assert_eq!(actual_err, exp_err, "{id}: skeleton expected_error");
        rt.dispose(h).unwrap();
        return format!("{{\"error\":\"{actual_err}\"}}");
    }

    assert!(
        encountered_error.is_none(),
        "{id}: unexpected error {encountered_error:?}"
    );

    // Export canonical document through `ravz-api` and compare against `expected`
    let exp_res = rt.call(
        h,
        BatchEnvelope {
            protocol: PROTOCOL_VERSION.to_owned(),
            batch_id: "skel-export".to_owned(),
            on_error: BatchFailurePolicy::Stop,
            host_info: None,
            requests: vec![ProtocolRequest::ExportDocument {
                include_fingerprint: false,
                cancel_token: None,
            }],
        },
    );
    let doc_json = match &exp_res.results[0] {
        RequestResult::Ok { data_json } => {
            let p = parse_json_bounded(data_json, &CodecLimits::default()).unwrap();
            p.as_object()
                .unwrap()
                .get("documentJson")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        }
        other => panic!("{id}: export failed {other:?}"),
    };
    rt.dispose(h).unwrap();

    let reg = BlockRegistry::with_builtins();
    let doc = decode_document(&doc_json, &reg).unwrap();
    let root_ids = doc.children_of(ParentId::Root);
    let expected = obj.get("expected").unwrap().as_object().unwrap();

    if let Some(exp_blocks) = expected.get("blocks").and_then(JsonValue::as_array) {
        assert_eq!(root_ids.len(), exp_blocks.len(), "{id}: block count");
        for (idx, exp_b) in exp_blocks.iter().enumerate() {
            let eo = exp_b.as_object().unwrap();
            let blk = doc.block(root_ids[idx]).unwrap();
            let mut actual_text = blk.content.to_plain_text();
            if tamper {
                actual_text.push_str("__WRONG_TARGET__");
            }
            let want_sym = eo.get("id").unwrap().as_str().unwrap();
            assert_eq!(
                num_to_sym.get(&blk.id.as_u128()).map(String::as_str),
                Some(want_sym),
                "{id}: block symbolic id"
            );
            assert_eq!(
                actual_text,
                eo.get("text").unwrap().as_str().unwrap(),
                "{id}: block text"
            );
            // Verify bold ranges in vector's offset unit
            let bold_ranges = extract_bold_ranges_in_unit(&blk.content, wire_unit);
            let want_bold: Vec<(usize, usize)> = eo
                .get("bold")
                .unwrap()
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| {
                    let a = pair.as_array().unwrap();
                    (
                        a[0].as_i64().unwrap() as usize,
                        a[1].as_i64().unwrap() as usize,
                    )
                })
                .collect();
            assert_eq!(bold_ranges, want_bold, "{id}: bold ranges");
        }
    }

    if let Some(exp_cnt) = expected.get("blockCount").and_then(JsonValue::as_i64) {
        assert_eq!(root_ids.len(), exp_cnt as usize, "{id}: blockCount");
        let plain = doc.block(root_ids[0]).unwrap().content.to_plain_text();
        let exp_bytes = expected.get("byteLen").unwrap().as_i64().unwrap() as usize;
        let exp_prefix = expected.get("prefix").unwrap().as_str().unwrap();
        assert_eq!(plain.len(), exp_bytes, "{id}: byteLen");
        assert!(plain.starts_with(exp_prefix), "{id}: prefix");
    }

    if let Some(exp_patched) = expected
        .get("patchedBlockIds")
        .and_then(JsonValue::as_array)
    {
        let want: Vec<String> = exp_patched
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(touched_syms, want, "{id}: patchedBlockIds");
    }

    let first_len = root_ids
        .first()
        .and_then(|bid| doc.block(*bid))
        .map_or(0, |b| b.content.len_utf8());
    format!(
        "{{\"blocks\":{},\"firstBlockBytes\":{first_len}}}",
        root_ids.len()
    )
}

fn extract_bold_ranges_in_unit(
    rt: &ravz_doc::richtext::RichText,
    unit: WireUnit,
) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut cur_u8 = 0usize;
    let plain = rt.to_plain_text();
    for seg in rt.segments() {
        let len_u8 = seg.len_utf8();
        let has_bold = match seg {
            ravz_doc::richtext::InlineSegment::Text { marks, .. }
            | ravz_doc::richtext::InlineSegment::InlineNode { marks, .. } => {
                marks.iter().any(|m| m.kind() == MarkKind::Bold)
            }
            ravz_doc::richtext::InlineSegment::HardBreak => false,
        };
        if has_bold && len_u8 > 0 {
            let s = match unit {
                WireUnit::Utf16 => ravz_doc::utf8_to_utf16(
                    &plain,
                    ravz_doc::Utf8Offset::from_usize(cur_u8).unwrap(),
                )
                .unwrap()
                .as_u32() as usize,
                _ => cur_u8,
            };
            let e = match unit {
                WireUnit::Utf16 => ravz_doc::utf8_to_utf16(
                    &plain,
                    ravz_doc::Utf8Offset::from_usize(cur_u8 + len_u8).unwrap(),
                )
                .unwrap()
                .as_u32() as usize,
                _ => cur_u8 + len_u8,
            };
            out.push((s, e));
        }
        cur_u8 += len_u8;
    }
    out
}

fn map_skeleton_err_code(res: &RequestResult) -> String {
    match res {
        RequestResult::Rejected { error } | RequestResult::Error { error } => {
            if error.code.id.starts_with("TXT-")
                || error.code.id.starts_with("SEL-")
                || error.code.id == "ID-NOT-FOUND"
            {
                "INVALID_ARGUMENT".to_owned()
            } else {
                error.code.id.to_owned()
            }
        }
        _ => "INVALID_ARGUMENT".to_owned(),
    }
}

fn push_unique(vec: &mut Vec<String>, item: String) {
    if !vec.iter().any(|x| x == &item) {
        vec.push(item);
    }
}

fn extract_handle_from_create(raw: &str) -> HandleId {
    let parsed = parse_json_bounded(raw, &CodecLimits::default()).unwrap();
    let h_str = parsed
        .as_object()
        .unwrap()
        .get("handle")
        .unwrap()
        .as_str()
        .unwrap();
    HandleId::from_wire_str(h_str).unwrap()
}

fn encode_val(val: &JsonValue) -> String {
    let mut s = String::new();
    encode_json_val(val, &mut s);
    s
}

fn encode_json_val(val: &JsonValue, out: &mut String) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(n) => out.push_str(&n.to_string()),
        JsonValue::Float(f) => out.push_str(&f.as_f64().to_string()),
        JsonValue::String(s) => push_escaped(s, out),
        JsonValue::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                encode_json_val(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(obj) => {
            out.push('{');
            for (i, (k, v)) in obj.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                push_escaped(k, out);
                out.push(':');
                encode_json_val(v, out);
            }
            out.push('}');
        }
    }
}

fn push_escaped(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn walk_sorted_json(dir: &Path) -> Vec<PathBuf> {
    if !dir.exists() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        for entry in fs::read_dir(&cur).expect("read_dir") {
            let p = entry.expect("entry").path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|s| s.to_str()) == Some("json") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}
