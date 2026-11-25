use ravz_conformance::*;
use ravz_doc::richtext::{Mark, RichText};
use ravz_doc::{
    builtin, decode_document, encode_document, BlockId, BlockRegistry, BlockTypeId,
    ChildConversionPolicy, DeletePolicy, Document, IdGenerator, NewBlock, ParentId, PropertyMap,
    PropertyValue,
};

fn random_rich_text(prng: &mut Prng) -> RichText {
    let samples = [
        "Hello world",
        "مرحبا بالعالم العربي",
        "Emoji ZWJ 👨‍👩‍👧‍👦 and flag 🇪🇬!",
        "Mixed BiDi: العربية + Rust 🦀",
        "",
        "Line 1 and more text",
    ];
    let base = *prng.choose(&samples).unwrap_or(&"text");
    let mut rt = RichText::plain(base);
    if !rt.is_empty() && prng.gen_bool(1, 2) {
        let len = rt.len_utf8();
        let bounds = rt.grapheme_boundaries();
        if bounds.len() >= 2 {
            let i = prng.gen_index(bounds.len());
            let j = prng.gen_index(bounds.len());
            let (start, end) = if bounds[i] <= bounds[j] {
                (bounds[i], bounds[j])
            } else {
                (bounds[j], bounds[i])
            };
            if start < end && end <= len {
                let mark = match prng.gen_index(4) {
                    0 => Mark::Bold,
                    1 => Mark::Italic,
                    2 => Mark::Underline,
                    _ => Mark::link("https://ravz.dev/spec", None).unwrap(),
                };
                let _ = rt.apply_mark(start, end, mark);
            }
        }
    }
    rt
}

fn random_new_block(prng: &mut Prng) -> NewBlock {
    match prng.gen_index(9) {
        0 => NewBlock::paragraph(random_rich_text(prng).to_plain_text()),
        1 => {
            let mut props = PropertyMap::new();
            props.insert(
                "level".to_owned(),
                PropertyValue::Int(prng.gen_range_inclusive(1, 4) as i64), // 4 exercises invalid prop!
            );
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::HEADING),
                content: random_rich_text(prng),
                properties: Some(props),
            }
        }
        2 => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::TOGGLE),
            content: random_rich_text(prng),
            properties: None,
        },
        3 => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::BULLET_LIST_ITEM),
            content: random_rich_text(prng),
            properties: None,
        },
        4 => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::TODO_ITEM),
            content: random_rich_text(prng),
            properties: None,
        },
        5 => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::QUOTE),
            content: random_rich_text(prng),
            properties: None,
        },
        6 => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::CALLOUT),
            content: random_rich_text(prng),
            properties: None,
        },
        7 => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::DIVIDER),
            content: RichText::empty(),
            properties: None,
        },
        _ => NewBlock {
            id: None,
            block_type: BlockTypeId::from_static(builtin::CODE),
            content: RichText::plain("let x = 42;"),
            properties: None,
        },
    }
}

fn pick_parent(prng: &mut Prng, active_ids: &[BlockId]) -> ParentId {
    if active_ids.is_empty() || prng.gen_bool(2, 5) {
        ParentId::Root
    } else {
        ParentId::Block(*prng.choose(active_ids).unwrap())
    }
}

fn pick_after(prng: &mut Prng, doc: &Document, parent: ParentId) -> Option<BlockId> {
    let sibs = doc.children_of(parent);
    if sibs.is_empty() || prng.gen_bool(1, 3) {
        None
    } else {
        prng.choose(sibs).copied()
    }
}

