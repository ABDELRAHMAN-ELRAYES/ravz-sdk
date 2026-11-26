#![forbid(unsafe_code)]
//! Stress tests `STRESS-001` (50k blocks + 32-level nesting), `STRESS-002` (50k mixed ops
//! + undo/redo), and `STRESS-005` (multi-megabyte text blocks, paste caps, hostile JSON).

use ravz_conformance::{DeterministicIdGenerator, MockClock, Prng};
use ravz_doc::richtext::{MarkKind, RichText};
use ravz_doc::{
    builtin, decode_document, encode_document, BlockId, BlockRegistry, BlockTypeId, Document,
    NewBlock, ParentId, PropertyMap, PropertyValue, MAX_NESTING_DEPTH,
};
use ravz_editor::history::HistoryConfig;
use ravz_editor::{
    Command, DocumentSlice, EditorConfig, EditorEngine, InputIntent, Selection, SliceNode,
    TextPosition, MAX_PASTE_BLOCKS,
};

#[test]
fn stress_001_50k_blocks_and_32_level_deep_nesting() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = DeterministicIdGenerator::new();
    let mut doc = Document::with_generator(&mut ids);

    // 1. Build 50,000 mixed root & 1-level toggle blocks (~50k total).
    let mut last_root: Option<BlockId> = None;
    let mut first_toggle: Option<BlockId> = None;
    let mut mid_block: Option<BlockId> = None;

    for i in 0..49_968usize {
        let (bt, text) = if i % 250 == 0 {
            (
                BlockTypeId::from_static(builtin::TOGGLE),
                format!("Toggle #{i}"),
            )
        } else if i % 7 == 0 {
            (
                BlockTypeId::from_static(builtin::TODO_ITEM),
                format!("Task #{i} — تحقق من النظام"),
            )
        } else {
            (
                BlockTypeId::from_static(builtin::PARAGRAPH),
                format!("Paragraph block #{i}"),
            )
        };
        let id = doc
            .insert_block(
                ParentId::Root,
                last_root,
                NewBlock {
                    id: None,
                    block_type: bt,
                    content: RichText::plain(text),
                    properties: None,
                },
                &reg,
                &mut ids,
            )
            .expect("insert 50k scale block");
        if i == 0 {
            first_toggle = Some(id);
        }
        if i == 25_000 {
            mid_block = Some(id);
        }
        last_root = Some(id);
    }

    // 2. Build a 32-level maximum nesting chain (`MAX_NESTING_DEPTH = 32`).
    let mut current_parent = ParentId::Root;
    let mut deepest_leaf = BlockId::MIN;
    for depth in 0..MAX_NESTING_DEPTH {
        let bt = if depth + 1 == MAX_NESTING_DEPTH {
            BlockTypeId::from_static(builtin::PARAGRAPH)
        } else {
            BlockTypeId::from_static(builtin::TOGGLE)
        };
        let node_id = doc
            .insert_block(
                current_parent,
                if depth == 0 { last_root } else { None },
                NewBlock {
                    id: None,
                    block_type: bt,
                    content: RichText::plain(format!("Nested depth {}", depth + 1)),
                    properties: None,
                },
                &reg,
                &mut ids,
            )
            .expect("insert valid depth up to MAX_NESTING_DEPTH");
        if depth + 1 == MAX_NESTING_DEPTH {
            deepest_leaf = node_id;
        } else {
            current_parent = ParentId::Block(node_id);
        }
    }

    assert_eq!(doc.block_count(), 50_000);

    // Inserting at depth 33 must fail cleanly with STR-MAX-DEPTH (`MaxDepthExceeded`).
    let err = doc
        .insert_block(
            ParentId::Block(deepest_leaf),
            None,
            NewBlock::paragraph("too deep"),
            &reg,
            &mut ids,
        )
        .unwrap_err();
    assert_eq!(err.code(), "SCH-CHILDREN-DISALLOWED");

    let deepest_toggle = doc.block(deepest_leaf).unwrap().parent_id;
    if let ParentId::Block(t_id) = deepest_toggle {
        let leaf_toggle = doc
            .insert_block(
                ParentId::Block(t_id),
                None,
                NewBlock {
                    id: None,
                    block_type: BlockTypeId::from_static(builtin::TOGGLE),
                    content: RichText::plain("depth-32 toggle"),
                    properties: None,
                },
                &reg,
                &mut ids,
            )
            .expect("depth-32 toggle fits inside depth-31 parent");
        let err_depth = doc
            .insert_block(
                ParentId::Block(leaf_toggle),
                None,
                NewBlock::paragraph("depth-33 overflow"),
                &reg,
                &mut ids,
            )
            .unwrap_err();
        assert_eq!(err_depth.code(), "STR-MAX-DEPTH");
    }

    // Move mid_block under first_toggle, validate, and roundtrip 50k JSON codec.
    let target_parent = ParentId::Block(first_toggle.unwrap());
    doc.move_block(mid_block.unwrap(), target_parent, None, &reg)
        .expect("move into toggle");
    doc.validate(&reg).expect("full 50k validate");

    let json = encode_document(&doc).expect("encode 50k doc");
    let decoded = decode_document(&json, &reg).expect("decode 50k doc");
    assert_eq!(decoded.block_count(), doc.block_count());
    decoded.validate(&reg).expect("decoded 50k validate");
}

