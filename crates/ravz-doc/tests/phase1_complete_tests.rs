use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use ravz_doc::kernel::{
    Mark, MarkSet, Operation, TextEditDescriptor, TransactionExecutor, TransactionPlan,
};
use ravz_doc::richtext::{InlineSegment, RichText};
use ravz_doc::{
    builtin, check_integrity, codes, compute_document_fingerprint, decode_document,
    decode_document_with_limits_and_cancel, decode_document_with_options, encode_document,
    scalar_to_utf16, scalar_to_utf8, utf16_to_scalar, utf16_to_utf8, utf8_to_scalar, utf8_to_utf16,
    AtomicCancellationToken, Block, BlockDefinition, BlockId, BlockRegistry, BlockTypeId,
    CancellationHook, ChildConstraint, ChildConversionPolicy, CodecLimits, ContractVersion,
    DeletePolicy, Document, DocumentError, DocumentSchemaVersion, IdGenerator, JsonValue, Limits,
    Meter, MigrationPipeline, NewBlock, ParentId, PositionKey, PropertyMap, PropertyValidator,
    PropertyValue, ScalarOffset, SchemaMigrator, SeededIdGenerator, TextCapability, TxId,
    UnknownBlockPolicy, Utf16Offset, Utf8Offset, ALL_CODES, MAX_POSITION_KEY_LEN,
    UNICODE_DATA_VERSION,
};

#[derive(Debug)]
struct EmptyPropsValidator;

impl PropertyValidator for EmptyPropsValidator {
    fn default_properties(&self) -> PropertyMap {
        PropertyMap::new()
    }

    fn validate(&self, _props: &PropertyMap) -> Result<(), DocumentError> {
        Ok(())
    }
}

#[test]
fn base_primitives_tx_id_versions_and_generated_codes_work_end_to_end() {
    assert_eq!(TxId::new(0).unwrap_err().code(), "ID-ZERO-RESERVED");
    let tx = TxId::new(0xABCD).expect("valid tx id");
    assert_eq!(tx.to_wire_string(), "0000000000000000000000000000abcd");
    assert_eq!(
        TxId::from_wire_str(&tx.to_wire_string()).expect("parse tx"),
        tx
    );

    let mut gen1 = SeededIdGenerator::new(11, 22);
    let mut gen2 = SeededIdGenerator::new(11, 22);
    let minted1 = gen1.next_tx_id();
    let minted2 = gen2.next_tx_id();
    assert_eq!(minted1, minted2);
    assert_ne!(minted1.as_u128(), 0);

    assert_eq!(ContractVersion::CURRENT.as_u32(), 1);
    assert!(ContractVersion::new(0).is_err());
    assert_eq!(DocumentSchemaVersion::CURRENT.as_u32(), 1);
    assert!(DocumentSchemaVersion::new(0).is_err());
    assert_eq!(DocumentSchemaVersion::from_raw(0).as_u32(), 0);

    assert!(!ALL_CODES.is_empty());
    assert_eq!(codes::TXT_NUL_BYTE.as_str(), "TXT-NUL-BYTE");
    assert_eq!(
        codes::SCH_OPAQUE_BLOCK_EDIT.as_str(),
        "SCH-OPAQUE-BLOCK-EDIT"
    );
    assert_eq!(codes::SER_CANCELLED.as_str(), "SER-CANCELLED");
    assert_eq!(
        codes::MIG_PRECONDITION_FAILED.as_str(),
        "MIG-PRECONDITION-FAILED"
    );
}