#[test]
fn prng_property_runner_1050_seeds_matches_naive_tree_oracle_and_codec() {
    let reg = BlockRegistry::with_builtins();

    // Execute 1,050 deterministic seeded sequences (mix of valid and invalid operations).
    for seed in 1..=1050u64 {
        let mut prng = Prng::new(seed);
        let mut id_gen = DeterministicIdGenerator::new();
        let doc_id = id_gen.next_document_id();
        let mut doc = Document::new(doc_id);
        let mut oracle = NaiveTreeOracle::new(doc_id);

        let steps = prng.gen_range_inclusive(12, 28);
        for _ in 0..steps {
            let active = doc.traverse_preorder();
            let op = if active.is_empty() || prng.gen_bool(2, 5) {
                let parent = pick_parent(&mut prng, &active);
                let after = pick_after(&mut prng, &doc, parent);
                ModelOp::Insert {
                    parent,
                    after,
                    new_block: random_new_block(&mut prng),
                }
            } else {
                match prng.gen_index(6) {
                    0 => {
                        let id = *prng.choose(&active).unwrap();
                        let new_parent = pick_parent(&mut prng, &active);
                        let after = pick_after(&mut prng, &doc, new_parent);
                        ModelOp::Move {
                            id,
                            new_parent,
                            after,
                        }
                    }
                    1 => {
                        let id = *prng.choose(&active).unwrap();
                        let policy = if prng.gen_bool(1, 2) {
                            DeletePolicy::Cascade
                        } else {
                            DeletePolicy::ReparentChildren
                        };
                        ModelOp::Remove { id, policy }
                    }
                    2 => {
                        let id = *prng.choose(&active).unwrap();
                        let len = doc.block(id).map_or(0, |b| b.content.len_utf8());
                        // Deliberately include arbitrary byte offsets to exercise invalid UTF-8 boundary rollback!
                        let offset = prng.gen_range_inclusive(0, len + 2);
                        ModelOp::Split {
                            id,
                            byte_offset: offset,
                            new_type_override: None,
                        }
                    }
                    3 => {
                        let target = *prng.choose(&active).unwrap();
                        let parent = doc.block(target).unwrap().parent_id;
                        let sibs = doc.children_of(parent);
                        let source = sibs
                            .iter()
                            .position(|&x| x == target)
                            .and_then(|i| sibs.get(i + 1).copied())
                            .unwrap_or(target);
                        ModelOp::Merge { target, source }
                    }
                    4 => {
                        let id = *prng.choose(&active).unwrap();
                        let target_type = *prng
                            .choose(&[
                                builtin::PARAGRAPH,
                                builtin::HEADING,
                                builtin::TOGGLE,
                                builtin::CODE,
                                builtin::DIVIDER,
                            ])
                            .unwrap();
                        let policy = match prng.gen_index(3) {
                            0 => ChildConversionPolicy::RejectIfDisallowed,
                            1 => ChildConversionPolicy::LiftToParent,
                            _ => ChildConversionPolicy::CascadeDelete,
                        };
                        ModelOp::ChangeType {
                            id,
                            new_type: BlockTypeId::from_static(target_type),
                            new_props: None,
                            policy,
                        }
                    }
                    _ => {
                        let id = *prng.choose(&active).unwrap();
                        let mut patch = PropertyMap::new();
                        patch.insert(
                            "checked".to_owned(),
                            PropertyValue::Bool(prng.gen_bool(1, 2)),
                        );
                        ModelOp::UpdateProperties { id, patch }
                    }
                }
            };

            apply_and_verify_step(&mut doc, &mut oracle, &op, &reg, &mut id_gen);
        }

        // Periodically verify lossless JSON round-trip equivalence.
        if seed % 25 == 0 {
            let encoded = encode_document(&doc).unwrap();
            let decoded = decode_document(&encoded, &reg).unwrap();
            assert_eq!(doc, decoded);
        }
    }
}

#[test]
fn shrink_sequence_minimizes_failing_counterexample() {
    let trace: Vec<u32> = vec![1, 2, 3, 42, 5, 6, 99, 7, 8];
    // Suppose failure occurs whenever BOTH 42 and 99 are present.
    let shrunk = shrink_sequence(&trace, |seq| seq.contains(&42) && seq.contains(&99));
    assert_eq!(shrunk, vec![42, 99]);
}