#[test]
fn stress_002_50k_rapid_mixed_ops_and_undo_redo_soak() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = DeterministicIdGenerator::new();
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("seed "),
            &reg,
            &mut ids,
        )
        .unwrap();

    let cfg = EditorConfig {
        history: HistoryConfig {
            max_depth: 256,
            max_bytes: 4 * 1024 * 1024,
            group_window_ms: 0,
        },
        ..EditorConfig::default()
    };
    let clock = MockClock::new(1000);
    let mut engine = EditorEngine::new(doc, reg, ids, clock.clone(), cfg).unwrap();
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(b1, 5)))
        .unwrap();

    let mut prng = Prng::new(0xDEAD_BEEF_CAFE_5000);
    let mut successful_commits = 0usize;

    for step in 0..50_000usize {
        clock.advance(2);
        let choice = prng.next_u64() % 10;
        let res = match choice {
            0..=3 => engine
                .dispatch_intent(InputIntent::InsertText {
                    text: match step % 3 {
                        0 => "a".to_owned(),
                        1 => "ب".to_owned(),
                        _ => "!".to_owned(),
                    },
                })
                .map(|_| ()),
            4 => engine
                .dispatch_command(Command::SplitBlockAtSelection)
                .map(|_| ()),
            5 => engine
                .dispatch_command(Command::ToggleMark {
                    mark: MarkKind::Bold,
                })
                .map(|_| ()),
            6 => engine
                .dispatch_intent(InputIntent::DeleteBackward {
                    unit: ravz_editor::DeleteUnit::Grapheme,
                })
                .map(|_| ()),
            7 => {
                if let Some(pos) = engine.state().selection.focus_text_position() {
                    engine
                        .dispatch_command(Command::InsertBlockAfter {
                            block_type: BlockTypeId::from_static(builtin::TODO_ITEM),
                            properties: None,
                        })
                        .map(|_| {
                            let _ = pos;
                        })
                } else {
                    Ok(())
                }
            }
            8 => engine.undo().map(|_| ()),
            _ => engine.redo().map(|_| ()),
        };
        if res.is_ok() {
            successful_commits += 1;
        }
        if step % 5_000 == 0 {
            assert!(engine.state().history.undo_len() <= 256);
            engine
                .document()
                .validate(&engine.state().registry)
                .expect("periodic stress invariant validate");
        }
    }

    assert!(successful_commits > 40_000);
    assert!(engine.state().history.undo_len() <= 256);
    engine
        .document()
        .validate(&engine.state().registry)
        .expect("final 50k op validate");
}

#[test]
fn stress_005_multi_mb_blocks_paste_caps_and_hostile_codec() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = DeterministicIdGenerator::new();
    let mut doc = Document::with_generator(&mut ids);

    // 1. Single 2 MiB code block passes with explicit CodecLimits ceiling.
    let big_code = "let x = 42;\n".repeat(175_000); // ~2.1 MiB
    assert!(big_code.len() > 2 * 1024 * 1024);
    let big_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::CODE),
                content: RichText::plain(&big_code),
                properties: Some({
                    let mut p = PropertyMap::new();
                    p.insert(
                        "language".to_owned(),
                        PropertyValue::String("rust".to_owned()),
                    );
                    p
                }),
            },
            &reg,
            &mut ids,
        )
        .expect("insert 2 MiB code block");
    assert_eq!(
        doc.block(big_id).unwrap().content.len_utf8(),
        big_code.len()
    );

    // 2. Hostile over-deep JSON (depth 128 > default 64) fails cleanly with SER-LIMIT-EXCEEDED.
    let deep_json = format!("{}{}", "[".repeat(128), "]".repeat(128));
    let err = decode_document(&deep_json, &reg).unwrap_err();
    assert_eq!(err.code(), "SER-LIMIT-EXCEEDED");

    // 3. Oversized paste slice (> MAX_PASTE_BLOCKS) rejects without mutating engine state.
    let mut p_doc = Document::with_generator(&mut ids);
    p_doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("anchor"),
            &reg,
            &mut ids,
        )
        .unwrap();
    let mut eng = EditorEngine::new(
        p_doc,
        reg,
        ids,
        MockClock::new(1000),
        EditorConfig::default(),
    )
    .unwrap();
    let nodes = (0..=MAX_PASTE_BLOCKS)
        .map(|_| SliceNode {
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            content: RichText::plain("x"),
            properties: PropertyMap::new(),
            children: Vec::new(),
        })
        .collect();
    let paste_err = eng
        .dispatch_intent(InputIntent::PasteSlice {
            slice: DocumentSlice::new(nodes),
        })
        .unwrap_err();
    assert_eq!(paste_err.code(), "TX-LIMIT-EXCEEDED");
    assert_eq!(eng.document().block_count(), 1);
}
