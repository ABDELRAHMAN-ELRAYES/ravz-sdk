//! Phase 5 `area == "ext"` conformance target (`§15.3`, `§17`) executing all
//! `contracts/vectors/extension/**/*.json` vectors through [`ravz_api::RavzRuntime`] and emitting
//! a deterministic canonical JSON report (`run_ext_canonical_report`) for byte-identical
//! cross-binding parity checks across WASM (`@ravz/core`) and Native C-ABI (`ravz-uniffi`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ravz_api::{HandleId, HostServices, RavzRuntime};
use ravz_doc::{parse_json_bounded, CodecLimits, JsonValue};

use crate::conformance::load_json;

/// Executes a single `area == "ext"` conformance vector file against [`RavzRuntime`] and returns `1`.
pub fn run_ext_vector_file(path: &Path) -> usize {
    let vec = load_json(path);
    let _ = evaluate_ext_vector(&vec, false);
    1
}

/// Negative verification (`§17`): proves a deliberately wrong `ext` target output fails assertion.
pub fn verify_deliberate_wrong_ext_target_fails(vectors_root: &Path) {
    let p = vectors_root.join("extension/manifest-and-compat/ext-manifest-001.json");
    let vec = load_json(&p);
    let panicked = std::panic::catch_unwind(|| {
        let _ = evaluate_ext_vector(&vec, true);
    });
    assert!(
        panicked.is_err(),
        "deliberately wrong ext conformance target MUST fail assertion (§17)"
    );
}

/// Produces a deterministic canonical JSON report for all `contracts/vectors/extension/**/*.json`
/// vectors so WASM and Native C-ABI runners verify byte-identical `actual` outputs (`§15.3`).
#[must_use]
pub fn run_ext_canonical_report(vectors_root: &Path) -> String {
    let mut entries = Vec::new();
    for file in walk_sorted_json(&vectors_root.join("extension")) {
        let vec = load_json(&file);
        let id = vec
            .as_object()
            .and_then(|o| o.get("id"))
            .and_then(JsonValue::as_str)
            .expect("vector id")
            .to_owned();
        let actual_json = evaluate_ext_vector(&vec, false);
        entries.push((id, actual_json));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out = format!("{{\"count\":{},\"vectors\":[", entries.len());
    for (i, (id, actual)) in entries.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str("{\"actual\":");
        out.push_str(actual);
        out.push_str(",\"id\":\"");
        out.push_str(id);
        out.push_str("\"}");
    }
    out.push_str("]}");
    out
}

