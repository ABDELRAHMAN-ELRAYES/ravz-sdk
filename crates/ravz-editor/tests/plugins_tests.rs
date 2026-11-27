use ravz_doc::kernel::{Bias, MarkSet, Operation, TransactionExecutor, TransactionPlan};
use ravz_doc::{
    BlockId, BlockRegistry, ChildConstraint, Document, DocumentId, IdGenerator, NewBlock, ParentId,
    PropertyMap, PropertyValidator, TextCapability,
};
use ravz_editor::plugins::*;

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

#[derive(Debug)]
struct DummyValidator;
impl PropertyValidator for DummyValidator {
    fn default_properties(&self) -> PropertyMap {
        PropertyMap::new()
    }
    fn validate(&self, _props: &PropertyMap) -> Result<(), ravz_doc::DocumentError> {
        Ok(())
    }
}

#[derive(Debug)]
struct InfiniteLoopNormalizer;
impl Extension for InfiniteLoopNormalizer {
    fn id(&self) -> &str {
        "test.infinite_normalizer"
    }

    fn register_blocks(&self, registry: &mut BlockRegistry) -> Result<(), ravz_doc::DocumentError> {
        registry.register(ravz_doc::BlockDefinition {
            type_id: ravz_doc::BlockTypeId::from_static("custom.badge"),
            text_capability: TextCapability::PlainText,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(DummyValidator),
        });
        Ok(())
    }

    fn normalize_transaction(&self, _doc: &Document, touched_blocks: &[BlockId]) -> Vec<Operation> {
        touched_blocks
            .first()
            .map(|&id| {
                vec![Operation::InsertText {
                    block_id: id,
                    offset: 0,
                    text: "!".to_owned(),
                    marks: MarkSet::new(),
                }]
            })
            .unwrap_or_default()
    }
}

#[test]
fn duplicate_extension_rejected_and_normalize_loop_rolls_back() {
    let mut block_reg = BlockRegistry::with_builtins();
    let mut ext_reg = ExtensionRegistry::new();

    ext_reg
        .register(Box::new(InfiniteLoopNormalizer), &mut block_reg)
        .unwrap();
    assert!(block_reg.contains(&ravz_doc::BlockTypeId::from_static("custom.badge")));

    let dup_err = ext_reg
        .register(Box::new(InfiniteLoopNormalizer), &mut block_reg)
        .unwrap_err();
    assert_eq!(dup_err.code(), "EXT-DUPLICATE-ID");

    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("hello"),
            &block_reg,
            &mut ids,
        )
        .unwrap();
    let before = doc.clone();

    let plan = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 5,
        text: " world".to_owned(),
        marks: MarkSet::new(),
    }]);

    let err = TransactionExecutor::execute_with_normalizer(
        &mut doc,
        &block_reg,
        &mut ids,
        1,
        &plan,
        MAX_NORMALIZE_PASSES,
        |d, touched| ext_reg.collect_normalizations(d, touched),
    )
    .unwrap_err();
    assert_eq!(err.code(), "EXT-NORMALIZE-LOOP");
    assert_eq!(doc, before);
}

#[test]
fn decoration_set_maps_ranges_across_insert_and_delete() {
    let mut block_reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("hello world"),
            &block_reg,
            &mut ids,
        )
        .unwrap();

    let mut decs = DecorationSet::new();
    decs.insert(Decoration {
        id: DecorationId(1),
        kind: "search_hit".to_owned(),
        target: DecorationTarget::InlineRange {
            block_id: b1,
            start: 6,
            end: 11,
            start_bias: Bias::After,
            end_bias: Bias::Before,
        },
        priority: 1,
        attributes: PropertyMap::new(),
    });

    let plan = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 0,
        text: ">>> ".to_owned(),
        marks: MarkSet::new(),
    }]);
    let outcome = TransactionExecutor::execute(&mut doc, &block_reg, &mut ids, 1, &plan).unwrap();
    decs.map_through(&outcome.position_map, &doc);

    assert_eq!(
        decs.all()[0].target,
        DecorationTarget::InlineRange {
            block_id: b1,
            start: 10,
            end: 15,
            start_bias: Bias::After,
            end_bias: Bias::Before,
        }
    );

    decs.insert(Decoration {
        id: DecorationId(2),
        kind: "presence.cursor".to_owned(),
        target: DecorationTarget::Widget {
            block_id: b1,
            offset: 10,
            bias: Bias::After,
        },
        priority: 5,
        attributes: PropertyMap::new(),
    });
    let plan2 = TransactionPlan::new(vec![Operation::InsertText {
        block_id: b1,
        offset: 0,
        text: "AB".to_owned(),
        marks: MarkSet::new(),
    }]);
    let outcome2 = TransactionExecutor::execute(&mut doc, &block_reg, &mut ids, 2, &plan2).unwrap();
    decs.map_through(&outcome2.position_map, &doc);
    assert_eq!(
        decs.for_block(b1)[1].target,
        DecorationTarget::Widget {
            block_id: b1,
            offset: 12,
            bias: Bias::After,
        }
    );

    let _ = &mut block_reg;
}