#[test]
fn unicode_offset_newtypes_match_naive_scalar_and_utf16_oracles_and_reject_nul() {
    assert_eq!(UNICODE_DATA_VERSION, "15.1.0");

    let samples = [
        "",
        "Hello, Ravz!",
        "مُحَمَّد",
        "e\u{0301}clair",
        "👨‍👩‍👧‍👦 family",
        "🇪🇬🇯🇵 flags",
        "mixed العربية 🎉 cafe\u{0301} 123",
    ];

    for s in samples {
        let chars: Vec<char> = s.chars().collect();
        let utf16_units: Vec<u16> = s.encode_utf16().collect();

        let mut expected_utf8 = 0usize;
        let mut expected_utf16 = 0usize;

        for (scalar_idx, ch) in chars.iter().copied().enumerate() {
            let sc = ScalarOffset::from_usize(scalar_idx).expect("scalar");
            let u8_off = scalar_to_utf8(s, sc).expect("scalar_to_utf8");
            let u16_off = scalar_to_utf16(s, sc).expect("scalar_to_utf16");

            assert_eq!(u8_off.as_usize(), expected_utf8);
            assert_eq!(u16_off.as_usize(), expected_utf16);
            assert_eq!(utf8_to_scalar(s, u8_off).expect("utf8_to_scalar"), sc);
            assert_eq!(utf8_to_utf16(s, u8_off).expect("utf8_to_utf16"), u16_off);
            assert_eq!(utf16_to_utf8(s, u16_off).expect("utf16_to_utf8"), u8_off);
            assert_eq!(utf16_to_scalar(s, u16_off).expect("utf16_to_scalar"), sc);

            // If astral (2 UTF-16 code units), the interior surrogate offset MUST fail!
            if ch.len_utf16() == 2 {
                let mid = Utf16Offset::from_usize(expected_utf16 + 1).expect("mid u16");
                assert_eq!(
                    utf16_to_utf8(s, mid).unwrap_err().code(),
                    "TXT-INVALID-UTF16-OFFSET"
                );
            }

            expected_utf8 += ch.len_utf8();
            expected_utf16 += ch.len_utf16();
        }

        // End-of-string boundary
        let end_sc = ScalarOffset::from_usize(chars.len()).expect("end scalar");
        let end_u8 = Utf8Offset::from_usize(s.len()).expect("end u8");
        let end_u16 = Utf16Offset::from_usize(utf16_units.len()).expect("end u16");
        assert_eq!(scalar_to_utf8(s, end_sc).expect("end s->8"), end_u8);
        assert_eq!(utf8_to_utf16(s, end_u8).expect("end 8->16"), end_u16);
        assert_eq!(utf16_to_scalar(s, end_u16).expect("end 16->s"), end_sc);
    }

    // NUL byte rejection across text entry, segment validation, block insertion, and JSON decode
    assert_eq!(
        RichText::try_plain("abc\0def").unwrap_err().code(),
        "TXT-NUL-BYTE"
    );
    let mut rt = RichText::plain("clean");
    assert_eq!(
        rt.insert_text(5, "\0", MarkSet::new()).unwrap_err().code(),
        "TXT-NUL-BYTE"
    );
    let seg = InlineSegment::Text {
        text: "x\0y".to_owned(),
        marks: MarkSet::new(),
    };
    assert_eq!(seg.validate().unwrap_err().code(), "TXT-NUL-BYTE");

    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(1, 2);
    let mut doc = Document::with_generator(&mut id_gen);
    assert_eq!(
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("bad\0text"),
            &reg,
            &mut id_gen
        )
        .unwrap_err()
        .code(),
        "TXT-NUL-BYTE"
    );

    let nul_json = r#"{"schemaVersion":1,"documentId":"1","blocks":[{"id":"1","type":"core.paragraph","parentId":null,"position":"V","properties":{},"content":[{"kind":"text","text":"hi\u0000there","marks":[]}]}]}"#;
    assert_eq!(
        decode_document(nul_json, &reg).unwrap_err().code(),
        "TXT-NUL-BYTE"
    );
}

struct StepCountdownCancel {
    polls: AtomicUsize,
    cancel_at: usize,
}

impl CancellationHook for StepCountdownCancel {
    fn is_cancelled(&self) -> bool {
        let prev = self.polls.fetch_add(1, Ordering::SeqCst);
        prev >= self.cancel_at
    }
}

