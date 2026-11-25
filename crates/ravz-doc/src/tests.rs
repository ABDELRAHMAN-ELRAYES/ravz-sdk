use super::*;
use crate::richtext::{Mark, RichText};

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
fn rejects_zero_ids_and_reused_deleted_ids() {
    assert_eq!(BlockId::new(0).unwrap_err().code(), "ID-ZERO-RESERVED");
    assert_eq!(DocumentId::new(0).unwrap_err().code(), "ID-ZERO-RESERVED");

    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("first"),
            &reg,
            &mut ids,
        )
        .unwrap();

    // Duplicate active ID rejected
    let dup_err = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("dup").with_id(b1),
            &reg,
            &mut ids,
        )
        .unwrap_err();
    assert_eq!(dup_err.code(), "ID-DUPLICATE-BLOCK");

    // Remove b1, then attempt to reuse b1 -> rejected with ID-DUPLICATE-BLOCK
    doc.remove_block(b1, DeletePolicy::Cascade, &reg).unwrap();
    let reuse_err = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("reused").with_id(b1),
            &reg,
            &mut ids,
        )
        .unwrap_err();
    assert_eq!(reuse_err.code(), "ID-DUPLICATE-BLOCK");
    doc.validate(&reg).unwrap();
}

#[test]
fn consecutive_250_prepends_rebalance_locally_and_preserve_strict_order() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    // Create an unrelated toggle container so we can verify rebalance stays parent-scoped!
    let toggle_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TOGGLE),
                content: RichText::plain("Section"),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap();
    let unrelated_child = doc
        .insert_block(
            ParentId::Block(toggle_id),
            None,
            NewBlock::paragraph("untouched"),
            &reg,
            &mut ids,
        )
        .unwrap();
    let untouched_pos_before = doc.block(unrelated_child).unwrap().position.clone();

    let mut expected_root_order = vec![toggle_id];
    for i in 0..250 {
        let bid = doc
            .insert_block(
                ParentId::Root,
                None,
                NewBlock::paragraph(format!("item-{i}")),
                &reg,
                &mut ids,
            )
            .unwrap();
        expected_root_order.insert(0, bid);
        assert!(doc.block(bid).unwrap().position.len() <= MAX_POSITION_KEY_LEN);
    }

    assert_eq!(doc.root_block_ids(), expected_root_order.as_slice());
    assert_eq!(
        doc.block(unrelated_child).unwrap().position,
        untouched_pos_before
    );
    doc.validate(&reg).unwrap();
}

#[test]
fn enforces_all_12_builtins_cycles_depth_and_codec_limits() {
    let reg = BlockRegistry::with_builtins();
    assert_eq!(reg.len(), builtin::ALL.len());
    assert_eq!(reg.len(), 14);
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    // Unknown block type -> SCH-UNKNOWN-BLOCK-TYPE
    assert_eq!(
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static("custom.unregistered"),
                content: RichText::empty(),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "SCH-UNKNOWN-BLOCK-TYPE"
    );

    // Heading with invalid level 4 -> SCH-INVALID-PROPERTY
    let mut bad_heading_props = PropertyMap::new();
    bad_heading_props.insert("level".to_owned(), PropertyValue::Int(4));
    assert_eq!(
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::HEADING),
                content: RichText::plain("H4"),
                properties: Some(bad_heading_props),
            },
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "SCH-INVALID-PROPERTY"
    );

    // Image with javascript: URI -> TXT-UNSAFE-URL
    let mut bad_img = PropertyMap::new();
    bad_img.insert(
        "uri".to_owned(),
        PropertyValue::String("javascript:alert(1)".to_owned()),
    );
    bad_img.insert("alt".to_owned(), PropertyValue::String("x".to_owned()));
    assert_eq!(
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::IMAGE),
                content: RichText::empty(),
                properties: Some(bad_img),
            },
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "TXT-UNSAFE-URL"
    );

    // Cycle prevention on move
    let t1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TOGGLE),
                content: RichText::plain("Outer"),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap();
    let t2 = doc
        .insert_block(
            ParentId::Block(t1),
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TOGGLE),
                content: RichText::plain("Inner"),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap();

    let snapshot = doc.clone();
    let cycle_err = doc
        .move_block(t1, ParentId::Block(t2), None, &reg)
        .unwrap_err();
    assert_eq!(cycle_err.code(), "STR-CYCLE-DETECTED");
    assert_eq!(doc, snapshot);

    // Split + Merge with overlapping marks + Codec round-trip
    let mut styled = RichText::plain("مرحبا بالعالم 👨‍👩‍👧‍👦");
    styled.apply_mark(0, 10, Mark::Bold).unwrap();
    let p_id = doc
        .insert_block(
            ParentId::Block(t2),
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
                content: styled.clone(),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap();

    let p2_id = doc
        .split_block(p_id, 10, None, None, &reg, &mut ids)
        .unwrap();
    doc.merge_blocks(p_id, p2_id, &reg).unwrap();
    assert_eq!(doc.block(p_id).unwrap().content, styled);

    let json1 = encode_document(&doc).unwrap();
    let decoded = decode_document(&json1, &reg).unwrap();
    let json2 = encode_document(&decoded).unwrap();
    assert_eq!(json1, json2);
    assert_eq!(doc, decoded);

    // Adversarial deeply nested JSON (`[[[[...` depth 200) -> SER-LIMIT-EXCEEDED without stack overflow!
    let deep_json = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let deep_err = parse_json_bounded(&deep_json, &CodecLimits::default()).unwrap_err();
    assert_eq!(deep_err.code(), "SER-LIMIT-EXCEEDED");
}