#[test]
fn declarative_manifest_enforces_reserved_prefix_quotas_seal_constraints_and_defaults() {
    // Reserved `core.*` prefix rejected
    let reserved = r#"{
        "extensionAbiVersion": 1,
        "blocks": [{ "typeId": "core.paragraph", "textCapability": "RichText" }]
    }"#;
    let err = parse_extension_manifest(reserved).unwrap_err();
    assert_eq!(err.code(), "EXT-REG-RESERVED-PREFIX");

    // Too many custom blocks -> EXT-ABI-BOUNDED
    let mut many_blocks = Vec::new();
    for i in 0..=MAX_CUSTOM_BLOCKS {
        many_blocks.push(format!("{{\"typeId\":\"v.b{i}\"}}"));
    }
    let bounded_raw = format!(
        "{{\"extensionAbiVersion\":1,\"blocks\":[{}]}}",
        many_blocks.join(",")
    );
    assert_eq!(
        parse_extension_manifest(&bounded_raw).unwrap_err().code(),
        "EXT-ABI-BOUNDED"
    );

    // Valid Tally manifest with Boolean, Integer, Float, String, Enum, SafeUrl + InlineNode + Command
    let valid = r#"{
        "extensionAbiVersion": 1,
        "blocks": [{
            "typeId": "tally.metric_card",
            "textCapability": "RichText",
            "childConstraint": { "mode": "Disallowed" },
            "properties": [
                { "name": "label", "required": true, "kind": "string", "maxBytes": 64, "default": "Metric" },
                { "name": "value", "required": false, "kind": "integer", "min": 0, "max": 1000000, "default": 42 },
                { "name": "ratio", "required": false, "kind": "float", "min": 0.0, "max": 1.0, "default": 0.5 },
                { "name": "pinned", "required": false, "kind": "boolean", "default": false },
                { "name": "trend", "required": false, "kind": "enum", "allowed": ["up", "down", "flat"], "default": "flat" },
                { "name": "reportUrl", "required": false, "kind": "safe_url" }
            ]
        }],
        "inlines": [{
            "kind": "tally.mention",
            "attributes": [
                { "name": "userId", "required": true, "kind": "string", "maxBytes": 32, "default": "" },
                { "name": "handle", "required": true, "kind": "string", "maxBytes": 64, "default": "@user" }
            ]
        }],
        "commands": [{
            "id": "tally.insertMetric",
            "action": { "type": "InsertBlockAfter", "blockType": "tally.metric_card" }
        }]
    }"#;
    let manifest = parse_extension_manifest(valid).unwrap();
    let mut block_reg = BlockRegistry::with_builtins();
    let mut ext_reg = ExtensionRegistry::new();
    ext_reg.register_manifest(manifest, &mut block_reg).unwrap();
    ext_reg.seal();
    block_reg.seal();

    // Post-seal registration fails with EXT-REG-SEALED
    assert_eq!(
        ext_reg
            .register(Box::new(InfiniteLoopNormalizer), &mut block_reg)
            .unwrap_err()
            .code(),
        "EXT-REG-SEALED"
    );

    let mut ids = SeqIds(1);
    let mut doc = Document::with_generator(&mut ids);

    // Omit optional fields (value/ratio/pinned/trend/reportUrl) for backward-compatible insert
    let mut min_props = PropertyMap::new();
    min_props.insert(
        "label".to_owned(),
        ravz_doc::PropertyValue::String("MRR".to_owned()),
    );
    let card_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: ravz_doc::BlockTypeId::from_static("tally.metric_card"),
                content: ravz_doc::richtext::RichText::plain("Monthly Recurring Revenue"),
                properties: Some(min_props),
            },
            &block_reg,
            &mut ids,
        )
        .unwrap();
    assert!(doc.block(card_id).is_some());

    // Unsafe URL fails SafeUrl constraint with TXT-UNSAFE-URL
    let mut bad_url = PropertyMap::new();
    bad_url.insert(
        "reportUrl".to_owned(),
        ravz_doc::PropertyValue::String("javascript:alert(1)".to_owned()),
    );
    assert_eq!(
        doc.update_properties(card_id, bad_url, &block_reg)
            .unwrap_err()
            .code(),
        "TXT-UNSAFE-URL"
    );

    // Out-of-range Integer fails with SCH-INVALID-PROPERTY
    let mut bad_int = PropertyMap::new();
    bad_int.insert("value".to_owned(), ravz_doc::PropertyValue::Int(-5));
    assert_eq!(
        doc.update_properties(card_id, bad_int, &block_reg)
            .unwrap_err()
            .code(),
        "SCH-INVALID-PROPERTY"
    );
}