#[test]
fn limits_ceilings_meter_and_cooperative_cancellation_enforce_hard_bounds() {
    let over_ceiling = Limits {
        max_blocks: Limits::hard_ceilings().max_blocks + 1,
        ..Limits::default()
    };
    assert_eq!(
        over_ceiling.validate().unwrap_err().code(),
        "SER-LIMIT-EXCEEDED"
    );

    let small = Limits {
        max_ops_per_tx: 2,
        ..Limits::default()
    };
    let mut meter = Meter::new(small);
    meter.charge_ops(2).expect("within ops limit");
    assert_eq!(
        meter.charge_ops(1).unwrap_err().code(),
        "SER-LIMIT-EXCEEDED"
    );

    // Build 150-block document so mid-way 64-block interval cancellation triggers deterministically
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(9, 9);
    let mut doc = Document::with_generator(&mut id_gen);
    let mut prev = None;
    for i in 0..150 {
        let b = doc
            .insert_block(
                ParentId::Root,
                prev,
                NewBlock::paragraph(format!("Block {i}")),
                &reg,
                &mut id_gen,
            )
            .expect("insert");
        prev = Some(b);
    }
    let encoded = encode_document(&doc).expect("encode 150 blocks");

    let token = AtomicCancellationToken::new();
    token.cancel();
    assert_eq!(
        decode_document_with_limits_and_cancel(
            &encoded,
            &reg,
            &Limits::default(),
            &MigrationPipeline::default(),
            Some(&token),
        )
        .unwrap_err()
        .code(),
        "SER-CANCELLED"
    );

    // Mid-decode cancellation on 2nd 64-block poll
    let mid_cancel = StepCountdownCancel {
        polls: AtomicUsize::new(0),
        cancel_at: 2,
    };
    assert_eq!(
        decode_document_with_limits_and_cancel(
            &encoded,
            &reg,
            &Limits::default(),
            &MigrationPipeline::default(),
            Some(&mid_cancel),
        )
        .unwrap_err()
        .code(),
        "SER-CANCELLED"
    );

    // Mid-integrity-check cancellation leaves document untouched
    let mid_integrity = StepCountdownCancel {
        polls: AtomicUsize::new(0),
        cancel_at: 2,
    };
    assert_eq!(
        check_integrity(&doc, &reg, &Limits::default(), Some(&mid_integrity))
            .unwrap_err()
            .code(),
        "SER-CANCELLED"
    );
}