#[test]
fn exhaustive_error_taxonomy_and_index_rebuild_parity() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    // ID-INVALID-FORMAT
    assert_eq!(
        BlockId::from_wire_str("not-hex!").unwrap_err().code(),
        "ID-INVALID-FORMAT"
    );

    // ID-NOT-FOUND & STR-MISSING-PARENT
    let missing = BlockId::new(999).unwrap();
    assert_eq!(
        doc.remove_block(missing, DeletePolicy::Cascade, &reg)
            .unwrap_err()
            .code(),
        "ID-NOT-FOUND"
    );
    assert_eq!(
        doc.insert_block(
            ParentId::Block(missing),
            None,
            NewBlock::paragraph("orphan"),
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "STR-MISSING-PARENT"
    );

    // SCH-TEXT-CAPABILITY: text on divider, or marks on code block
    assert_eq!(
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::DIVIDER),
                content: RichText::plain("not allowed"),
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "SCH-TEXT-CAPABILITY"
    );
    let mut marked = RichText::plain("let a = 1;");
    marked.apply_mark(0, 3, Mark::Bold).unwrap();
    assert_eq!(
        doc.insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::CODE),
                content: marked,
                properties: None,
            },
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "SCH-TEXT-CAPABILITY"
    );

    // SCH-CONVERSION-DISALLOWED: image -> paragraph
    let mut img_props = PropertyMap::new();
    img_props.insert(
        "asset_id".to_owned(),
        PropertyValue::String("asset_1".to_owned()),
    );
    img_props.insert("alt".to_owned(), PropertyValue::String("pic".to_owned()));
    let img_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::IMAGE),
                content: RichText::empty(),
                properties: Some(img_props),
            },
            &reg,
            &mut ids,
        )
        .unwrap();
    assert_eq!(
        doc.change_block_type(
            img_id,
            BlockTypeId::from_static(builtin::PARAGRAPH),
            None,
            ChildConversionPolicy::RejectIfDisallowed,
            &reg,
        )
        .unwrap_err()
        .code(),
        "SCH-CONVERSION-DISALLOWED"
    );

    // STR-INCOMPATIBLE-MERGE: merging paragraph with image
    let p_id = doc
        .insert_block(
            ParentId::Root,
            Some(img_id),
            NewBlock::paragraph("after image"),
            &reg,
            &mut ids,
        )
        .unwrap();
    assert_eq!(
        doc.merge_blocks(img_id, p_id, &reg).unwrap_err().code(),
        "STR-INCOMPATIBLE-MERGE"
    );

    // STR-MAX-DEPTH: build a chain of MAX_NESTING_DEPTH (32) toggles, reject depth 33
    let mut parent = ParentId::Root;
    for d in 1..=MAX_NESTING_DEPTH {
        let tid = doc
            .insert_block(
                parent,
                None,
                NewBlock {
                    id: None,
                    block_type: BlockTypeId::from_static(builtin::TOGGLE),
                    content: RichText::plain(format!("depth-{d}")),
                    properties: None,
                },
                &reg,
                &mut ids,
            )
            .unwrap();
        parent = ParentId::Block(tid);
    }
    assert_eq!(
        doc.insert_block(
            parent,
            None,
            NewBlock::paragraph("depth-33"),
            &reg,
            &mut ids,
        )
        .unwrap_err()
        .code(),
        "STR-MAX-DEPTH"
    );
    doc.validate(&reg).unwrap();

    // STR-INDEX-PARITY: corrupting derived index is detected by validate() and repaired by rebuild_indexes()
    doc.children_index = ChildrenIndex::new();
    assert_eq!(doc.validate(&reg).unwrap_err().code(), "STR-INDEX-PARITY");
    doc.rebuild_indexes();
    doc.validate(&reg).unwrap();
}

#[test]
fn targeted_validation_and_unretire_restore_preserve_invariants() {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("hello"),
            &reg,
            &mut ids,
        )
        .unwrap();
    let b2 = doc
        .insert_block(
            ParentId::Root,
            Some(b1),
            NewBlock::paragraph("world"),
            &reg,
            &mut ids,
        )
        .unwrap();

    doc.validate_targeted(&[b1, b2], &[ParentId::Root], &reg)
        .unwrap();

    let removed = doc.remove_block(b2, DeletePolicy::Cascade, &reg).unwrap();
    assert!(doc.was_block_deleted(b2));

    // Forward insert_positioned_block with unretire=false must reject retired ID.
    let err = doc
        .insert_positioned_block(removed[0].clone(), false, &reg)
        .unwrap_err();
    assert_eq!(err.code(), "ID-DUPLICATE-BLOCK");

    // Undo/restore with unretire=true reinstates the exact Block and clears deleted flag.
    doc.restore_block_unretired(removed[0].clone(), &reg)
        .unwrap();
    assert!(!doc.was_block_deleted(b2));
    doc.validate_targeted(&[b2], &[ParentId::Root], &reg)
        .unwrap();
    doc.validate(&reg).unwrap();
}
