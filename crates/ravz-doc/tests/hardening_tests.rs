use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use ravz_doc::kernel::{Operation, TransactionExecutor, TransactionPlan};
use ravz_doc::{
    compute_document_fingerprint, decode_document, decode_document_with_mode, encode_document,
    parse_json_bounded, rebuild_document, sha256_hex, validate_document,
    verify_document_fingerprint, BlockId, BlockRegistry, CodecLimits, Document, DocumentId,
    DocumentSnapshot, DocumentStorage, JsonValue, LoadMode, NewBlock, OpRecord, ParentId,
    SeededIdGenerator, SnapshotRecord, StorageError, StorageVersion, StoredDocument,
};

#[test]
fn sha256_matches_nist_vectors_and_fingerprint_is_deterministic_and_tamper_evident() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(42, 1);
    let mut doc = Document::with_generator(&mut id_gen);
    doc.insert_block(
        ParentId::Root,
        None,
        NewBlock::paragraph("Canonical fingerprint test"),
        &reg,
        &mut id_gen,
    )
    .expect("insert");

    let fp1 = compute_document_fingerprint(&doc).expect("fp1");
    let canonical = encode_document(&doc).expect("encode");
    let roundtripped = decode_document(&canonical, &reg).expect("decode");
    let fp2 = compute_document_fingerprint(&roundtripped).expect("fp2");
    assert_eq!(fp1, fp2);
    assert!(verify_document_fingerprint(&roundtripped, fp1.as_str()).is_ok());
    assert!(verify_document_fingerprint(
        &roundtripped,
        "0000000000000000000000000000000000000000000000000000000000000000"
    )
    .is_err());
}

#[test]
fn immutable_snapshot_is_send_sync_and_isolated_from_later_mutations() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(77, 2);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Initial state"),
            &reg,
            &mut id_gen,
        )
        .expect("insert");

    let snap = DocumentSnapshot::capture(&doc);
    let snap_fp = snap.fingerprint().expect("snap fp");

    // Mutate live document on main thread while reading snapshot from another thread.
    doc.insert_block(
        ParentId::Root,
        Some(b1),
        NewBlock::paragraph("Mutated after snapshot"),
        &reg,
        &mut id_gen,
    )
    .expect("insert 2");

    let snap_fp_thread = snap_fp.clone();
    let reader = std::thread::spawn(move || {
        assert_eq!(snap.block_count(), 1);
        assert_eq!(
            snap.block(b1).expect("b1").content.to_plain_text(),
            "Initial state"
        );
        assert_eq!(snap.fingerprint().expect("thread fp"), snap_fp_thread);
    });
    reader.join().expect("thread join");
    assert_eq!(doc.block_count(), 2);
    assert_ne!(compute_document_fingerprint(&doc).expect("doc fp"), snap_fp);
}

#[test]
fn recovering_mode_repairs_orphans_cycles_bad_keys_quarantines_zero_id_and_is_idempotent() {
    let reg = BlockRegistry::with_builtins();
    let corrupt_json = r#"{
        "schemaVersion": 1,
        "documentId": "00000000000000000000000000000001",
        "metadata": {},
        "deletedBlockIds": [],
        "blocks": [
            {
                "id": "00000000000000000000000000000000",
                "type": "core.paragraph",
                "parentId": null,
                "position": "a0",
                "properties": {},
                "content": [{"kind":"text","text":"KEEP-QUARANTINED","marks":[]}]
            },
            {
                "id": "00000000000000000000000000000002",
                "type": "core.toggle",
                "parentId": "00000000000000000000000000000003",
                "position": "!!!BADKEY!!!",
                "properties": {},
                "content": [{"kind":"text","text":"CYCLE-A","marks":[]}]
            },
            {
                "id": "00000000000000000000000000000003",
                "type": "core.toggle",
                "parentId": "00000000000000000000000000000002",
                "position": "a1",
                "properties": {},
                "content": [{"kind":"text","text":"CYCLE-B","marks":[]}]
            },
            {
                "id": "00000000000000000000000000000004",
                "type": "core.paragraph",
                "parentId": "00000000000000000000000000009999",
                "position": "a2",
                "properties": {},
                "content": [{"kind":"text","text":"ORPHAN-TEXT","marks":[]}]
            }
        ]
    }"#;

    assert!(decode_document_with_mode(corrupt_json, &reg, LoadMode::Strict).is_err());

    let report = decode_document_with_mode(corrupt_json, &reg, LoadMode::Recovering)
        .expect("recovering mode must succeed");
    validate_document(&report.document, &reg).expect("recovered doc passes full integrity check");
    assert_eq!(report.document.block_count(), 3);
    assert_eq!(report.quarantined.len(), 1);
    assert_eq!(report.quarantined[0].text_scalars, "KEEP-QUARANTINED");
    assert!(!report.diagnostics.is_empty());

    // Content conservation: every original text fragment exists in document or quarantine.
    let mut all_text = String::new();
    for id in report.document.traverse_preorder() {
        if let Some(b) = report.document.block(id) {
            all_text.push_str(&b.content.to_plain_text());
        }
    }
    for q in &report.quarantined {
        all_text.push_str(&q.text_scalars);
    }
    for expected in ["KEEP-QUARANTINED", "CYCLE-A", "CYCLE-B", "ORPHAN-TEXT"] {
        assert!(
            all_text.contains(expected),
            "lost text fragment: {expected}"
        );
    }

    // Idempotence: re-running recovery on encoded recovered doc emits 0 repairs/quarantines.
    let clean_json = encode_document(&report.document).expect("encode recovered");
    let second = decode_document_with_mode(&clean_json, &reg, LoadMode::Recovering)
        .expect("second recovery");
    assert!(second.diagnostics.is_empty());
    assert!(second.quarantined.is_empty());
    assert_eq!(
        encode_document(&second.document).expect("encode 2"),
        clean_json
    );
}