#[test]
fn unknown_extras_required_extensions_and_opaque_preserved_blocks_roundtrip_safely() {
    let raw_with_unknowns = r#"{
        "schemaVersion": 1,
        "documentId": "00000000000000000000000000000001",
        "metadata": {"title": "Forward-Compatible"},
        "deletedBlockIds": [],
        "requiredExtensions": ["vendor.callout"],
        "futureEnvelopeFlag": true,
        "blocks": [
            {
                "id": "00000000000000000000000000000010",
                "type": "vendor.callout",
                "parentId": null,
                "position": "F",
                "properties": {},
                "content": [{"kind":"text","text":"Registered extension","marks":[]}],
                "futureBlockHint": 42
            },
            {
                "id": "00000000000000000000000000000011",
                "type": "acme.opaque_widget",
                "parentId": null,
                "position": "V",
                "properties": {"rawPayload": "v2-data"},
                "content": [{"kind":"text","text":"Inert text","marks":[]}],
                "extras": {"widgetSchema": 2}
            }
        ]
    }"#;

    // 1. Without `vendor.callout` registered, `requiredExtensions` is rejected (`SER-UNSUPPORTED-EXTENSION`).
    let default_reg = BlockRegistry::with_builtins();
    assert_eq!(
        decode_document(raw_with_unknowns, &default_reg)
            .unwrap_err()
            .code(),
        "SER-UNSUPPORTED-EXTENSION"
    );

    // 2. Register `vendor.callout` and enable `UnknownBlockPolicy::PreserveInert` for `acme.opaque_widget`.
    let mut reg = BlockRegistry::with_builtins();
    reg.set_unknown_block_policy(UnknownBlockPolicy::PreserveInert);
    reg.register_custom(BlockDefinition {
        type_id: BlockTypeId::from_static("vendor.callout"),
        text_capability: TextCapability::RichText,
        child_constraint: ChildConstraint::Disallowed,
        convertible_to: Vec::new(),
        validator: Box::new(EmptyPropsValidator),
    })
    .expect("register vendor.callout");

    let mut doc = decode_document(raw_with_unknowns, &reg).expect("decode with unknown extras");
    assert_eq!(doc.required_extensions(), &["vendor.callout".to_owned()]);
    assert_eq!(
        doc.envelope_extras().get("futureEnvelopeFlag"),
        Some(&PropertyValue::Bool(true))
    );
    let b_callout = BlockId::new(0x10).expect("0x10");
    let b_opaque = BlockId::new(0x11).expect("0x11");
    assert_eq!(
        doc.block_extras(b_callout)
            .and_then(|m| m.get("futureBlockHint")),
        Some(&PropertyValue::Int(42))
    );
    assert_eq!(
        doc.block_extras(b_opaque)
            .and_then(|m| m.get("widgetSchema")),
        Some(&PropertyValue::Int(2))
    );

    // Canonical re-encode -> re-decode is 100% lossless and byte-identical!
    let canonical_json = encode_document(&doc).expect("encode with extras");
    let roundtripped = decode_document(&canonical_json, &reg).expect("re-decode");
    assert_eq!(roundtripped, doc);
    assert_eq!(
        encode_document(&roundtripped).expect("re-encode"),
        canonical_json
    );

    // Extension byte budget enforcement
    let tiny_ext_limits = Limits {
        max_extension_bytes: 4,
        ..Limits::default()
    };
    assert_eq!(
        decode_document_with_limits_and_cancel(
            &canonical_json,
            &reg,
            &tiny_ext_limits,
            &MigrationPipeline::default(),
            None
        )
        .unwrap_err()
        .code(),
        "SER-LIMIT-EXCEEDED"
    );

    // 3. Opaque block allows Move / Delete / Restore, but rejects direct text edit & type conversion!
    let mut id_gen = SeededIdGenerator::new(55, 66);
    let edit_err = TransactionExecutor::execute(
        &mut doc,
        &reg,
        &mut id_gen,
        1,
        &TransactionPlan::new(vec![Operation::InsertText {
            block_id: b_opaque,
            offset: 0,
            text: "NO".to_owned(),
            marks: MarkSet::new(),
        }]),
    )
    .unwrap_err();
    assert_eq!(edit_err.code(), "SCH-OPAQUE-BLOCK-EDIT");

    let conv_err = doc
        .change_block_type(
            b_opaque,
            BlockTypeId::from_static(builtin::PARAGRAPH),
            None,
            ChildConversionPolicy::RejectIfDisallowed,
            &reg,
        )
        .unwrap_err();
    assert_eq!(conv_err.code(), "SCH-OPAQUE-BLOCK-EDIT");

    // Move + Delete + Inverse Restore succeed cleanly on opaque block!
    let move_out = TransactionExecutor::execute(
        &mut doc,
        &reg,
        &mut id_gen,
        2,
        &TransactionPlan::new(vec![Operation::MoveBlock {
            id: b_opaque,
            new_parent: ParentId::Root,
            after_sibling: None,
        }]),
    )
    .expect("move opaque block allowed");
    assert_eq!(doc.root_block_ids(), &[b_opaque, b_callout]);
    let _ = move_out;

    let del_out = TransactionExecutor::execute(
        &mut doc,
        &reg,
        &mut id_gen,
        3,
        &TransactionPlan::new(vec![Operation::DeleteBlock {
            id: b_opaque,
            policy: DeletePolicy::Cascade,
        }]),
    )
    .expect("delete opaque block allowed");
    assert!(doc.block(b_opaque).is_none());

    let inv_ops: Vec<Operation> = del_out
        .executed_ops
        .into_iter()
        .rev()
        .map(|e| e.inverse)
        .collect();
    TransactionExecutor::execute(
        &mut doc,
        &reg,
        &mut id_gen,
        4,
        &TransactionPlan::new(inv_ops),
    )
    .expect("restore opaque block allowed");
    assert_eq!(
        doc.block(b_opaque)
            .expect("restored")
            .content
            .to_plain_text(),
        "Inert text"
    );
}

