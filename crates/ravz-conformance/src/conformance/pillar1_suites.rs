use std::path::Path;

use ravz_doc::richtext::{
    grapheme_boundaries, utf16_to_utf8_offset, utf8_to_utf16_offset, validate_safe_url,
    InlineSegment, Mark, MarkSet, RichText,
};
use ravz_doc::{
    decode_document_with_options, encode_document, BlockId, BlockRegistry, BlockTypeId,
    ChildConversionPolicy, CodecLimits, DeletePolicy, Document, DocumentId, JsonValue,
    MigrationPipeline, NewBlock, ParentId, PositionKey, SchemaMigrator,
};

use crate::ids::DeterministicIdGenerator;

use super::{
    json_to_prop_map, load_json, parse_opt_block_id, parse_parent_field, parse_req_block_id,
};

pub(super) fn run_rich_text_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let obj = root.as_object().expect("vector file must be object");
    let vectors = obj
        .get("vectors")
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    for vec_val in vectors {
        let v = vec_val.as_object().expect("vector entry object");
        let id = v.get("id").and_then(JsonValue::as_str).unwrap_or("unnamed");
        let kind = v.get("kind").and_then(JsonValue::as_str).expect("kind");

        match kind {
            "unicode_offsets" => {
                let text = v.get("text").and_then(JsonValue::as_str).expect("text");
                let expected_u8 = v
                    .get("expectedUtf8Len")
                    .and_then(JsonValue::as_i64)
                    .expect("expectedUtf8Len") as usize;
                let expected_u16 = v
                    .get("expectedUtf16Len")
                    .and_then(JsonValue::as_i64)
                    .expect("expectedUtf16Len") as usize;

                let rt = RichText::plain(text);
                assert_eq!(rt.len_utf8(), expected_u8, "vector {id}: utf8 len");
                assert_eq!(rt.len_utf16(), expected_u16, "vector {id}: utf16 len");

                if let Some(pairs) = v.get("offsetPairs").and_then(JsonValue::as_array) {
                    for pair in pairs {
                        let p = pair.as_object().expect("pair");
                        let u8_off =
                            p.get("utf8").and_then(JsonValue::as_i64).expect("utf8") as usize;
                        let u16_off =
                            p.get("utf16").and_then(JsonValue::as_i64).expect("utf16") as usize;
                        assert_eq!(
                            utf8_to_utf16_offset(text, u8_off).unwrap(),
                            u16_off,
                            "vector {id}: utf8->utf16"
                        );
                        assert_eq!(
                            utf16_to_utf8_offset(text, u16_off).unwrap(),
                            u8_off,
                            "vector {id}: utf16->utf8"
                        );
                    }
                }

                if let Some(bad_u16s) = v.get("invalidUtf16Offsets").and_then(JsonValue::as_array) {
                    for item in bad_u16s {
                        let bad = item.as_i64().expect("int") as usize;
                        let err = rt.utf16_to_utf8(bad).unwrap_err();
                        assert_eq!(
                            err.code(),
                            "TXT-INVALID-UTF16-OFFSET",
                            "vector {id}: bad utf16 {bad}"
                        );
                    }
                }

                if let Some(bad_u8s) = v.get("invalidUtf8Offsets").and_then(JsonValue::as_array) {
                    for item in bad_u8s {
                        let bad = item.as_i64().expect("int") as usize;
                        let err = rt.utf8_to_utf16(bad).unwrap_err();
                        assert_eq!(
                            err.code(),
                            "TXT-INVALID-UTF8-BOUNDARY",
                            "vector {id}: bad utf8 {bad}"
                        );
                    }
                }

                if let Some(g_bounds) = v.get("graphemeBoundaries").and_then(JsonValue::as_array) {
                    let expected: Vec<usize> = g_bounds
                        .iter()
                        .map(|n| n.as_i64().expect("int") as usize)
                        .collect();
                    assert_eq!(
                        grapheme_boundaries(text),
                        expected,
                        "vector {id}: grapheme boundaries"
                    );
                }
            }
            "url_safety" => {
                let url = v.get("url").and_then(JsonValue::as_str).expect("url");
                let valid = v.get("valid").and_then(JsonValue::as_bool).expect("valid");
                match (valid, validate_safe_url(url)) {
                    (true, Ok(normalized)) => {
                        if let Some(exp) = v.get("expectedNormalized").and_then(JsonValue::as_str) {
                            assert_eq!(normalized, exp, "vector {id}: normalized URL");
                        }
                    }
                    (false, Err(err)) => {
                        let exp_code = v
                            .get("expectedError")
                            .and_then(JsonValue::as_str)
                            .unwrap_or("TXT-UNSAFE-URL");
                        assert_eq!(err.code(), exp_code, "vector {id}: URL error code");
                    }
                    (true, Err(e)) => panic!("vector {id}: expected valid URL {url:?}, got {e}"),
                    (false, Ok(ok)) => {
                        panic!("vector {id}: expected unsafe URL {url:?}, got Ok({ok:?})")
                    }
                }
            }
            "normalization" => {
                let segs_arr = v
                    .get("inputSegments")
                    .and_then(JsonValue::as_array)
                    .expect("inputSegments");
                let mut segs = Vec::new();
                for s_val in segs_arr {
                    let s_obj = s_val.as_object().expect("seg obj");
                    let text = s_obj.get("text").and_then(JsonValue::as_str).expect("text");
                    let marks = match s_obj.get("marks").and_then(JsonValue::as_array) {
                        None => MarkSet::new(),
                        Some(m_arr) => {
                            let mut ms = Vec::new();
                            for m in m_arr {
                                match m.as_str().expect("mark name") {
                                    "bold" => ms.push(Mark::Bold),
                                    "italic" => ms.push(Mark::Italic),
                                    "underline" => ms.push(Mark::Underline),
                                    "strikethrough" => ms.push(Mark::Strikethrough),
                                    "code" => ms.push(Mark::InlineCode),
                                    other => panic!("unsupported vector shorthand mark {other}"),
                                }
                            }
                            MarkSet::from_marks(ms).unwrap()
                        }
                    };
                    segs.push(InlineSegment::Text {
                        text: text.to_owned(),
                        marks,
                    });
                }
                let rt = RichText::from_segments(segs).unwrap();
                assert!(rt.is_normalized(), "vector {id}: normalized");
                let expected_count = v
                    .get("expectedSegmentCount")
                    .and_then(JsonValue::as_i64)
                    .expect("expectedSegmentCount") as usize;
                let expected_plain = v
                    .get("expectedPlainText")
                    .and_then(JsonValue::as_str)
                    .expect("expectedPlainText");
                assert_eq!(rt.segments().len(), expected_count, "vector {id}: count");
                assert_eq!(rt.to_plain_text(), expected_plain, "vector {id}: plain");
            }
            other => panic!("unknown rich-text vector kind {other:?} in {id}"),
        }
    }

    vectors.len()
}

