use ravz_doc::kernel::*;
use ravz_doc::richtext::{Mark, MarkSet, RichText};
use ravz_doc::{
    builtin, BlockId, BlockRegistry, BlockTypeId, Document, DocumentId, IdGenerator, NewBlock,
    ParentId,
};

struct SeqIds(u128);
impl IdGenerator for SeqIds {
    fn next_block_id(&mut self) -> BlockId {
        let id = BlockId::new(self.0).unwrap();
        self.0 += 1;
        id
    }
    fn next_document_id(&mut self) -> DocumentId {
        let id = DocumentId::new(self.0).unwrap();
        self.0 += 1;
        id
    }
}

#[test]
fn atomic_rollback_torture_restores_bit_for_bit_including_across_rebalance() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    // Pre-populate 210 prepends so sibling keys are near rebalance boundary.
    let mut first_id = None;
    for i in 0..210 {
        let bid = doc
            .insert_block(
                ParentId::Root,
                None,
                NewBlock::paragraph(format!("p{i}")),
                &reg,
                &mut ids,
            )
            .unwrap();
        if first_id.is_none() {
            first_id = Some(bid);
        }
    }
    let target = first_id.unwrap();

    let doc_before = doc.clone();
    let deleted_before = doc.deleted_block_ids().clone();

    // Multi-op transaction:
    // Op 1: Insert valid paragraph at start (may trigger localized rebalance!).
    // Op 2: Insert bold text into `target`.
    // Op 3: Invalid `DeleteText` mid-UTF-8 or out-of-bounds -> MUST roll back Op 1 & Op 2!
    let plan = TransactionPlan::new(vec![
        Operation::InsertBlock {
            parent: ParentId::Root,
            after_sibling: None,
            block: NewBlock::paragraph("should-rollback"),
        },
        Operation::InsertText {
            block_id: target,
            offset: 0,
            text: "PREFIX-".to_owned(),
            marks: MarkSet::from_marks([Mark::Bold]).unwrap(),
        },
        Operation::DeleteText {
            block_id: target,
            start: 0,
            end: 9999,
        },
    ]);

    let err = TransactionExecutor::execute(&mut doc, &reg, &mut ids, 1, &plan).unwrap_err();
    assert_eq!(err.code(), "TXT-RANGE-OUT-OF-BOUNDS");
    assert_eq!(doc, doc_before);
    assert_eq!(doc.deleted_block_ids(), &deleted_before);
    doc.validate(&reg).unwrap();
}

#[test]
fn rejects_plans_exceeding_max_ops_per_tx() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("a"),
            &reg,
            &mut ids,
        )
        .unwrap();

    let ops = vec![
        Operation::InsertText {
            block_id: b1,
            offset: 0,
            text: "x".to_owned(),
            marks: MarkSet::new(),
        };
        MAX_OPS_PER_TX + 1
    ];
    let plan = TransactionPlan::new(ops);
    let err = TransactionExecutor::execute(&mut doc, &reg, &mut ids, 1, &plan).unwrap_err();
    assert_eq!(err.code(), "TX-LIMIT-EXCEEDED");
}

#[test]
fn position_map_tracks_inserts_splits_merges_and_clamps_arabic_utf8() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                content: RichText::plain("مرحبا بالعالم"),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap();

    let split_id = ids.next_block_id();
    let plan = TransactionPlan::new(vec![
        Operation::InsertText {
            block_id: b1,
            offset: 0,
            text: "Hi ".to_owned(),
            marks: MarkSet::new(),
        },
        Operation::SplitBlock {
            block_id: b1,
            offset: 13, // after "Hi مرحبا" (3 + 10)
            new_block_id: split_id,
            new_block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            new_properties: None,
            unretire_if_deleted: false,
        },
    ]);

    let outcome = TransactionExecutor::execute(&mut doc, &reg, &mut ids, 1, &plan).unwrap();
    // Original offset 12 sits inside 'ب' (bytes 11..13 of "مرحبا بالعالم").
    // +3 ("Hi ") -> 15; split at 13 ("Hi مرحبا") -> byte 2 of " بالعالم" (mid-'ب', bytes 1..3),
    // so MAP-001 boundary clamping snaps cleanly to byte 1 (start of 'ب').
    let mapped = outcome
        .position_map
        .map_position(TextPosition::new(b1, 12), Bias::After, &doc);
    assert_eq!(
        mapped,
        MappedPosition::Alive(TextPosition::new(split_id, 1))
    );

    // Offset 13 in original ("بالعالم" -> 'ا' starts at 13): 13 + 3 = 16 -> split at 13 -> exact offset 3.
    let exact = outcome
        .position_map
        .map_position(TextPosition::new(b1, 13), Bias::After, &doc);
    assert_eq!(exact, MappedPosition::Alive(TextPosition::new(split_id, 3)));
}