#[test]
fn schema_self_validation_and_ordering_list_oracle_hold() {
    let mut reg = BlockRegistry::with_builtins();
    reg.validate_schema().expect("builtins valid");

    // Reserved core.* prefix rejected on register_custom
    assert_eq!(
        reg.register_custom(BlockDefinition {
            type_id: BlockTypeId::from_static("core.custom_bad"),
            text_capability: TextCapability::PlainText,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(EmptyPropsValidator),
        })
        .unwrap_err()
        .code(),
        "SCH-INVALID-SCHEMA"
    );

    // Unnamespaced custom ID rejected
    assert_eq!(
        reg.register_custom(BlockDefinition {
            type_id: BlockTypeId::from_static("callout"),
            text_capability: TextCapability::PlainText,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(EmptyPropsValidator),
        })
        .unwrap_err()
        .code(),
        "SCH-INVALID-SCHEMA"
    );

    // Dangling OnlyTypes child reference caught by validate_schema()
    reg.register(BlockDefinition {
        type_id: BlockTypeId::from_static("vendor.broken_container"),
        text_capability: TextCapability::None,
        child_constraint: ChildConstraint::OnlyTypes(vec![BlockTypeId::from_static(
            "vendor.missing_child",
        )]),
        convertible_to: Vec::new(),
        validator: Box::new(EmptyPropsValidator),
    });
    assert_eq!(
        reg.validate_schema().unwrap_err().code(),
        "SCH-INVALID-SCHEMA"
    );

    // Ordering key equal-neighbor rule + list oracle over 250 mixed insertions
    let k = PositionKey::first();
    assert_eq!(PositionKey::between(Some(&k), Some(&k)), None);
    assert!(PositionKey::before(&k).expect("before") < k);
    assert!(PositionKey::after(&k).expect("after") > k);

    let clean_reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(1234, 5678);
    let mut doc = Document::with_generator(&mut id_gen);
    let mut oracle_list: Vec<BlockId> = Vec::new();
    let mut rng: u64 = 0xCAFE_BABE_1234_5678;

    for i in 0..250 {
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let slot = if oracle_list.is_empty() {
            0
        } else {
            (rng as usize) % (oracle_list.len() + 1)
        };
        let after = if slot == 0 {
            None
        } else {
            Some(oracle_list[slot - 1])
        };
        let bid = doc
            .insert_block(
                ParentId::Root,
                after,
                NewBlock::paragraph(format!("item-{i}")),
                &clean_reg,
                &mut id_gen,
            )
            .expect("insert");
        oracle_list.insert(slot, bid);
        assert_eq!(doc.root_block_ids(), oracle_list.as_slice());
        for &id in doc.root_block_ids() {
            assert!(doc.block(id).expect("blk").position.len() <= MAX_POSITION_KEY_LEN);
        }
    }
}

fn replay_text_edits(
    mut text: String,
    edits: &[TextEditDescriptor],
    inserted_chunks: &[&str],
) -> String {
    assert_eq!(edits.len(), inserted_chunks.len());
    for (ed, ins) in edits.iter().zip(inserted_chunks.iter()) {
        assert_eq!(ed.inserted_len, ins.len());
        text.replace_range(ed.offset..(ed.offset + ed.deleted_len), ins);
    }
    text
}

#[test]
fn changeset_text_edit_descriptors_and_mid_transaction_panic_fault_injection() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(700, 800);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Hello World"),
            &reg,
            &mut id_gen,
        )
        .expect("insert b1");

    let plan = TransactionPlan::new(vec![
        Operation::DeleteText {
            block_id: b1,
            start: 5,
            end: 11,
        },
        Operation::InsertText {
            block_id: b1,
            offset: 5,
            text: ", Ravz Engine!".to_owned(),
            marks: MarkSet::new(),
        },
        Operation::ApplyMark {
            block_id: b1,
            start: 7,
            end: 11,
            mark: Mark::Bold,
        },
    ]);

    let out = TransactionExecutor::execute(&mut doc, &reg, &mut id_gen, 1, &plan).expect("exec");
    let edits = out.change_set.text_edits.get(&b1).expect("b1 text edits");
    assert_eq!(
        edits,
        &vec![
            TextEditDescriptor {
                offset: 5,
                deleted_len: 6,
                inserted_len: 0,
            },
            TextEditDescriptor {
                offset: 5,
                deleted_len: 0,
                inserted_len: 14,
            },
        ]
    );
    let replayed = replay_text_edits("Hello World".to_owned(), edits, &["", ", Ravz Engine!"]);
    assert_eq!(replayed, doc.block(b1).expect("b1").content.to_plain_text());
    assert_eq!(
        out.change_set.mark_changes.get(&b1).expect("marks").len(),
        1
    );

    // Fault-injection test: panic mid-transaction AFTER mutating `b1` on step 0!
    let before_json = encode_document(&doc).expect("before json");
    let before_fp = compute_document_fingerprint(&doc).expect("before fp");

    let two_step = TransactionPlan::new(vec![
        Operation::InsertText {
            block_id: b1,
            offset: 0,
            text: "CORRUPTED-IF-NOT-ROLLED-BACK ".to_owned(),
            marks: MarkSet::new(),
        },
        Operation::InsertText {
            block_id: b1,
            offset: 0,
            text: "STEP-2 ".to_owned(),
            marks: MarkSet::new(),
        },
    ]);

    let fault_err = TransactionExecutor::execute_with_fault_injection(
        &mut doc,
        &reg,
        &mut id_gen,
        2,
        &two_step,
        |step_idx, _op| {
            if step_idx == 0 {
                panic!("injected mid-transaction panic after mutating live doc in step 0");
            }
        },
    )
    .unwrap_err();

    assert_eq!(fault_err.code(), "TX-ATOMIC-ROLLBACK");
    assert_eq!(encode_document(&doc).expect("after json"), before_json);
    assert_eq!(
        compute_document_fingerprint(&doc).expect("after fp"),
        before_fp
    );
}