pub(super) fn run_ordering_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let obj = root.as_object().expect("vector file must be object");
    let vectors = obj
        .get("vectors")
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    for vec_val in vectors {
        let v = vec_val.as_object().expect("vector entry");
        let id = v.get("id").and_then(JsonValue::as_str).unwrap_or("unnamed");
        let kind = v.get("kind").and_then(JsonValue::as_str).expect("kind");

        match kind {
            "validate_key" => {
                let key = v.get("key").and_then(JsonValue::as_str).expect("key");
                let valid = v.get("valid").and_then(JsonValue::as_bool).expect("valid");
                match (valid, PositionKey::new(key)) {
                    (true, Ok(_)) => {}
                    (false, Err(e)) => assert_eq!(e.code(), "ORD-INVALID-KEY", "vector {id}"),
                    (exp, res) => {
                        panic!("vector {id}: key={key:?} expected valid={exp}, got {res:?}")
                    }
                }
            }
            "between" => {
                let left = match v.get("left") {
                    None | Some(JsonValue::Null) => None,
                    Some(JsonValue::String(s)) => Some(PositionKey::new(s.clone()).unwrap()),
                    _ => panic!("invalid left"),
                };
                let right = match v.get("right") {
                    None | Some(JsonValue::Null) => None,
                    Some(JsonValue::String(s)) => Some(PositionKey::new(s.clone()).unwrap()),
                    _ => panic!("invalid right"),
                };
                let got = PositionKey::between(left.as_ref(), right.as_ref());
                let rebalance_expected = v
                    .get("rebalanceRequired")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false);
                if rebalance_expected {
                    assert!(got.is_none(), "vector {id}: expected None (rebalance)");
                } else {
                    let actual = got.unwrap_or_else(|| panic!("vector {id}: expected Some key"));
                    if let Some(l) = &left {
                        assert!(l < &actual, "vector {id}: left < actual");
                    }
                    if let Some(r) = &right {
                        assert!(&actual < r, "vector {id}: actual < right");
                    }
                    if let Some(exp_exact) = v.get("expected").and_then(JsonValue::as_str) {
                        assert_eq!(actual.as_str(), exp_exact, "vector {id}: exact key");
                    }
                }
            }
            "tie_break" => {
                let key_a =
                    PositionKey::new(v.get("keyA").and_then(JsonValue::as_str).unwrap()).unwrap();
                let id_a = BlockId::new(v.get("idA").and_then(JsonValue::as_i64).unwrap() as u128)
                    .unwrap();
                let key_b =
                    PositionKey::new(v.get("keyB").and_then(JsonValue::as_str).unwrap()).unwrap();
                let id_b = BlockId::new(v.get("idB").and_then(JsonValue::as_i64).unwrap() as u128)
                    .unwrap();
                let ord = key_a.cmp_with_tiebreak(id_a, &key_b, id_b);
                let exp = v.get("expectedOrder").and_then(JsonValue::as_str).unwrap();
                let actual_str = match ord {
                    std::cmp::Ordering::Less => "less",
                    std::cmp::Ordering::Equal => "equal",
                    std::cmp::Ordering::Greater => "greater",
                };
                assert_eq!(actual_str, exp, "vector {id}: tie_break");
            }
            "prepend_stress" => {
                let count = v.get("count").and_then(JsonValue::as_i64).unwrap() as usize;
                let reg = BlockRegistry::with_builtins();
                let mut gen = DeterministicIdGenerator::new();
                let mut doc = Document::with_generator(&mut gen);
                let mut expected_ids = Vec::with_capacity(count);
                for n in 0..count {
                    let bid = doc
                        .insert_block(
                            ParentId::Root,
                            None,
                            NewBlock::paragraph(format!("p{n}")),
                            &reg,
                            &mut gen,
                        )
                        .unwrap();
                    expected_ids.insert(0, bid);
                }
                assert_eq!(doc.root_block_ids(), expected_ids.as_slice(), "vector {id}");
                doc.validate(&reg).unwrap();
            }
            other => panic!("unknown ordering vector kind {other:?}"),
        }
    }

    vectors.len()
}