#[test]
fn hostile_input_corpus_and_small_stack_deep_drop_never_panic() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("repo root")
        .to_path_buf();
    let corpus_raw =
        std::fs::read_to_string(root.join("tests/security/hostile-inputs/corpus.json"))
            .expect("read hostile corpus");
    let corpus = parse_json_bounded(&corpus_raw, &CodecLimits::default()).expect("parse corpus");
    let cases = corpus
        .as_object()
        .and_then(|o| o.get("cases"))
        .and_then(JsonValue::as_array)
        .expect("cases array");
    let reg = BlockRegistry::with_builtins();

    for case in cases {
        let obj = case.as_object().expect("case obj");
        let id = obj.get("id").and_then(JsonValue::as_str).expect("id");
        let kind = obj.get("kind").and_then(JsonValue::as_str).expect("kind");
        let payload = obj
            .get("payload")
            .and_then(JsonValue::as_str)
            .expect("payload");
        let expected_code = obj
            .get("expectErrorCode")
            .and_then(JsonValue::as_str)
            .expect("expectErrorCode");

        let err = match kind {
            "json_parse" => parse_json_bounded(payload, &CodecLimits::default()).unwrap_err(),
            "decode_strict" => decode_document(payload, &reg).unwrap_err(),
            other => panic!("unexpected hostile case kind {other}"),
        };
        assert_eq!(err.code(), expected_code, "hostile case {id}");
    }

    // Small-stack iterative Drop proof (1,000 nested JsonValue arrays dropped on 256 KiB stack).
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut v = JsonValue::Null;
            for _ in 0..1_000 {
                v = JsonValue::Array(vec![v]);
            }
            drop(v);
        })
        .expect("spawn small stack thread");
    handle
        .join()
        .expect("iterative drop must not stack-overflow");
}

#[test]
fn failed_multi_op_transaction_leaves_document_and_fingerprint_byte_identical() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(501, 3);
    let mut doc = Document::with_generator(&mut id_gen);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Atomic before"),
            &reg,
            &mut id_gen,
        )
        .expect("insert");

    let before_json = encode_document(&doc).expect("before json");
    let before_fp = compute_document_fingerprint(&doc).expect("before fp");

    let bad_plan = TransactionPlan::new(vec![
        Operation::InsertText {
            block_id: b1,
            offset: 6,
            text: " MUTATED".to_owned(),
            marks: ravz_doc::kernel::MarkSet::default(),
        },
        Operation::InsertText {
            block_id: BlockId::new(999_999).expect("valid non-zero id"),
            offset: 0,
            text: "boom".to_owned(),
            marks: ravz_doc::kernel::MarkSet::default(),
        },
    ]);

    assert!(TransactionExecutor::execute(&mut doc, &reg, &mut id_gen, 1, &bad_plan).is_err());
    assert_eq!(encode_document(&doc).expect("after json"), before_json);
    assert_eq!(
        compute_document_fingerprint(&doc).expect("after fp"),
        before_fp
    );
}

struct InMemoryDocumentStorage {
    docs: HashMap<DocumentId, StoredDocument>,
    seen_tx: HashSet<(DocumentId, u64)>,
    ver_counter: u64,
}