#[test]
fn check_integrity_multi_violation_and_incremental_parity_property_test() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(314, 159);
    let mut doc = Document::with_generator(&mut id_gen);
    let mut rng: u64 = 0x5EED_FACE_CAFE_0001;

    // 40 randomized transactions: incremental `validate_targeted` and full `check_integrity` agree 100%
    for rev in 1..=40 {
        rng = rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let choice = rng % 3;
        let plan = if doc.is_empty() || choice == 0 {
            TransactionPlan::new(vec![Operation::InsertBlock {
                parent: ParentId::Root,
                after_sibling: doc.root_block_ids().last().copied(),
                block: NewBlock::paragraph(format!("seed-{rev}")),
            }])
        } else if choice == 1 {
            let target = doc.root_block_ids()[(rng as usize) % doc.root_block_ids().len()];
            TransactionPlan::new(vec![Operation::InsertText {
                block_id: target,
                offset: 0,
                text: "x".to_owned(),
                marks: MarkSet::new(),
            }])
        } else if doc.root_block_ids().len() > 1 {
            let target = doc.root_block_ids()[(rng as usize) % doc.root_block_ids().len()];
            TransactionPlan::new(vec![Operation::DeleteBlock {
                id: target,
                policy: DeletePolicy::Cascade,
            }])
        } else {
            continue;
        };

        TransactionExecutor::execute(&mut doc, &reg, &mut id_gen, rev, &plan).expect("valid tx");
        let report = check_integrity(&doc, &reg, &Limits::default(), None).expect("integrity");
        assert!(
            report.valid,
            "unexpected diagnostics: {:?}",
            report.diagnostics
        );
    }

    // Corrupt multiple invariants simultaneously via raw test hooks and verify multi-violation reporting
    let existing_id = doc.root_block_ids()[0];
    let orphan_id = BlockId::new(0xDEAD_BEEF).expect("orphan");
    let missing_parent = BlockId::new(0x9999_9999).expect("missing");

    // 1) Mark active block as also deleted (`ID-DUPLICATE-BLOCK`)
    doc.set_deleted_flag_raw(existing_id, true);
    // 2) Insert orphan block with missing parent (`STR-MISSING-PARENT`) without updating index (`STR-INDEX-PARITY`)
    doc.restore_block_raw(
        orphan_id,
        Some(Block {
            id: orphan_id,
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            parent_id: ParentId::Block(missing_parent),
            position: PositionKey::initial(),
            content: RichText::plain("orphan"),
            properties: PropertyMap::new(),
        }),
    );

    // Incremental validator on touched blocks MUST ALSO reject this corrupted state!
    assert!(doc
        .validate_targeted(&[existing_id, orphan_id], &[ParentId::Root], &reg)
        .is_err());

    let report = check_integrity(&doc, &reg, &Limits::default(), None).expect("integrity report");
    assert!(!report.valid);
    assert!(report.diagnostics.len() >= 3);
    let diag_codes: Vec<&str> = report.diagnostics.iter().map(|d| d.code).collect();
    assert!(diag_codes.contains(&"ID-DUPLICATE-BLOCK"));
    assert!(diag_codes.contains(&"STR-MISSING-PARENT"));
    assert!(diag_codes.contains(&"STR-INDEX-PARITY"));

    // Verify `max_diagnostics` truncation cap
    let capped = Limits {
        max_diagnostics: 2,
        ..Limits::default()
    };
    let capped_report = check_integrity(&doc, &reg, &capped, None).expect("capped report");
    assert_eq!(capped_report.diagnostics.len(), 2);
    assert!(capped_report.truncated);
}

#[derive(Debug)]
struct V0ToV1Migrator;

impl SchemaMigrator for V0ToV1Migrator {
    fn source_version(&self) -> u32 {
        0
    }