fn evaluate_ext_vector(vec_val: &JsonValue, tamper: bool) -> String {
    let obj = vec_val.as_object().expect("vector object");
    let id = obj
        .get("id")
        .and_then(JsonValue::as_str)
        .expect("vector id");
    let input = obj
        .get("input")
        .and_then(JsonValue::as_object)
        .expect("vector input");
    let use_pack = input
        .get("useTestHandlerPack")
        .and_then(JsonValue::as_bool)
        .unwrap_or(false);
    let create_val = input.get("create").expect("input.create");
    let create_raw = encode_canonical(create_val);

    let rt = RavzRuntime::default();
    let make_services = || HostServices {
        use_standard_test_handler_pack: use_pack,
        ..HostServices::default()
    };

    if let Some(exp_err) = obj.get("expected_error").and_then(JsonValue::as_str) {
        let err = rt
            .create_json(&create_raw, make_services())
            .expect_err(&format!("{id}: expected create error {exp_err}"));
        let got_code = if tamper { "TAMPERED_CODE" } else { err.code.id };
        assert_eq!(got_code, exp_err, "{id}: expected_error mismatch");
        return format!("{{\"error\":\"{got_code}\"}}");
    }

    let created_raw = rt
        .create_json(&create_raw, make_services())
        .unwrap_or_else(|e| panic!("{id}: create_json failed unexpectedly: {e:?}"));
    let created_val = parse_json(&created_raw);
    let handle_u64 = created_val
        .as_object()
        .and_then(|o| o.get("handle"))
        .and_then(JsonValue::as_str)
        .and_then(|s| s.parse::<u64>().ok())
        .expect("created handle");
    let handle = HandleId::from_raw(handle_u64).expect("valid handle");

    let mut step_statuses: Vec<Vec<String>> = Vec::new();
    let mut resolved_order: Vec<String> = Vec::new();
    let mut canonical_mark_order: Vec<String> = Vec::new();
    let mut statuses_summary: Vec<JsonValue> = Vec::new();
    let mut diag_codes: Vec<String> = Vec::new();
    let mut ui_item_ids: Vec<String> = Vec::new();
    let mut ui_shortcut_hints: Vec<String> = Vec::new();
    let mut keymap_matches: Vec<String> = Vec::new();
    let mut exported_block_kinds: Vec<String> = Vec::new();
    let mut exported_plain_texts: Vec<String> = Vec::new();
    let mut reversed_matches_forward: Option<bool> = None;
    let mut without_diag_codes: Vec<String> = Vec::new();
    let mut reloaded_block_kinds: Vec<String> = Vec::new();

    if let Some(steps) = input.get("steps").and_then(JsonValue::as_array) {
        for step in steps {
            let so = step.as_object().expect("step object");
            let op = so.get("op").and_then(JsonValue::as_str).expect("step.op");
            match op {
                "call" => {
                    let batch_val = so.get("batch").expect("step.batch");
                    let batch_raw = encode_canonical(batch_val);
                    let res_raw = rt.call_json(handle, &batch_raw);
                    let res_val = parse_json(&res_raw);
                    let ro = res_val.as_object().expect("batch result obj");
                    let results = ro
                        .get("results")
                        .and_then(JsonValue::as_array)
                        .expect("results array");
                    let reqs = batch_val
                        .as_object()
                        .and_then(|b| b.get("requests"))
                        .and_then(JsonValue::as_array)
                        .expect("requests array");

                    let mut batch_tags = Vec::with_capacity(results.len());
                    for (req_v, res_item) in reqs.iter().zip(results.iter()) {
                        let req_kind = req_v
                            .as_object()
                            .and_then(|r| r.get("kind"))
                            .and_then(JsonValue::as_str)
                            .unwrap_or("");
                        let rio = res_item.as_object().expect("result item");
                        let status = rio
                            .get("status")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("unknown");
                        match status {
                            "ok" => {
                                batch_tags.push("ok".to_owned());
                                if let Some(data) = rio.get("data").and_then(JsonValue::as_object) {
                                    match req_kind {
                                        "query_extensions" => {
                                            resolved_order =
                                                extract_str_array(data.get("resolvedOrder"));
                                            canonical_mark_order =
                                                extract_str_array(data.get("canonicalMarkOrder"));
                                            diag_codes = data
                                                .get("diagnostics")
                                                .and_then(JsonValue::as_array)
                                                .map(|arr| {
                                                    arr.iter()
                                                        .filter_map(|d| {
                                                            d.as_object()
                                                                .and_then(|o| o.get("code"))
                                                                .and_then(JsonValue::as_str)
                                                                .map(str::to_owned)
                                                        })
                                                        .collect()
                                                })
                                                .unwrap_or_default();
                                            statuses_summary = data
                                                .get("statuses")
                                                .and_then(JsonValue::as_array)
                                                .map(|arr| {
                                                    arr.iter()
                                                        .filter_map(|s| {
                                                            let so = s.as_object()?;
                                                            let mut m = BTreeMap::new();
                                                            m.insert(
                                                                "id".to_owned(),
                                                                so.get("id")?.clone(),
                                                            );
                                                            m.insert(
                                                                "quarantined".to_owned(),
                                                                so.get("quarantined")?.clone(),
                                                            );
                                                            m.insert(
                                                                "state".to_owned(),
                                                                so.get("state")?.clone(),
                                                            );
                                                            Some(JsonValue::Object(m))
                                                        })
                                                        .collect()
                                                })
                                                .unwrap_or_default();
                                        }
                                        "query_ui_items" => {
                                            if let Some(items) =
                                                data.get("items").and_then(JsonValue::as_array)
                                            {
                                                ui_item_ids = items
                                                    .iter()
                                                    .filter_map(|i| {
                                                        i.as_object()?
                                                            .get("id")?
                                                            .as_str()
                                                            .map(str::to_owned)
                                                    })
                                                    .collect();
                                                ui_shortcut_hints = items
                                                    .iter()
                                                    .filter_map(|i| {
                                                        i.as_object()?
                                                            .get("shortcutHint")?
                                                            .as_str()
                                                            .map(str::to_owned)
                                                    })
                                                    .collect();
                                            }
                                        }
                                        "resolve_keymap" => {
                                            let m = data
                                                .get("commandId")
                                                .and_then(JsonValue::as_str)
                                                .unwrap_or("null")
                                                .to_owned();
                                            keymap_matches.push(m);
                                        }
                                        "export_document" => {
                                            if let Some(doc_str) =
                                                data.get("documentJson").and_then(JsonValue::as_str)
                                            {
                                                let (kinds, plain) = inspect_exported_doc(doc_str);
                                                exported_block_kinds = kinds;
                                                exported_plain_texts.push(plain);
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            "rejected" | "error" => {
                                let code = rio
                                    .get("error")
                                    .and_then(JsonValue::as_object)
                                    .and_then(|e| e.get("code"))
                                    .and_then(JsonValue::as_str)
                                    .unwrap_or("UNKNOWN");
                                batch_tags.push(format!("{status}:{code}"));
                            }
                            other => batch_tags.push(other.to_owned()),
                        }
                    }
                    step_statuses.push(batch_tags);
                }
                "check_reverse_registration_order" => {
                    let mut rev_create = create_val.as_object().expect("create obj").clone();
                    if let Some(JsonValue::Array(exts)) = rev_create.get_mut("extensions") {
                        exts.reverse();
                    }
                    let rev_raw = encode_canonical(&JsonValue::Object(rev_create));
                    let rev_ed = rt
                        .create_json(&rev_raw, make_services())
                        .expect("rev create");
                    let rev_h_u64 = parse_json(&rev_ed)
                        .as_object()
                        .and_then(|o| o.get("handle"))
                        .and_then(JsonValue::as_str)
                        .and_then(|s| s.parse::<u64>().ok())
                        .expect("rev handle");
                    let rev_h = HandleId::from_raw(rev_h_u64).unwrap();
                    let q_batch = "{\"batchId\":\"q-ord\",\"onError\":\"stop\",\"protocol\":\"1.0\",\"requests\":[{\"kind\":\"query_extensions\",\"payload\":{}}]}";
                    let fwd_q = query_ext_data(&rt, handle, q_batch);
                    let rev_q = query_ext_data(&rt, rev_h, q_batch);
                    let same = fwd_q.get("resolvedOrder") == rev_q.get("resolvedOrder")
                        && fwd_q.get("schemaFingerprint") == rev_q.get("schemaFingerprint")
                        && fwd_q.get("canonicalMarkOrder") == rev_q.get("canonicalMarkOrder");
                    reversed_matches_forward = Some(same);
                    let _ = rt.dispose(rev_h);
                }
                "roundtrip_without_extensions" => {
                    let exp_batch = "{\"batchId\":\"rt-exp1\",\"onError\":\"stop\",\"protocol\":\"1.0\",\"requests\":[{\"kind\":\"export_document\",\"payload\":{\"includeFingerprint\":false}}]}";
                    let exp1_data = query_ext_data(&rt, handle, exp_batch);
                    let saved_json = exp1_data
                        .get("documentJson")
                        .and_then(JsonValue::as_str)
                        .expect("doc json")
                        .to_owned();

                    // Load WITHOUT extensions (`preserveUnknownBlocks: true`)
                    let mut no_ext_cfg = BTreeMap::new();
                    no_ext_cfg.insert("protocol".to_owned(), JsonValue::String("1.0".to_owned()));
                    no_ext_cfg.insert("documentJson".to_owned(), JsonValue::String(saved_json));
                    no_ext_cfg.insert("preserveUnknownBlocks".to_owned(), JsonValue::Bool(true));
                    let no_ext_raw = encode_canonical(&JsonValue::Object(no_ext_cfg));
                    let no_ed = rt
                        .create_json(&no_ext_raw, HostServices::default())
                        .expect("create without ext");
                    let no_h = HandleId::from_raw(
                        parse_json(&no_ed)
                            .as_object()
                            .unwrap()
                            .get("handle")
                            .unwrap()
                            .as_str()
                            .unwrap()
                            .parse::<u64>()
                            .unwrap(),
                    )
                    .unwrap();
                    let q_no = query_ext_data(
                        &rt,
                        no_h,
                        "{\"batchId\":\"rt-q\",\"onError\":\"stop\",\"protocol\":\"1.0\",\"requests\":[{\"kind\":\"query_extensions\",\"payload\":{}}]}",
                    );
                    without_diag_codes = q_no
                        .get("diagnostics")
                        .and_then(JsonValue::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|d| {
                                    d.as_object()?.get("code")?.as_str().map(str::to_owned)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    // Deduplicate repeated EXT-019 entries in summary list while keeping order
                    let mut dedup = Vec::new();
                    for c in without_diag_codes {
                        if !dedup.contains(&c) {
                            dedup.push(c);
                        }
                    }
                    without_diag_codes = dedup;

                    let exp2_data = query_ext_data(
                        &rt,
                        no_h,
                        "{\"batchId\":\"rt-exp2\",\"onError\":\"stop\",\"protocol\":\"1.0\",\"requests\":[{\"kind\":\"export_document\",\"payload\":{\"includeFingerprint\":false}}]}",
                    );
                    let resaved_json = exp2_data
                        .get("documentJson")
                        .and_then(JsonValue::as_str)
                        .unwrap()
                        .to_owned();
                    let _ = rt.dispose(no_h);

                    // Reload WITH original extensions!
                    let mut reload_cfg = create_val.as_object().unwrap().clone();
                    reload_cfg.insert("documentJson".to_owned(), JsonValue::String(resaved_json));
                    let reload_raw = encode_canonical(&JsonValue::Object(reload_cfg));
                    let rel_ed = rt
                        .create_json(&reload_raw, make_services())
                        .expect("reload with ext");
                    let rel_h = HandleId::from_raw(
                        parse_json(&rel_ed)
                            .as_object()
                            .unwrap()
                            .get("handle")
                            .unwrap()
                            .as_str()
                            .unwrap()
                            .parse::<u64>()
                            .unwrap(),
                    )
                    .unwrap();
                    let exp3_data = query_ext_data(
                        &rt,
                        rel_h,
                        "{\"batchId\":\"rt-exp3\",\"onError\":\"stop\",\"protocol\":\"1.0\",\"requests\":[{\"kind\":\"export_document\",\"payload\":{\"includeFingerprint\":false}}]}",
                    );
                    let final_doc_str = exp3_data
                        .get("documentJson")
                        .and_then(JsonValue::as_str)
                        .unwrap();
                    reloaded_block_kinds = inspect_exported_doc(final_doc_str).0;
                    let _ = rt.dispose(rel_h);
                }
                other => panic!("{id}: unknown ext vector step op '{other}'"),
            }
        }
    }

    let _ = rt.dispose(handle);

    let mut actual = BTreeMap::new();
    if tamper {
        actual.insert(
            "resolvedOrder".to_owned(),
            JsonValue::Array(vec![JsonValue::String("tampered.invalid".to_owned())]),
        );
    } else {
        actual.insert("resolvedOrder".to_owned(), str_vec_to_json(&resolved_order));
    }
    actual.insert(
        "canonicalMarkOrder".to_owned(),
        str_vec_to_json(&canonical_mark_order),
    );
    actual.insert("diagnosticCodes".to_owned(), str_vec_to_json(&diag_codes));
    actual.insert("statuses".to_owned(), JsonValue::Array(statuses_summary));
    actual.insert(
        "stepStatuses".to_owned(),
        JsonValue::Array(
            step_statuses
                .iter()
                .map(|row| str_vec_to_json(row))
                .collect(),
        ),
    );
    actual.insert("uiItemIds".to_owned(), str_vec_to_json(&ui_item_ids));
    actual.insert(
        "uiShortcutHints".to_owned(),
        str_vec_to_json(&ui_shortcut_hints),
    );
    actual.insert("keymapMatches".to_owned(), str_vec_to_json(&keymap_matches));
    actual.insert(
        "exportedBlockKinds".to_owned(),
        str_vec_to_json(&exported_block_kinds),
    );
    actual.insert(
        "exportedPlainTexts".to_owned(),
        str_vec_to_json(&exported_plain_texts),
    );
    if let Some(rmf) = reversed_matches_forward {
        actual.insert("reversedMatchesForward".to_owned(), JsonValue::Bool(rmf));
    }
    if !without_diag_codes.is_empty() {
        actual.insert(
            "withoutDiagnosticCodes".to_owned(),
            str_vec_to_json(&without_diag_codes),
        );
    }
    if !reloaded_block_kinds.is_empty() {
        actual.insert(
            "reloadedBlockKinds".to_owned(),
            str_vec_to_json(&reloaded_block_kinds),
        );
    }

    let actual_val = JsonValue::Object(actual);
    if let Some(exp) = obj.get("expected").and_then(JsonValue::as_object) {
        let act_obj = actual_val.as_object().unwrap();
        for (k, exp_v) in exp {
            let got_v = act_obj
                .get(k)
                .unwrap_or_else(|| panic!("{id}: actual missing expected key '{k}'"));
            assert_eq!(got_v, exp_v, "{id}: mismatch on key '{k}'");
        }
    }

    encode_canonical(&actual_val)
}

fn query_ext_data(
    rt: &RavzRuntime,
    handle: HandleId,
    batch_json: &str,
) -> BTreeMap<String, JsonValue> {
    let raw = rt.call_json(handle, batch_json);
    let parsed = parse_json(&raw);
    parsed
        .as_object()
        .and_then(|o| o.get("results"))
        .and_then(JsonValue::as_array)
        .and_then(|a| a.first())
        .and_then(JsonValue::as_object)
        .and_then(|r| r.get("data"))
        .and_then(JsonValue::as_object)
        .cloned()
        .unwrap_or_default()
}

fn inspect_exported_doc(doc_json: &str) -> (Vec<String>, String) {
    let val = parse_json(doc_json);
    let mut kinds = Vec::new();
    let mut plain = String::new();
    if let Some(blocks) = val
        .as_object()
        .and_then(|o| o.get("blocks"))
        .and_then(JsonValue::as_array)
    {
        // Sort root blocks by position string for deterministic document order
        let mut sorted: Vec<&BTreeMap<String, JsonValue>> =
            blocks.iter().filter_map(JsonValue::as_object).collect();
        sorted.sort_by(|a, b| {
            let pa = a.get("position").and_then(JsonValue::as_str).unwrap_or("");
            let pb = b.get("position").and_then(JsonValue::as_str).unwrap_or("");
            pa.cmp(pb)
        });
        for blk in sorted {
            if let Some(t) = blk.get("type").and_then(JsonValue::as_str) {
                kinds.push(t.to_owned());
            }
            if let Some(segs) = blk.get("content").and_then(JsonValue::as_array) {
                for seg in segs {
                    if let Some(t) = seg
                        .as_object()
                        .and_then(|so| so.get("text"))
                        .and_then(JsonValue::as_str)
                    {
                        plain.push_str(t);
                    }
                }
            }
        }
    }
    (kinds, plain)
}

fn extract_str_array(val: Option<&JsonValue>) -> Vec<String> {
    val.and_then(JsonValue::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(JsonValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn str_vec_to_json(items: &[String]) -> JsonValue {
    JsonValue::Array(items.iter().cloned().map(JsonValue::String).collect())
}

fn parse_json(raw: &str) -> JsonValue {
    parse_json_bounded(raw, &CodecLimits::default()).expect("valid json")
}

fn encode_canonical(val: &JsonValue) -> String {
    let mut out = String::new();
    write_canonical_json(val, &mut out);
    out
}

fn write_canonical_json(val: &JsonValue, out: &mut String) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Int(i) => out.push_str(&i.to_string()),
        JsonValue::Float(f) => out.push_str(&f.to_string()),
        JsonValue::String(s) => {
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
        JsonValue::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical_json(item, out);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical_json(&JsonValue::String(k.clone()), out);
                out.push(':');
                write_canonical_json(v, out);
            }
            out.push('}');
        }
    }
}

fn walk_sorted_json(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !dir.exists() {
        return out;
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        if let Ok(entries) = fs::read_dir(&cur) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().and_then(|s| s.to_str()) == Some("json") {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    out
}
