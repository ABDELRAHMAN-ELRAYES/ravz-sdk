use std::fs;
use std::path::Path;

use ravz_doc::richtext::{InlineAttrValue, InlineAttrs, MarkKind};
use ravz_doc::{
    parse_json_bounded, BlockRegistry, BlockTypeId, CodecLimits, Document, IdGenerator, JsonValue,
    NewBlock, ParentId, PropertyMap, UnknownBlockPolicy,
};
use ravz_editor::plugins::parse_extension_manifest;
use ravz_editor::{
    Command, DeleteUnit, EditorConfig, EditorEngine, EditorMode, InputIntent, Selection,
    SelectionDirection, TextPosition,
};

use crate::clock::MockClock;
use crate::ids::DeterministicIdGenerator;

use super::{json_to_prop_val, load_json, parse_parent_field, parse_req_block_id};

pub(super) fn run_editor_tx_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let obj = root.as_object().expect("vector file must be object");
    let vectors = obj
        .get("vectors")
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    for vec_val in vectors {
        let v = vec_val.as_object().expect("vector entry");
        let id = v.get("id").and_then(JsonValue::as_str).unwrap_or("unnamed");
        let reg = BlockRegistry::with_builtins();
        let mut id_gen = DeterministicIdGenerator::new();
        let doc = Document::new(id_gen.next_document_id());
        let clock = MockClock::new(0);
        let mut engine =
            EditorEngine::new(doc, reg, id_gen, clock.clone(), EditorConfig::default()).unwrap();

        let steps = v
            .get("steps")
            .and_then(JsonValue::as_array)
            .expect("missing steps");

        for (step_idx, step_val) in steps.iter().enumerate() {
            let s = step_val.as_object().expect("step");
            if let Some(ms) = s.get("tickMs").and_then(JsonValue::as_i64) {
                clock.set(ms as u64);
            }
            let action = s.get("action").and_then(JsonValue::as_str).expect("action");
            let doc_before = engine.document().clone();
            let sel_before = engine.state().selection.clone();
            let rev_before = engine.state().revision;

            let res: Result<(), String> = match action {
                "insert_block" => {
                    let btype = s
                        .get("blockType")
                        .and_then(JsonValue::as_str)
                        .expect("blockType");
                    engine
                        .dispatch_command(Command::InsertBlockAfter {
                            block_type: BlockTypeId::new(btype).unwrap(),
                            properties: None,
                        })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "insert_text" => {
                    let text = s.get("text").and_then(JsonValue::as_str).expect("text");
                    engine
                        .dispatch_command(Command::InsertText {
                            text: text.to_owned(),
                        })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "set_cursor" => {
                    let bid = parse_req_block_id(s.get("block"));
                    let off = s.get("offset").and_then(JsonValue::as_i64).unwrap() as usize;
                    engine
                        .set_selection(Selection::Collapsed(TextPosition::new(bid, off)))
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "select_range" => {
                    let ab = parse_req_block_id(s.get("anchorBlock"));
                    let ao = s.get("anchorOffset").and_then(JsonValue::as_i64).unwrap() as usize;
                    let fb = parse_req_block_id(s.get("focusBlock"));
                    let fo = s.get("focusOffset").and_then(JsonValue::as_i64).unwrap() as usize;
                    engine
                        .set_selection(Selection::TextRange {
                            anchor: TextPosition::new(ab, ao),
                            focus: TextPosition::new(fb, fo),
                            direction: SelectionDirection::Forward,
                        })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "split" => engine
                    .dispatch_command(Command::SplitBlockAtSelection)
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "backspace" => engine
                    .dispatch_command(Command::DeleteBackward)
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "indent" => {
                    let bid = parse_req_block_id(s.get("block"));
                    engine
                        .dispatch_command(Command::IndentBlock { block_id: bid })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "toggle_mark" => {
                    let mark = match s.get("mark").and_then(JsonValue::as_str).unwrap() {
                        "bold" => MarkKind::Bold,
                        "italic" => MarkKind::Italic,
                        "underline" => MarkKind::Underline,
                        "strikethrough" => MarkKind::Strikethrough,
                        "code" => MarkKind::InlineCode,
                        other => panic!("unsupported mark {other}"),
                    };
                    engine
                        .dispatch_command(Command::ToggleMark { mark })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "undo" => engine.undo().map(|_| ()).map_err(|e| e.code().to_owned()),
                "redo" => engine.redo().map(|_| ()).map_err(|e| e.code().to_owned()),
                "set_mode" => {
                    let mode = match s.get("mode").and_then(JsonValue::as_str).unwrap() {
                        "readonly" => EditorMode::ReadOnly,
                        _ => EditorMode::Editable,
                    };
                    engine.set_mode(mode);
                    Ok(())
                }
                other => panic!("unknown editor action {other:?} in {id}"),
            };

            if let Some(exp_err) = s.get("expectError").and_then(JsonValue::as_str) {
                assert_eq!(res.unwrap_err(), exp_err, "vector {id} step {step_idx}");
                assert_eq!(engine.document(), &doc_before);
                assert_eq!(engine.state().selection, sel_before);
                assert_eq!(engine.state().revision, rev_before);
            } else {
                res.unwrap_or_else(|e| panic!("vector {id} step {step_idx} failed: {e}"));
                engine
                    .document()
                    .validate(&engine.state().registry)
                    .unwrap();
            }
        }

        if let Some(exp_blocks) = v.get("expectedBlocks").and_then(JsonValue::as_array) {
            let order = engine.document().traverse_preorder();
            assert_eq!(order.len(), exp_blocks.len(), "vector {id}: block count");
            for (idx, exp_val) in exp_blocks.iter().enumerate() {
                let eb = exp_val.as_object().unwrap();
                let bid = parse_req_block_id(eb.get("id"));
                assert_eq!(order[idx], bid, "vector {id}: block order at {idx}");
                let blk = engine.document().block(bid).unwrap();
                assert_eq!(
                    blk.block_type.as_str(),
                    eb.get("type").and_then(JsonValue::as_str).unwrap(),
                    "vector {id}: block type"
                );
                assert_eq!(
                    blk.parent_id,
                    parse_parent_field(eb.get("parent")),
                    "vector {id}: parent"
                );
                assert_eq!(
                    blk.content.to_plain_text(),
                    eb.get("text").and_then(JsonValue::as_str).unwrap(),
                    "vector {id}: text"
                );
            }
        }

        if let Some(exp_texts) = v.get("expectedPlainTexts").and_then(JsonValue::as_array) {
            for item in exp_texts {
                let o = item.as_object().unwrap();
                let bid = parse_req_block_id(o.get("id"));
                let txt = o.get("text").and_then(JsonValue::as_str).unwrap();
                assert_eq!(
                    engine
                        .document()
                        .block(bid)
                        .unwrap()
                        .content
                        .to_plain_text(),
                    txt,
                    "vector {id}: plain text for {bid}"
                );
            }
        }
    }

    vectors.len()
}

pub(super) fn run_ime_composition_vector_file(path: &Path) -> usize {
    let root = load_json(path);
    let obj = root.as_object().expect("vector file must be object");
    let vectors = obj
        .get("vectors")
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    for vec_val in vectors {
        let v = vec_val.as_object().expect("vector entry");
        let id = v.get("id").and_then(JsonValue::as_str).unwrap_or("unnamed");
        let reg = BlockRegistry::with_builtins();
        let mut id_gen = DeterministicIdGenerator::new();
        let doc = Document::new(id_gen.next_document_id());
        let clock = MockClock::new(0);
        let mut engine =
            EditorEngine::new(doc, reg, id_gen, clock.clone(), EditorConfig::default()).unwrap();

        let steps = v
            .get("steps")
            .and_then(JsonValue::as_array)
            .expect("missing steps");

        for (step_idx, step_val) in steps.iter().enumerate() {
            let s = step_val.as_object().expect("step");
            if let Some(ms) = s.get("tickMs").and_then(JsonValue::as_i64) {
                clock.set(ms as u64);
            }
            let intent_name = s.get("intent").and_then(JsonValue::as_str).expect("intent");
            let res: Result<(), String> = match intent_name {
                "insert_block_paragraph" => engine
                    .dispatch_command(Command::InsertBlockAfter {
                        block_type: BlockTypeId::from_static("core.paragraph"),
                        properties: None,
                    })
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "insert_text" => engine
                    .dispatch_intent(InputIntent::InsertText {
                        text: s
                            .get("text")
                            .and_then(JsonValue::as_str)
                            .unwrap()
                            .to_owned(),
                    })
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "start_composition" => {
                    let bid = parse_req_block_id(s.get("block"));
                    let u16_off =
                        s.get("utf16Offset").and_then(JsonValue::as_i64).unwrap() as usize;
                    engine
                        .dispatch_intent(InputIntent::StartComposition {
                            block_id: bid,
                            offset_utf16: u16_off,
                        })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "update_composition" => {
                    let text = s
                        .get("text")
                        .and_then(JsonValue::as_str)
                        .unwrap()
                        .to_owned();
                    let sel_u16 =
                        s.get("selectionUtf16").and_then(JsonValue::as_i64).unwrap() as usize;
                    engine
                        .dispatch_intent(InputIntent::UpdateComposition {
                            text,
                            selection_utf16: sel_u16,
                        })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "commit_composition" => engine
                    .dispatch_intent(InputIntent::CommitComposition {
                        final_text: s
                            .get("finalText")
                            .and_then(JsonValue::as_str)
                            .unwrap()
                            .to_owned(),
                    })
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "cancel_composition" => engine
                    .dispatch_intent(InputIntent::CancelComposition)
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "split_conflict" => engine
                    .dispatch_command(Command::SplitBlockAtSelection)
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "set_cursor_utf16" => {
                    let bid = parse_req_block_id(s.get("block"));
                    let u16_off =
                        s.get("utf16Offset").and_then(JsonValue::as_i64).unwrap() as usize;
                    let u8_off = engine
                        .document()
                        .block(bid)
                        .unwrap()
                        .content
                        .utf16_to_utf8(u16_off)
                        .unwrap();
                    engine
                        .set_selection(Selection::Collapsed(TextPosition::new(bid, u8_off)))
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "delete_backward_grapheme" => engine
                    .dispatch_intent(InputIntent::DeleteBackward {
                        unit: DeleteUnit::Grapheme,
                    })
                    .map(|_| ())
                    .map_err(|e| e.code().to_owned()),
                "replace_range_utf16" => {
                    let bid = parse_req_block_id(s.get("block"));
                    let s16 = s.get("startUtf16").and_then(JsonValue::as_i64).unwrap() as usize;
                    let e16 = s.get("endUtf16").and_then(JsonValue::as_i64).unwrap() as usize;
                    let text = s
                        .get("text")
                        .and_then(JsonValue::as_str)
                        .unwrap()
                        .to_owned();
                    engine
                        .dispatch_intent(InputIntent::ReplaceRange {
                            block_id: bid,
                            start_utf16: s16,
                            end_utf16: e16,
                            text,
                        })
                        .map(|_| ())
                        .map_err(|e| e.code().to_owned())
                }
                "undo" => engine.undo().map(|_| ()).map_err(|e| e.code().to_owned()),
                "redo" => engine.redo().map(|_| ()).map_err(|e| e.code().to_owned()),
                other => panic!("unknown ime intent {other:?} in {id}"),
            };

            if let Some(exp_err) = s.get("expectError").and_then(JsonValue::as_str) {
                assert_eq!(res.unwrap_err(), exp_err, "vector {id} step {step_idx}");
            } else {
                res.unwrap_or_else(|e| panic!("vector {id} step {step_idx} failed: {e}"));
            }
        }

        if let Some(exp_text) = v.get("expectedPlainText").and_then(JsonValue::as_str) {
            let first_id = engine.document().root_block_ids()[0];
            assert_eq!(
                engine
                    .document()
                    .block(first_id)
                    .unwrap()
                    .content
                    .to_plain_text(),
                exp_text,
                "vector {id}: final text"
            );
        }
        if let Some(exp_undos) = v.get("expectedUndoCount").and_then(JsonValue::as_i64) {
            assert_eq!(
                engine.state().history.undo_len(),
                exp_undos as usize,
                "vector {id}: undo count"
            );
        }
    }

    vectors.len()
}

pub(super) fn run_extensions_vector_file(path: &Path) -> usize {
    let raw = fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("failed reading {}: {e}", path.display()));
    let root = parse_json_bounded(&raw, &CodecLimits::default())
        .unwrap_or_else(|e| panic!("invalid JSON in {}: {e}", path.display()));
    let vectors = root
        .as_object()
        .and_then(|o| o.get("vectors"))
        .and_then(JsonValue::as_array)
        .expect("missing vectors array");

    for v in vectors {
        let vobj = v.as_object().expect("vector object");
        let id = vobj.get("id").and_then(JsonValue::as_str).unwrap();
        let outcome = vobj
            .get("expectedOutcome")
            .and_then(JsonValue::as_object)
            .expect("expectedOutcome");
        let exp_status = outcome.get("status").and_then(JsonValue::as_str).unwrap();

        if let Some(doc_val) = vobj.get("document") {
            let mut reg = BlockRegistry::with_builtins();
            let policy = match vobj.get("unknownBlockPolicy").and_then(JsonValue::as_str) {
                Some("preserve") => UnknownBlockPolicy::PreserveInert,
                _ => UnknownBlockPolicy::Reject,
            };
            reg.set_unknown_block_policy(policy);
            let doc_json = raw_json_reencode_slice(doc_val);
            let decoded = ravz_doc::decode_document(&doc_json, &reg)
                .unwrap_or_else(|e| panic!("vector {id} decode failed: {e}"));
            let exp_bt = outcome
                .get("preservedBlockType")
                .and_then(JsonValue::as_str)
                .unwrap();
            assert!(
                decoded
                    .traverse_preorder()
                    .iter()
                    .filter_map(|bid| decoded.block(*bid))
                    .any(|b| b.block_type.as_str() == exp_bt),
                "vector {id}: missing preserved block {exp_bt}"
            );
            continue;
        }

        let manifest_val = vobj.get("manifest").expect("manifest");
        let manifest_raw = raw_json_reencode_slice(manifest_val);
        let run_res: Result<EditorEngine<DeterministicIdGenerator, MockClock>, String> =
            (|| -> Result<_, String> {
                let manifest =
                    parse_extension_manifest(&manifest_raw).map_err(|e| e.code().to_owned())?;
                let reg = BlockRegistry::with_builtins();
                let mut ids = DeterministicIdGenerator::new();
                let mut doc = Document::with_generator(&mut ids);
                doc.insert_block(
                    ParentId::Root,
                    None,
                    NewBlock::paragraph(""),
                    &reg,
                    &mut ids,
                )
                .map_err(|e| e.code().to_owned())?;
                let mut engine = EditorEngine::new_with_manifest(
                    doc,
                    reg,
                    &manifest,
                    ids,
                    MockClock::new(1000),
                    EditorConfig::default(),
                )
                .map_err(|e| e.code().to_owned())?;

                if let Some(steps) = vobj.get("steps").and_then(JsonValue::as_array) {
                    for s in steps {
                        let sobj = s.as_object().unwrap();
                        let stype = sobj.get("type").and_then(JsonValue::as_str).unwrap();
                        match stype {
                            "InsertInlineNode" => {
                                let kind = sobj
                                    .get("kind")
                                    .and_then(JsonValue::as_str)
                                    .unwrap()
                                    .to_owned();
                                let mut attrs = InlineAttrs::new();
                                if let Some(aobj) = sobj.get("attrs").and_then(JsonValue::as_object)
                                {
                                    for (ak, av) in aobj {
                                        let iv = match *av {
                                            JsonValue::Bool(b) => InlineAttrValue::Bool(b),
                                            JsonValue::Int(n) => InlineAttrValue::Int(n),
                                            JsonValue::Float(f) => InlineAttrValue::Float(f),
                                            JsonValue::String(ref st) => {
                                                InlineAttrValue::String(st.clone())
                                            }
                                            _ => panic!("unsupported attr value"),
                                        };
                                        attrs.insert(ak.clone(), iv);
                                    }
                                }
                                engine
                                    .dispatch_command(Command::InsertInlineNode { kind, attrs })
                                    .map_err(|e| e.code().to_owned())?;
                            }
                            "Custom" => {
                                let name = sobj
                                    .get("name")
                                    .and_then(JsonValue::as_str)
                                    .unwrap()
                                    .to_owned();
                                let mut args = PropertyMap::new();
                                if let Some(aobj) = sobj.get("args").and_then(JsonValue::as_object)
                                {
                                    for (ak, av) in aobj {
                                        args.insert(ak.clone(), json_to_prop_val(av));
                                    }
                                }
                                engine
                                    .dispatch_command(Command::Custom { name, args })
                                    .map_err(|e| e.code().to_owned())?;
                            }
                            "Undo" => {
                                engine.undo().map_err(|e| e.code().to_owned())?;
                            }
                            "Redo" => {
                                engine.redo().map_err(|e| e.code().to_owned())?;
                            }
                            other => panic!("unknown extension vector step {other:?}"),
                        }
                    }
                }
                Ok(engine)
            })();

        if exp_status == "error" {
            let exp_code = outcome
                .get("errorCode")
                .and_then(JsonValue::as_str)
                .unwrap();
            let got = match run_res {
                Err(code) => code,
                Ok(_) => panic!("vector {id} expected error {exp_code} but succeeded"),
            };
            assert_eq!(got, exp_code, "vector {id} error code");
        } else {
            let eng = run_res.unwrap_or_else(|e| panic!("vector {id} unexpected err: {e}"));
            let exp_bt = outcome
                .get("expectedCustomBlockType")
                .and_then(JsonValue::as_str)
                .unwrap();
            let first_id = eng.document().root_block_ids()[0];
            let exp_u16 = outcome
                .get("expectedInlineUtf16Len")
                .and_then(JsonValue::as_i64)
                .unwrap() as usize;
            assert_eq!(
                eng.document().block(first_id).unwrap().content.len_utf16(),
                exp_u16,
                "vector {id} inline utf16Len"
            );
            assert!(
                eng.document()
                    .traverse_preorder()
                    .iter()
                    .filter_map(|bid| eng.document().block(*bid))
                    .any(|b| b.block_type.as_str() == exp_bt),
                "vector {id}: missing custom block {exp_bt}"
            );
        }
    }

    vectors.len()
}

fn raw_json_reencode_slice(v: &JsonValue) -> String {
    match v {
        JsonValue::Null => "null".to_owned(),
        JsonValue::Bool(b) => if *b { "true" } else { "false" }.to_owned(),
        JsonValue::Int(n) => n.to_string(),
        JsonValue::Float(f) => f.to_string(),
        JsonValue::String(s) => {
            let mut out = String::with_capacity(s.len() + 2);
            out.push('"');
            for ch in s.chars() {
                match ch {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 => {
                        out.push_str(&format!("\\u{:04x}", c as u32));
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        JsonValue::Array(arr) => {
            let items: Vec<String> = arr.iter().map(raw_json_reencode_slice).collect();
            format!("[{}]", items.join(","))
        }
        JsonValue::Object(map) => {
            let entries: Vec<String> = map
                .iter()
                .map(|(k, val)| {
                    format!(
                        "{}:{}",
                        raw_json_reencode_slice(&JsonValue::String(k.clone())),
                        raw_json_reencode_slice(val)
                    )
                })
                .collect();
            format!("{{{}}}", entries.join(","))
        }
    }
}