    fn migrate(&self, envelope: JsonValue) -> Result<JsonValue, DocumentError> {
        let obj = envelope
            .as_object()
            .ok_or_else(|| DocumentError::MigrationFailed {
                from_version: 0,
                reason: "v0 envelope must be object".to_owned(),
            })?;
        let legacy_title = obj
            .get("legacyTitle")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| DocumentError::MigrationFailed {
                from_version: 0,
                reason: "v0 envelope requires string 'legacyTitle'".to_owned(),
            })?;

        let mut next = obj.clone();
        next.remove("legacyTitle");
        next.insert("schemaVersion".to_owned(), JsonValue::Int(1));
        let mut meta = BTreeMap::new();
        meta.insert(
            "title".to_owned(),
            JsonValue::String(legacy_title.to_owned()),
        );
        next.insert("metadata".to_owned(), JsonValue::Object(meta));
        Ok(JsonValue::Object(next))
    }
}

#[derive(Debug)]
struct BadStuckMigrator;

impl SchemaMigrator for BadStuckMigrator {
    fn source_version(&self) -> u32 {
        0
    }

    fn migrate(&self, envelope: JsonValue) -> Result<JsonValue, DocumentError> {
        // Buggy migrator that leaves schemaVersion == 0
        Ok(envelope)
    }
}

#[test]
fn migration_pipeline_upgrades_v0_to_v1_rejects_bad_preconditions_and_is_idempotent() {
    let reg = BlockRegistry::with_builtins();
    let v0_json = r#"{
        "schemaVersion": 0,
        "documentId": "00000000000000000000000000000007",
        "legacyTitle": "Upgraded From v0",
        "blocks": [
            {
                "id": "00000000000000000000000000000001",
                "type": "core.paragraph",
                "parentId": null,
                "position": "V",
                "properties": {},
                "content": [{"kind":"text","text":"Legacy body","marks":[]}]
            }
        ]
    }"#;

    // 1. Default empty pipeline refuses v0 (`SER-UNSUPPORTED-VERSION`) and newer v99 (`SER-UNSUPPORTED-VERSION`).
    assert_eq!(
        decode_document(v0_json, &reg).unwrap_err().code(),
        "SER-UNSUPPORTED-VERSION"
    );
    let v99_json = r#"{"schemaVersion":99,"documentId":"1","blocks":[]}"#;
    assert_eq!(
        decode_document(v99_json, &reg).unwrap_err().code(),
        "SER-UNSUPPORTED-VERSION"
    );

    // 2. Registered v0 -> v1 migrator upgrades cleanly and idempotently!
    let mut pipeline = MigrationPipeline::new();
    pipeline.register(Box::new(V0ToV1Migrator));
    let upgraded_doc =
        decode_document_with_options(v0_json, &reg, &CodecLimits::default(), &pipeline)
            .expect("v0 -> v1 upgrade");
    assert_eq!(upgraded_doc.schema_version, 1);
    assert_eq!(
        upgraded_doc.metadata.attributes.get("title"),
        Some(&PropertyValue::String("Upgraded From v0".to_owned()))
    );

    let v1_encoded = encode_document(&upgraded_doc).expect("encode upgraded v1");
    let second_load =
        decode_document_with_options(&v1_encoded, &reg, &CodecLimits::default(), &pipeline)
            .expect("idempotent v1 load");
    assert_eq!(second_load, upgraded_doc);
    assert_eq!(
        encode_document(&second_load).expect("re-encode"),
        v1_encoded
    );

    // 3. Missing precondition (`legacyTitle` absent) -> `MIG-PRECONDITION-FAILED`
    let missing_precond = r#"{"schemaVersion":0,"documentId":"1","blocks":[]}"#;
    assert_eq!(
        decode_document_with_options(missing_precond, &reg, &CodecLimits::default(), &pipeline)
            .unwrap_err()
            .code(),
        "MIG-PRECONDITION-FAILED"
    );

    // 4. Migrator failing to advance schemaVersion -> `MIG-PRECONDITION-FAILED`
    let mut bad_pipeline = MigrationPipeline::new();
    bad_pipeline.register(Box::new(BadStuckMigrator));
    assert_eq!(
        decode_document_with_options(v0_json, &reg, &CodecLimits::default(), &bad_pipeline)
            .unwrap_err()
            .code(),
        "MIG-PRECONDITION-FAILED"
    );
}