impl InMemoryDocumentStorage {
    fn new() -> Self {
        Self {
            docs: HashMap::new(),
            seen_tx: HashSet::new(),
            ver_counter: 0,
        }
    }
    fn next_ver(&mut self) -> StorageVersion {
        self.ver_counter += 1;
        StorageVersion(format!("v{}", self.ver_counter))
    }
}

impl DocumentStorage for InMemoryDocumentStorage {
    fn load(&self, doc_id: DocumentId) -> Result<StoredDocument, StorageError> {
        self.docs
            .get(&doc_id)
            .cloned()
            .ok_or(StorageError::NotFound(doc_id))
    }

    fn append_ops(
        &mut self,
        doc_id: DocumentId,
        ops: &[OpRecord],
        expected: Option<&StorageVersion>,
    ) -> Result<StorageVersion, StorageError> {
        let Some(cur_ver) = self.docs.get(&doc_id).map(|d| d.version.clone()) else {
            return Err(StorageError::NotFound(doc_id));
        };
        if let Some(exp) = expected {
            if exp != &cur_ver {
                return Err(StorageError::Conflict {
                    expected: Some(exp.clone()),
                    actual: cur_ver,
                });
            }
        }
        let next = self.next_ver();
        if let Some(entry) = self.docs.get_mut(&doc_id) {
            for op in ops {
                if self.seen_tx.insert((doc_id, op.tx_id)) {
                    entry.pending_ops.push(op.clone());
                }
            }
            entry.version = next.clone();
        }
        Ok(next)
    }

    fn write_snapshot(
        &mut self,
        doc_id: DocumentId,
        snapshot: SnapshotRecord,
        expected: Option<&StorageVersion>,
    ) -> Result<StorageVersion, StorageError> {
        if let Some(existing) = self.docs.get(&doc_id) {
            if let Some(exp) = expected {
                if exp != &existing.version {
                    return Err(StorageError::Conflict {
                        expected: Some(exp.clone()),
                        actual: existing.version.clone(),
                    });
                }
            }
        }
        let next = self.next_ver();
        self.docs.insert(
            doc_id,
            StoredDocument {
                snapshot,
                pending_ops: Vec::new(),
                version: next.clone(),
            },
        );
        Ok(next)
    }
}

#[test]
fn persistence_port_rebuild_replays_snapshot_and_ops_identically() {
    let reg = BlockRegistry::with_builtins();
    let mut id_gen = SeededIdGenerator::new(808, 4);
    let mut live = Document::with_generator(&mut id_gen);
    let b1 = live
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Hello"),
            &reg,
            &mut id_gen,
        )
        .expect("insert");

    let mut store = InMemoryDocumentStorage::new();
    let v1 = store
        .write_snapshot(
            live.id,
            SnapshotRecord {
                document_json: encode_document(&live).expect("snap"),
                covered_ops: 0,
            },
            None,
        )
        .expect("write snapshot");

    let plan = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 5,
        text: " Persistence!".to_owned(),
        marks: ravz_doc::kernel::MarkSet::default(),
    }]);
    TransactionExecutor::execute(&mut live, &reg, &mut id_gen, 1, &plan).expect("exec live");

    // Wrong expected version rejected with StorageError::Conflict
    assert!(matches!(
        store.append_ops(
            live.id,
            &[OpRecord {
                tx_id: 1,
                plan: plan.clone()
            }],
            Some(&StorageVersion("stale".to_owned()))
        ),
        Err(StorageError::Conflict { .. })
    ));

    let v2 = store
        .append_ops(
            live.id,
            &[OpRecord {
                tx_id: 1,
                plan: plan.clone(),
            }],
            Some(&v1),
        )
        .expect("append");
    // Re-appending same tx_id is idempotent (does not duplicate op in log)
    let _v3 = store
        .append_ops(live.id, &[OpRecord { tx_id: 1, plan }], Some(&v2))
        .expect("idempotent append");

    let loaded = store.load(live.id).expect("load");
    assert_eq!(loaded.pending_ops.len(), 1);
    let mut replay_ids = SeededIdGenerator::new(808, 4);
    let rebuilt = rebuild_document(&loaded, &reg, &mut replay_ids).expect("rebuild");
    assert_eq!(
        encode_document(&rebuilt).expect("rebuilt json"),
        encode_document(&live).expect("live json")
    );
    assert_eq!(
        compute_document_fingerprint(&rebuilt).expect("fp rebuilt"),
        compute_document_fingerprint(&live).expect("fp live")
    );
}