pub(super) fn run_document_ops_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let obj = root.as_object().expect("vector file must be object");
    let vectors = obj
        .get("vectors")
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    let reg = BlockRegistry::with_builtins();

    for vec_val in vectors {
        let v = vec_val.as_object().expect("vector entry");
        let id = v.get("id").and_then(JsonValue::as_str).unwrap_or("unnamed");
        let mut gen = DeterministicIdGenerator::new();
        let mut doc = Document::new(DocumentId::MIN);

        let steps = v
            .get("steps")
            .and_then(JsonValue::as_array)
            .expect("missing steps");

        for (step_idx, step_val) in steps.iter().enumerate() {
            let s = step_val.as_object().expect("step obj");
            let op = s.get("op").and_then(JsonValue::as_str).expect("op");
            let before = doc.clone();

            let res: Result<(), String> = match op {
                "insert" => {
                    let parent = parse_parent_field(s.get("parent"));
                    let after = parse_opt_block_id(s.get("after"));
                    let btype = s
                        .get("blockType")
                        .and_then(JsonValue::as_str)
                        .unwrap_or("core.paragraph");
                    let text = s.get("text").and_then(JsonValue::as_str).unwrap_or("");
                    let explicit_id = parse_opt_block_id(s.get("blockId"));
                    let props = s.get("properties").map(json_to_prop_map);
                    let content =
                        if btype == "core.divider" || btype == "core.image" || btype == "core.file"
                        {
                            if text.is_empty() {
                                RichText::empty()
                            } else {
                                RichText::plain(text)
                            }
                        } else {
                            RichText::plain(text)
                        };
                    doc.insert_block(
                        parent,
                        after,
                        NewBlock {
                            id: explicit_id,
                            block_type: BlockTypeId::new(btype).unwrap(),
                            content,
                            properties: props,
                        },
                        &reg,
                        &mut gen,
                    )
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned())
                }
                "move" => {
                    let bid = parse_req_block_id(s.get("blockId"));
                    let new_parent = parse_parent_field(s.get("newParent"));
                    let after = parse_opt_block_id(s.get("after"));
                    doc.move_block(bid, new_parent, after, &reg)
                        .map_err(|e| e.code().to_owned())
                }
                "remove" => {
                    let bid = parse_req_block_id(s.get("blockId"));
                    let policy = match s.get("policy").and_then(JsonValue::as_str) {
                        Some("reparent") => DeletePolicy::ReparentChildren,
                        _ => DeletePolicy::Cascade,
                    };
                    doc.remove_block(bid, policy, &reg)
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "split" => {
                    let bid = parse_req_block_id(s.get("blockId"));
                    let offset = s.get("byteOffset").and_then(JsonValue::as_i64).unwrap() as usize;
                    let new_id = parse_opt_block_id(s.get("newBlockId"));
                    doc.split_block(bid, offset, new_id, None, &reg, &mut gen)
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "merge" => {
                    let target = parse_req_block_id(s.get("targetId"));
                    let source = parse_req_block_id(s.get("sourceId"));
                    doc.merge_blocks(target, source, &reg)
                        .map_err(|e| e.code().to_owned())
                }
                "change_type" => {
                    let bid = parse_req_block_id(s.get("blockId"));
                    let new_type = BlockTypeId::new(
                        s.get("newType").and_then(JsonValue::as_str).expect("type"),
                    )
                    .unwrap();
                    let props = s.get("properties").map(json_to_prop_map);
                    let policy = match s.get("childPolicy").and_then(JsonValue::as_str) {
                        Some("lift") => ChildConversionPolicy::LiftToParent,
                        Some("cascade") => ChildConversionPolicy::CascadeDelete,
                        _ => ChildConversionPolicy::RejectIfDisallowed,
                    };
                    doc.change_block_type(bid, new_type, props, policy, &reg)
                        .map_err(|e| e.code().to_owned())
                }
                "update_properties" => {
                    let bid = parse_req_block_id(s.get("blockId"));
                    let patch = json_to_prop_map(s.get("patch").expect("patch"));
                    doc.update_properties(bid, patch, &reg)
                        .map_err(|e| e.code().to_owned())
                }
                other => panic!("unknown op {other:?} in {id}"),
            };

            if let Some(exp_err) = s.get("expectError").and_then(JsonValue::as_str) {
                let actual_err = res.unwrap_err();
                assert_eq!(actual_err, exp_err, "vector {id} step {step_idx}");
                assert_eq!(
                    doc, before,
                    "vector {id} step {step_idx}: state mutated on error"
                );
            } else {
                res.unwrap_or_else(|e| {
                    panic!("vector {id} step {step_idx} unexpectedly failed: {e}")
                });
                doc.validate(&reg).unwrap();
            }
        }

        if let Some(exp_order) = v.get("expectedPreorder").and_then(JsonValue::as_array) {
            let expected: Vec<BlockId> = exp_order
                .iter()
                .map(|x| parse_req_block_id(Some(x)))
                .collect();
            assert_eq!(doc.traverse_preorder(), expected, "vector {id}: preorder");
        }
    }

    vectors.len()
}