#[test]
fn prng_1050_tx_sequences_match_full_clone_tx_oracle_and_editor_undo_redo() {
    use ravz_doc::kernel::{Operation, TransactionExecutor, TransactionPlan};
    use ravz_doc::richtext::{MarkKind, MarkSet};
    use ravz_editor::{Command, EditorConfig, EditorEngine};

    let reg = BlockRegistry::with_builtins();

    for seed in 1..=1050u64 {
        let mut prng = Prng::new(seed.wrapping_add(10_000));
        let mut tx_ids = DeterministicIdGenerator::new();
        let doc_id = tx_ids.next_document_id();
        let mut doc = Document::new(doc_id);
        let mut oracle = FullCloneTxOracle::new(doc.clone(), tx_ids.clone());

        let steps = prng.gen_range_inclusive(8, 20);
        for rev in 1..=(steps as u64) {
            let mut ops = Vec::new();
            let batch_len = prng.gen_range_inclusive(1, 3);
            for _ in 0..batch_len {
                let active = doc.traverse_preorder();
                if active.is_empty() || prng.gen_bool(2, 5) {
                    let parent = pick_parent(&mut prng, &active);
                    let after = pick_after(&mut prng, &doc, parent);
                    ops.push(Operation::InsertBlock {
                        parent,
                        after_sibling: after,
                        block: random_new_block(&mut prng),
                    });
                } else {
                    let bid = *prng.choose(&active).unwrap();
                    match prng.gen_index(6) {
                        0 => {
                            let len = doc.block(bid).map_or(0, |b| b.content.len_utf8());
                            let off = prng.gen_range_inclusive(0, len + 1);
                            ops.push(Operation::InsertText {
                                block_id: bid,
                                offset: off,
                                text: "ab".to_owned(),
                                marks: MarkSet::new(),
                            });
                        }
                        1 => {
                            let len = doc.block(bid).map_or(0, |b| b.content.len_utf8());
                            let a = prng.gen_range_inclusive(0, len);
                            let b = prng.gen_range_inclusive(a, len + 1);
                            ops.push(Operation::DeleteText {
                                block_id: bid,
                                start: a,
                                end: b,
                            });
                        }
                        2 => {
                            let new_parent = pick_parent(&mut prng, &active);
                            let after = pick_after(&mut prng, &doc, new_parent);
                            ops.push(Operation::MoveBlock {
                                id: bid,
                                new_parent,
                                after_sibling: after,
                            });
                        }
                        3 => {
                            ops.push(Operation::DeleteBlock {
                                id: bid,
                                policy: if prng.gen_bool(1, 2) {
                                    DeletePolicy::Cascade
                                } else {
                                    DeletePolicy::ReparentChildren
                                },
                            });
                        }
                        4 => {
                            let len = doc.block(bid).map_or(0, |b| b.content.len_utf8());
                            let off = prng.gen_range_inclusive(0, len);
                            ops.push(Operation::SplitBlock {
                                block_id: bid,
                                offset: off,
                                new_block_id: BlockId::new(
                                    (seed as u128) * 1000 + (rev as u128) * 10 + 7,
                                )
                                .unwrap(),
                                new_block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                                new_properties: None,
                                unretire_if_deleted: false,
                            });
                        }
                        _ => {
                            let mut patch = PropertyMap::new();
                            patch.insert(
                                "checked".to_owned(),
                                PropertyValue::Bool(prng.gen_bool(1, 2)),
                            );
                            ops.push(Operation::UpdateProperties { id: bid, patch });
                        }
                    }
                }
            }

            let plan = TransactionPlan::new(ops);
            let doc_before = doc.clone();
            let ids_before = tx_ids.clone();
            let tx_res = TransactionExecutor::execute(&mut doc, &reg, &mut tx_ids, rev, &plan);
            let oracle_res = oracle.apply_plan(&plan, &reg);

            assert_eq!(
                tx_res.is_ok(),
                oracle_res.is_ok(),
                "seed {seed} rev {rev}: ok/err parity mismatch: {tx_res:?} vs {oracle_res:?}"
            );
            if tx_res.is_err() {
                assert_eq!(
                    doc, doc_before,
                    "seed {seed} rev {rev}: failed tx mutated doc"
                );
                tx_ids = ids_before.clone();
                oracle.id_gen = ids_before;
            }
            assert_eq!(
                doc, oracle.doc,
                "seed {seed} rev {rev}: doc mismatch vs FullCloneTxOracle"
            );
        }

        // Also verify EditorEngine commands + MockClock grouping + full Undo/Redo reversibility.
        let mut eng_ids = DeterministicIdGenerator::new();
        let eng_doc = Document::with_generator(&mut eng_ids);
        let clock = MockClock::new(100);
        let mut engine = EditorEngine::new(
            eng_doc,
            BlockRegistry::with_builtins(),
            eng_ids,
            clock.clone(),
            EditorConfig::default(),
        )
        .unwrap();
        let initial_doc = engine.document().clone();

        for _ in 0..10 {
            clock.advance(if prng.gen_bool(1, 2) { 100 } else { 700 });
            let cmd = match prng.gen_index(6) {
                0 => Command::InsertBlockAfter {
                    block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                    properties: None,
                },
                1 => Command::InsertText {
                    text: "مرحبا".to_owned(),
                },
                2 => Command::SplitBlockAtSelection,
                3 => Command::DeleteBackward,
                4 => Command::ToggleMark {
                    mark: MarkKind::Bold,
                },
                _ => Command::InsertBlockAfter {
                    block_type: BlockTypeId::from_static(builtin::TODO_ITEM),
                    properties: None,
                },
            };
            let _ = engine.dispatch_command(cmd);
            engine
                .document()
                .validate(&engine.state().registry)
                .unwrap();
        }

        let final_doc = engine.document().clone();
        let mut undo_count = 0usize;
        while engine.undo().is_ok() {
            undo_count += 1;
            engine
                .document()
                .validate(&engine.state().registry)
                .unwrap();
        }
        assert_eq!(
            engine.document(),
            &initial_doc,
            "seed {seed}: full undo failed"
        );
        for _ in 0..undo_count {
            engine.redo().unwrap();
            engine
                .document()
                .validate(&engine.state().registry)
                .unwrap();
        }
        assert_eq!(
            engine.document(),
            &final_doc,
            "seed {seed}: full redo failed"
        );
    }
}