#[derive(Debug)]
struct TestV0ToV1Migrator;

impl SchemaMigrator for TestV0ToV1Migrator {
    fn source_version(&self) -> u32 {
        1
    }
    fn migrate(&self, envelope: JsonValue) -> Result<JsonValue, ravz_doc::DocumentError> {
        Ok(envelope)
    }
}

pub(super) fn run_serialization_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let obj = root.as_object().expect("vector file must be object");
    let vectors = obj
        .get("vectors")
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    let reg = BlockRegistry::with_builtins();
    let mut migrations = MigrationPipeline::new();
    migrations.register(Box::new(TestV0ToV1Migrator));

    for vec_val in vectors {
        let v = vec_val.as_object().expect("vector entry");
        let id = v.get("id").and_then(JsonValue::as_str).unwrap_or("unnamed");

        let mut limits = CodecLimits::default();
        if let Some(lim_obj) = v.get("limits").and_then(JsonValue::as_object) {
            if let Some(n) = lim_obj.get("maxPayloadBytes").and_then(JsonValue::as_i64) {
                limits.max_payload_bytes = n as usize;
            }
            if let Some(n) = lim_obj.get("maxBlocks").and_then(JsonValue::as_i64) {
                limits.max_blocks = n as usize;
            }
            if let Some(n) = lim_obj.get("maxJsonDepth").and_then(JsonValue::as_i64) {
                limits.max_json_depth = n as usize;
            }
            if let Some(n) = lim_obj.get("maxBlockTextBytes").and_then(JsonValue::as_i64) {
                limits.max_block_text_bytes = n as usize;
            }
        }

        let payload = if let Some(raw_str) = v.get("rawJson").and_then(JsonValue::as_str) {
            raw_str.to_owned()
        } else if let Some(repeat_nest) = v.get("deepArrayNesting").and_then(JsonValue::as_i64) {
            let depth = repeat_nest as usize;
            format!("{}{}", "[".repeat(depth), "]".repeat(depth))
        } else {
            panic!("vector {id} missing rawJson or deepArrayNesting");
        };

        match (
            v.get("expectError").and_then(JsonValue::as_str),
            decode_document_with_options(&payload, &reg, &limits, &migrations),
        ) {
            (Some(exp_code), Err(actual_err)) => {
                assert_eq!(actual_err.code(), exp_code, "vector {id}: error code");
            }
            (Some(exp_code), Ok(_)) => {
                panic!("vector {id}: expected error {exp_code}, but decode succeeded");
            }
            (None, Ok(doc)) => {
                doc.validate(&reg).unwrap();
                let encoded_1 = encode_document(&doc).unwrap();
                let round_tripped =
                    decode_document_with_options(&encoded_1, &reg, &limits, &migrations).unwrap();
                let encoded_2 = encode_document(&round_tripped).unwrap();
                assert_eq!(encoded_1, encoded_2, "vector {id}: deterministic output");
                assert_eq!(doc, round_tripped, "vector {id}: lossless round-trip");
            }
            (None, Err(e)) => {
                panic!("vector {id}: expected valid round-trip, got error {e}");
            }
        }
    }

    vectors.len()
}