#[test]
fn marker_position_oracle_verifies_position_map_across_arabic_and_emoji() {
    use ravz_doc::kernel::{Bias, Operation, TextPosition, TransactionExecutor, TransactionPlan};
    use ravz_doc::richtext::MarkSet;

    let reg = BlockRegistry::with_builtins();
    let mut ids = DeterministicIdGenerator::new();
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("مرحبا 👨‍👩‍👧‍👦 world"),
            &reg,
            &mut ids,
        )
        .unwrap();

    // Track byte offset right after "مرحبا " (11) using both Bias::Before and Bias::After
    let tracked = TextPosition::new(b1, 11);
    for bias in [Bias::Before, Bias::After] {
        let mut d = doc.clone();
        let mut local_ids = ids.clone();
        let mut oracle = MarkerPositionOracle::new(&d, tracked);

        let split_id = local_ids.next_block_id();
        let ops = vec![
            Operation::InsertText {
                block_id: b1,
                offset: 11,
                text: ">>".to_owned(),
                marks: MarkSet::new(),
            },
            Operation::SplitBlock {
                block_id: b1,
                offset: 11,
                new_block_id: split_id,
                new_block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                new_properties: None,
                unretire_if_deleted: false,
            },
        ];
        let outcome = TransactionExecutor::execute(
            &mut d,
            &reg,
            &mut local_ids,
            1,
            &TransactionPlan::new(ops),
        )
        .unwrap();

        oracle.apply_insert(b1, 11, ">>", bias);
        oracle.apply_split(b1, 11, split_id, bias);

        let mapped = outcome
            .position_map
            .map_position(tracked, bias, &d)
            .into_option();
        assert_eq!(
            mapped,
            oracle.locate(),
            "MarkerPositionOracle mismatch for {bias:?}"
        );
    }
}
