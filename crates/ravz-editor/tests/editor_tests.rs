use ravz_doc::kernel::ChangeSet;
use ravz_doc::richtext::{FiniteF64, InlineAttrValue, InlineAttrs, Mark, MarkKind, RichText};
use ravz_doc::{
    builtin, decode_document, encode_document, BlockId, BlockRegistry, BlockTypeId,
    ChildConversionPolicy, Document, DocumentId, IdGenerator, NewBlock, ParentId, PropertyMap,
    PropertyValue, UnknownBlockPolicy,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::parse_extension_manifest;
use ravz_editor::*;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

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

#[derive(Clone, Debug)]
struct TestClock(Rc<Cell<u64>>);
impl TestClock {
    fn new(t: u64) -> Self {
        Self(Rc::new(Cell::new(t)))
    }
    fn advance(&self, delta: u64) {
        self.0.set(self.0.get() + delta);
    }
}
impl Clock for TestClock {
    fn now_millis(&self) -> u64 {
        self.0.get()
    }
}

struct RecordingSub {
    topics: SubscriberTopics,
    events: Arc<Mutex<Vec<ChangeSet>>>,
}
impl ChangeSubscriber for RecordingSub {
    fn topics(&self) -> SubscriberTopics {
        self.topics
    }
    fn on_change(&mut self, change_set: &ChangeSet) {
        self.events.lock().unwrap().push(change_set.clone());
    }
}

fn setup_engine() -> (EditorEngine<SeqIds, TestClock>, TestClock) {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let doc = Document::with_generator(&mut ids);
    let clock = TestClock::new(1000);
    let engine = EditorEngine::new(doc, reg, ids, clock.clone(), EditorConfig::default()).unwrap();
    (engine, clock)
}

#[test]
fn key_behavior_split_list_indent_outdent_backspace_and_type_conversion() {
    let (mut eng, _clk) = setup_engine();
    // Insert Heading 1 "Title" -> split mid-heading -> new block is Paragraph
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::HEADING),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "HelloWorld".to_owned(),
    })
    .unwrap();
    let h_id = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    eng.set_selection(Selection::Collapsed(TextPosition::new(h_id, 5)))
        .unwrap();
    eng.dispatch_command(Command::SplitBlockAtSelection)
        .unwrap();
    let p_id = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    assert_eq!(
        eng.document().block(p_id).unwrap().block_type.as_str(),
        builtin::PARAGRAPH
    );
    assert_eq!(
        eng.document().block(p_id).unwrap().content.to_plain_text(),
        "World"
    );

    // Backspace at offset 0 of Paragraph merges back into Heading
    eng.dispatch_command(Command::DeleteBackward).unwrap();
    assert_eq!(
        eng.state().selection,
        Selection::Collapsed(TextPosition::new(h_id, 5))
    );
    assert_eq!(
        eng.document().block(h_id).unwrap().content.to_plain_text(),
        "HelloWorld"
    );

    // Backspace at offset 0 of Heading converts Heading -> Paragraph in-place
    eng.set_selection(Selection::Collapsed(TextPosition::new(h_id, 0)))
        .unwrap();
    eng.dispatch_command(Command::DeleteBackward).unwrap();
    assert_eq!(
        eng.document().block(h_id).unwrap().block_type.as_str(),
        builtin::PARAGRAPH
    );

    // List item indent / empty nested Enter -> outdent / empty top-level Enter -> Paragraph
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::BULLET_LIST_ITEM),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "Parent Item".to_owned(),
    })
    .unwrap();
    let l1 = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    eng.dispatch_command(Command::SplitBlockAtSelection)
        .unwrap();
    let l2 = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    assert_eq!(
        eng.document().block(l2).unwrap().block_type.as_str(),
        builtin::BULLET_LIST_ITEM
    );
    eng.dispatch_command(Command::IndentBlock { block_id: l2 })
        .unwrap();
    assert_eq!(
        eng.document().block(l2).unwrap().parent_id,
        ParentId::Block(l1)
    );
    // Empty nested list item + Enter -> outdents to Root
    eng.dispatch_command(Command::SplitBlockAtSelection)
        .unwrap();
    assert_eq!(eng.document().block(l2).unwrap().parent_id, ParentId::Root);
    // Empty top-level list item + Enter -> converts to Paragraph
    eng.dispatch_command(Command::SplitBlockAtSelection)
        .unwrap();
    assert_eq!(
        eng.document().block(l2).unwrap().block_type.as_str(),
        builtin::PARAGRAPH
    );

    // Container -> Leaf ChangeBlockType with LiftToParent
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::TOGGLE),
        properties: None,
    })
    .unwrap();
    let tog = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    let sib_p = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    eng.dispatch_command(Command::MoveBlock {
        block_id: sib_p,
        new_parent: ParentId::Block(tog),
        after_sibling: None,
    })
    .unwrap();

    // RejectIfDisallowed must fail with SCH-CHILDREN-DISALLOWED
    let err = eng
        .dispatch_command(Command::ChangeBlockType {
            block_id: tog,
            new_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            new_properties: None,
            child_policy: ChildConversionPolicy::RejectIfDisallowed,
        })
        .unwrap_err();
    assert_eq!(err.code(), "SCH-CHILDREN-DISALLOWED");

    // LiftToParent succeeds and lifts `sib_p` to Root
    eng.dispatch_command(Command::ChangeBlockType {
        block_id: tog,
        new_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        new_properties: None,
        child_policy: ChildConversionPolicy::LiftToParent,
    })
    .unwrap();
    assert_eq!(
        eng.document().block(sib_p).unwrap().parent_id,
        ParentId::Root
    );
}

#[test]
fn cross_block_formatting_stored_marks_and_code_can_execute() {
    let (mut eng, _) = setup_engine();
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "First".to_owned(),
    })
    .unwrap();
    let b1 = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;

    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::DIVIDER),
        properties: None,
    })
    .unwrap();
    let div_id = match &eng.state().selection {
        Selection::Block(ids) => ids[0],
        _ => panic!("expected block selection on divider"),
    };

    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::CODE),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "let x = 1;".to_owned(),
    })
    .unwrap();
    let code_id = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    assert!(!eng.can_execute(&Command::ToggleMark {
        mark: MarkKind::Bold
    }));

    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "Last".to_owned(),
    })
    .unwrap();
    let b2 = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;

    // Cross-block Bold across b1 -> divider -> code -> b2 skips divider and code!
    eng.set_selection(Selection::TextRange {
        anchor: TextPosition::new(b1, 2),
        focus: TextPosition::new(b2, 3),
        direction: SelectionDirection::Forward,
    })
    .unwrap();
    let cs = eng
        .dispatch_command(Command::ToggleMark {
            mark: MarkKind::Bold,
        })
        .unwrap();
    assert!(!cs.updated_blocks.contains(&div_id));
    assert!(!cs.updated_blocks.contains(&code_id));
    assert!(cs.updated_blocks.contains(&b1));
    assert!(cs.updated_blocks.contains(&b2));
    assert!(range_has_mark_everywhere(
        TextPosition::new(b1, 2),
        TextPosition::new(b2, 3),
        MarkKind::Bold,
        eng.document(),
        &eng.state().registry,
    )
    .unwrap());

    // Collapsed stored_marks toggles without history entry
    let rev_before = eng.state().revision;
    let undo_before = eng.state().history.undo_len();
    eng.set_selection(Selection::Collapsed(TextPosition::new(b1, 0)))
        .unwrap();
    eng.dispatch_command(Command::ToggleMark {
        mark: MarkKind::Italic,
    })
    .unwrap();
    assert_eq!(eng.state().revision, rev_before);
    assert_eq!(eng.state().history.undo_len(), undo_before);
    assert!(eng.state().stored_marks.contains(&Mark::Italic));
}

#[test]
fn ime_composition_grapheme_delete_readonly_and_subscribers() {
    let (mut eng, clock) = setup_engine();
    let events = Arc::new(Mutex::new(Vec::new()));
    eng.subscribe(Box::new(RecordingSub {
        topics: SubscriberTopics {
            blocks: true,
            structure: false,
            selection: false,
            marks: false,
            history: false,
            composition: false,
        },
        events: Arc::clone(&events),
    }));

    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    let b1 = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    eng.dispatch_intent(InputIntent::InsertText {
        text: "مرحبا 👨‍👩‍👧‍👦".to_owned(),
    })
    .unwrap();

    // Grapheme-aware backward delete removes the entire 25-byte ZWJ family emoji in 1 press!
    eng.dispatch_intent(InputIntent::DeleteBackward {
        unit: DeleteUnit::Grapheme,
    })
    .unwrap();
    assert_eq!(
        eng.document().block(b1).unwrap().content.to_plain_text(),
        "مرحبا "
    );

    // Start -> Update (x3) -> Commit composition: zero intermediate doc/history mutations
    let rev_pre_comp = eng.state().revision;
    let hist_pre_comp = eng.state().history.undo_len();
    let block_events_before = events.lock().unwrap().len();

    let utf16_end = eng.document().block(b1).unwrap().content.len_utf16();
    eng.dispatch_intent(InputIntent::StartComposition {
        block_id: b1,
        offset_utf16: utf16_end,
    })
    .unwrap();
    for syllable in ["n", "ni", "nih"] {
        eng.dispatch_intent(InputIntent::UpdateComposition {
            text: syllable.to_owned(),
            selection_utf16: syllable.len(),
        })
        .unwrap();
    }
    assert_eq!(eng.state().revision, rev_pre_comp);
    assert_eq!(eng.state().history.undo_len(), hist_pre_comp);
    assert_eq!(events.lock().unwrap().len(), block_events_before);

    // External structural command during active composition -> CMP-ACTIVE-CONFLICT
    let conflict = eng
        .dispatch_command(Command::SplitBlockAtSelection)
        .unwrap_err();
    assert_eq!(conflict.code(), "CMP-ACTIVE-CONFLICT");

    // CommitComposition creates 1 clean undo step
    clock.advance(1000);
    eng.dispatch_intent(InputIntent::CommitComposition {
        final_text: "你好".to_owned(),
    })
    .unwrap();
    assert!(!eng.state().has_active_composition());
    assert_eq!(
        eng.document().block(b1).unwrap().content.to_plain_text(),
        "مرحبا 你好"
    );
    assert_eq!(eng.state().history.undo_len(), hist_pre_comp + 1);

    // Undo restores "مرحبا " cleanly; ReadOnly rejects edits with CMD-READ-ONLY
    eng.undo().unwrap();
    assert_eq!(
        eng.document().block(b1).unwrap().content.to_plain_text(),
        "مرحبا "
    );

    eng.set_mode(EditorMode::ReadOnly);
    let ro_err = eng
        .dispatch_intent(InputIntent::InsertText {
            text: "blocked".to_owned(),
        })
        .unwrap_err();
    assert_eq!(ro_err.code(), "CMD-READ-ONLY");
}

#[test]
fn paste_slice_and_two_step_backspace_before_divider() {
    let (mut eng, _) = setup_engine();
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::DIVIDER),
        properties: None,
    })
    .unwrap();
    let div_id = match &eng.state().selection {
        Selection::Block(ids) => ids[0],
        _ => panic!("expected divider block selection"),
    };

    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    let p_id = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    assert_eq!(
        eng.state().selection,
        Selection::Collapsed(TextPosition::new(p_id, 0))
    );

    // First Backspace selects Divider; second Backspace deletes Divider
    eng.dispatch_command(Command::DeleteBackward).unwrap();
    assert_eq!(eng.state().selection, Selection::Block(vec![div_id]));
    eng.dispatch_command(Command::DeleteBackward).unwrap();
    assert!(eng.document().block(div_id).is_none());

    // PasteSlice with unsafe link URI rejected with TXT-UNSAFE-URL before mutating
    let mut bad_props = PropertyMap::new();
    bad_props.insert(
        "uri".to_owned(),
        PropertyValue::String("javascript:alert(1)".to_owned()),
    );
    bad_props.insert("alt".to_owned(), PropertyValue::String("bad".to_owned()));
    let bad_slice = DocumentSlice::new(vec![SliceNode {
        block_type: BlockTypeId::from_static(builtin::IMAGE),
        content: RichText::empty(),
        properties: bad_props,
        children: Vec::new(),
    }]);
    let err = eng
        .dispatch_intent(InputIntent::PasteSlice { slice: bad_slice })
        .unwrap_err();
    assert_eq!(err.code(), "TXT-UNSAFE-URL");

    let _ = NewBlock::paragraph("unused");
}

#[derive(Debug)]
struct MetricValidator;
impl ravz_doc::PropertyValidator for MetricValidator {
    fn default_properties(&self) -> PropertyMap {
        let mut m = PropertyMap::new();
        m.insert("value".to_owned(), PropertyValue::Int(0));
        m
    }
    fn validate(&self, props: &PropertyMap) -> Result<(), ravz_doc::DocumentError> {
        match props.get("value") {
            Some(PropertyValue::Int(_)) => Ok(()),
            _ => Err(ravz_doc::DocumentError::InvalidProperty {
                type_id: "tally.metric".to_owned(),
                property: "value".to_owned(),
                reason: "integer value required",
            }),
        }
    }
}

#[derive(Debug)]
struct MetricExtension {
    loop_on_text: bool,
}
impl ravz_editor::plugins::Extension for MetricExtension {
    fn id(&self) -> &str {
        "tally.metric_ext"
    }
    fn register_blocks(&self, registry: &mut BlockRegistry) -> Result<(), ravz_doc::DocumentError> {
        registry.register(ravz_doc::BlockDefinition {
            type_id: BlockTypeId::from_static("tally.metric"),
            text_capability: ravz_doc::TextCapability::PlainText,
            child_constraint: ravz_doc::ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(MetricValidator),
        });
        Ok(())
    }
    fn custom_command_names(&self) -> Vec<String> {
        vec!["tally.insert_metric".to_owned()]
    }
    fn plan_custom_command(
        &self,
        name: &str,
        doc: &Document,
        _selection: &Selection,
        args: &PropertyMap,
        id_gen: &mut dyn IdGenerator,
    ) -> Option<Result<ravz_doc::kernel::TransactionPlan, String>> {
        if name != "tally.insert_metric" {
            return None;
        }
        let new_id = id_gen.next_block_id();
        let val = args.get("value").cloned().unwrap_or(PropertyValue::Int(42));
        let mut props = PropertyMap::new();
        props.insert("value".to_owned(), val);
        let after = doc.root_block_ids().last().copied();
        Some(Ok(ravz_doc::kernel::TransactionPlan::new(vec![
            ravz_doc::kernel::Operation::InsertBlock {
                parent: ParentId::Root,
                after_sibling: after,
                block: NewBlock {
                    id: Some(new_id),
                    block_type: BlockTypeId::from_static("tally.metric"),
                    content: RichText::plain("KPI"),
                    properties: Some(props),
                },
            },
        ])
        .with_selection(Selection::Collapsed(TextPosition::new(new_id, 3)))
        .force_new_group()))
    }
    fn normalize_transaction(
        &self,
        _doc: &Document,
        touched_blocks: &[BlockId],
    ) -> Vec<ravz_doc::kernel::Operation> {
        if !self.loop_on_text {
            return Vec::new();
        }
        touched_blocks
            .first()
            .map(|&id| {
                vec![ravz_doc::kernel::Operation::InsertText {
                    block_id: id,
                    offset: 0,
                    text: "!".to_owned(),
                    marks: ravz_doc::richtext::MarkSet::new(),
                }]
            })
            .unwrap_or_default()
    }
}

fn setup_engine_with_extensions(
    exts: Vec<Box<dyn ravz_editor::plugins::Extension>>,
) -> (EditorEngine<SeqIds, TestClock>, TestClock) {
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(1);
    let doc = Document::with_generator(&mut ids);
    let clock = TestClock::new(1000);
    let engine = EditorEngine::new_with_extensions(
        doc,
        reg,
        exts,
        ids,
        clock.clone(),
        EditorConfig::default(),
    )
    .unwrap();
    (engine, clock)
}

#[test]
fn custom_extension_block_command_undo_redo_and_normalize_loop_rollback() {
    let (mut eng, _) = setup_engine_with_extensions(vec![Box::new(MetricExtension {
        loop_on_text: false,
    })]);

    // Registry is sealed post-init: late registration must fail with EXT-REG-SEALED.
    let sealed_err = eng
        .register_extension(Box::new(MetricExtension {
            loop_on_text: false,
        }))
        .unwrap_err();
    assert_eq!(sealed_err.code(), "EXT-REG-SEALED");

    let mut args = PropertyMap::new();
    args.insert("value".to_owned(), PropertyValue::Int(99));
    let cmd = Command::Custom {
        name: "tally.insert_metric".to_owned(),
        args,
    };
    assert!(eng.can_execute(&cmd));
    eng.dispatch_command(cmd).unwrap();
    let metric_id = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    assert_eq!(
        eng.document().block(metric_id).unwrap().block_type.as_str(),
        "tally.metric"
    );
    assert_eq!(
        eng.document()
            .block(metric_id)
            .unwrap()
            .properties
            .get("value"),
        Some(&PropertyValue::Int(99))
    );

    // Undo and Redo custom block cleanly
    eng.undo().unwrap();
    assert!(eng.document().block(metric_id).is_none());
    eng.redo().unwrap();
    assert!(eng.document().block(metric_id).is_some());

    // Loop normalizer triggers EXT-NORMALIZE-LOOP and rolls back atomically
    let (mut eng_loop, _) =
        setup_engine_with_extensions(vec![Box::new(MetricExtension { loop_on_text: true })]);
    eng_loop
        .dispatch_command(Command::InsertBlockAfter {
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            properties: None,
        })
        .ok();
    assert_eq!(eng_loop.document().block_count(), 0);
    let err = eng_loop
        .dispatch_command(Command::InsertBlockAfter {
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            properties: None,
        })
        .unwrap_err();
    assert_eq!(err.code(), "EXT-NORMALIZE-LOOP");
}

#[test]
fn declarative_manifest_inline_node_update_props_and_preserve_inert_roundtrip() {
    let raw_manifest = r#"{
        "extensionAbiVersion": 1,
        "blocks": [
            {
                "typeId": "tally.metric_card",
                "textCapability": "PlainText",
                "childConstraint": { "mode": "Disallowed" },
                "properties": [
                    { "name": "score", "kind": "float", "required": true, "min": 0.0 },
                    { "name": "trend", "kind": "enum", "allowed": ["up", "down"], "default": "up" }
                ]
            }
        ],
        "inlines": [
            {
                "kind": "tally.mention",
                "attributes": [
                    { "name": "userId", "kind": "string", "required": true },
                    { "name": "handle", "kind": "string", "required": true }
                ]
            }
        ],
        "commands": [
            {
                "id": "tally.insert_card",
                "action": {
                    "type": "InsertBlockAfter",
                    "blockType": "tally.metric_card",
                    "properties": { "score": 9.5 }
                }
            }
        ]
    }"#;
    let manifest = parse_extension_manifest(raw_manifest).unwrap();
    let reg = BlockRegistry::with_builtins();
    let mut ids = SeqIds(200);
    let mut doc = Document::with_generator(&mut ids);
    let p_id = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Hi "),
            &reg,
            &mut ids,
        )
        .unwrap();
    let mut eng = EditorEngine::new_with_manifest(
        doc,
        reg,
        &manifest,
        ids,
        TestClock::new(1000),
        EditorConfig::default(),
    )
    .unwrap();

    // Dispatch InsertInlineNode -> single U+FFFC (1 UTF-16 code unit).
    let p_end = eng.document().block(p_id).unwrap().content.len_utf8();
    eng.set_selection(Selection::Collapsed(TextPosition::new(p_id, p_end)))
        .unwrap();
    let mut attrs = InlineAttrs::new();
    attrs.insert(
        "userId".to_owned(),
        InlineAttrValue::String("u-42".to_owned()),
    );
    attrs.insert(
        "handle".to_owned(),
        InlineAttrValue::String("@ada".to_owned()),
    );
    eng.dispatch_command(Command::InsertInlineNode {
        kind: "tally.mention".to_owned(),
        attrs,
    })
    .unwrap();
    let content = &eng.document().block(p_id).unwrap().content;
    assert_eq!(content.len_utf16(), 4); // "Hi " (3) + mention (1)
    assert_eq!(
        eng.document().block(p_id).unwrap().content.to_plain_text(),
        "Hi \u{fffc}"
    );

    // Undo & Redo inline node cleanly.
    eng.undo().unwrap();
    assert_eq!(eng.document().block(p_id).unwrap().content.len_utf16(), 3);
    eng.redo().unwrap();
    assert_eq!(eng.document().block(p_id).unwrap().content.len_utf16(), 4);

    // Execute declarative custom command inserting tally.metric_card + partial UpdateBlockProperties.
    eng.dispatch_command(Command::Custom {
        name: "tally.insert_card".to_owned(),
        args: PropertyMap::new(),
    })
    .unwrap();
    let card_id = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    assert_eq!(
        eng.document()
            .block(card_id)
            .unwrap()
            .properties
            .get("trend"),
        Some(&PropertyValue::String("up".to_owned()))
    );
    let mut patch = PropertyMap::new();
    patch.insert(
        "score".to_owned(),
        PropertyValue::Float(FiniteF64::new(12.25).unwrap()),
    );
    patch.insert("trend".to_owned(), PropertyValue::String("down".to_owned()));
    eng.dispatch_command(Command::UpdateBlockProperties {
        block_id: card_id,
        patch,
    })
    .unwrap();
    assert_eq!(
        eng.document()
            .block(card_id)
            .unwrap()
            .properties
            .get("trend"),
        Some(&PropertyValue::String("down".to_owned()))
    );
    eng.undo().unwrap();
    assert_eq!(
        eng.document()
            .block(card_id)
            .unwrap()
            .properties
            .get("trend"),
        Some(&PropertyValue::String("up".to_owned()))
    );

    // Export document containing custom block + inline node, then decode in a bare registry:
    // Reject (default) rejects custom block; PreserveInert preserves custom block round-trip.
    let exported = encode_document(eng.document()).unwrap();
    let strict_reg = BlockRegistry::with_builtins();
    assert!(decode_document(&exported, &strict_reg).is_err());

    let mut inert_reg = BlockRegistry::with_builtins();
    inert_reg.set_unknown_block_policy(UnknownBlockPolicy::PreserveInert);
    let decoded = decode_document(&exported, &inert_reg).unwrap();
    assert_eq!(decoded.block_count(), eng.document().block_count());
    let rt = encode_document(&decoded).unwrap();
    assert_eq!(rt, exported);
}

#[test]
fn replace_document_and_extract_selection_slice() {
    let (mut eng, _) = setup_engine();
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "Alpha Beta".to_owned(),
    })
    .unwrap();
    let b1 = eng
        .state()
        .selection
        .focus_text_position()
        .unwrap()
        .block_id;
    eng.set_selection(Selection::TextRange {
        anchor: TextPosition::new(b1, 0),
        focus: TextPosition::new(b1, 5),
        direction: SelectionDirection::Forward,
    })
    .unwrap();

    let slice = eng.extract_selection_slice().unwrap();
    assert_eq!(slice.nodes.len(), 1);
    assert_eq!(slice.nodes[0].content.to_plain_text(), "Alpha");

    // Replace with a fresh document resets history and emits inserted/deleted ChangeSet.
    let mut fresh_ids = SeqIds(900);
    let mut new_doc = Document::with_generator(&mut fresh_ids);
    let nb_id = new_doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Loaded doc"),
            &eng.state().registry,
            &mut fresh_ids,
        )
        .unwrap();
    let cs = eng.replace_document(new_doc).unwrap();
    assert_eq!(cs.deleted_blocks, vec![b1]);
    assert_eq!(cs.inserted_blocks, vec![nb_id]);
    assert!(!eng.state().history.can_undo());
    assert_eq!(
        eng.state().selection,
        Selection::Collapsed(TextPosition::new(nb_id, 0))
    );
}

#[test]
fn rc05_rc06_colors_highlights_active_partial_marks_and_new_builtins() {
    let (mut eng, _) = setup_engine();
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "Hello World".to_owned(),
    })
    .unwrap();
    let b1 = eng.document().root_block_ids()[0];

    // Apply Bold + TextColor on "Hello" (0..5)
    eng.set_selection(Selection::TextRange {
        anchor: TextPosition::new(b1, 0),
        focus: TextPosition::new(b1, 5),
        direction: SelectionDirection::Forward,
    })
    .unwrap();
    let rev_after_sel = eng.state().revision;
    eng.dispatch_command(Command::ToggleMark {
        mark: MarkKind::Bold,
    })
    .unwrap();
    eng.dispatch_command(Command::ApplyMark {
        mark: Mark::text_color("#0F766E").unwrap(),
    })
    .unwrap();
    eng.dispatch_command(Command::ApplyMark {
        mark: Mark::highlight("amber").unwrap(),
    })
    .unwrap();
    assert!(eng.state().revision > rev_after_sel);

    // Unsafe CSS injection color rejected!
    assert!(Mark::text_color("red; background:url(x)").is_err());

    // Selecting "Hello" (0..5) reports Bold, TextColor, Highlight in active_marks!
    let (active, partial) = ravz_editor::resolve_selection_marks(
        &eng.state().selection,
        &eng.state().stored_marks,
        eng.document(),
        &eng.state().registry,
    );
    assert!(active.contains_kind(MarkKind::Bold));
    assert!(active.contains_kind(MarkKind::TextColor));
    assert!(active.contains_kind(MarkKind::Highlight));
    assert!(partial.is_empty());

    // Selecting "Hello World" (0..11) reports Bold/Color/Highlight as PARTIAL marks, not active!
    let rev_before_range = eng.state().revision;
    let sel_cs = eng
        .set_selection(Selection::TextRange {
            anchor: TextPosition::new(b1, 0),
            focus: TextPosition::new(b1, 11),
            direction: SelectionDirection::Forward,
        })
        .unwrap();
    assert_eq!(
        eng.state().revision,
        rev_before_range,
        "Selection change MUST NOT increment revision"
    );
    assert!(!sel_cs.has_document_changes());
    assert_eq!(sel_cs.kind, ravz_doc::kernel::TransactionKind::StateOnly);

    let (active_wide, partial_wide) = ravz_editor::resolve_selection_marks(
        &eng.state().selection,
        &eng.state().stored_marks,
        eng.document(),
        &eng.state().registry,
    );
    assert!(active_wide.is_empty());
    assert!(partial_wide.contains_kind(MarkKind::Bold));
    assert!(partial_wide.contains_kind(MarkKind::TextColor));

    // Built-in core.bookmark, core.table, and inline.mention round-trip cleanly
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::BOOKMARK),
        properties: None,
    })
    .unwrap();
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::TABLE),
        properties: None,
    })
    .unwrap();
    eng.set_selection(Selection::Collapsed(TextPosition::new(b1, 11)))
        .unwrap();
    let mut mention_attrs = InlineAttrs::new();
    mention_attrs.insert(
        "id".to_owned(),
        InlineAttrValue::String("user-ada".to_owned()),
    );
    mention_attrs.insert(
        "label".to_owned(),
        InlineAttrValue::String("@Ada Lovelace".to_owned()),
    );
    mention_attrs.insert(
        "entity_type".to_owned(),
        InlineAttrValue::String("user".to_owned()),
    );
    eng.dispatch_command(Command::InsertInlineNode {
        kind: builtin::INLINE_MENTION.to_owned(),
        attrs: mention_attrs,
    })
    .unwrap();

    let json = encode_document(eng.document()).unwrap();
    let decoded = decode_document(&json, &eng.state().registry).unwrap();
    assert_eq!(encode_document(&decoded).unwrap(), json);
}

#[test]
fn rc04_rc14_structural_multi_block_slash_metadata_and_last_block_safety() {
    let (mut eng, _) = setup_engine();
    for label in ["First", "Second", "Third"] {
        eng.dispatch_command(Command::InsertBlockAfter {
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            properties: None,
        })
        .unwrap();
        eng.dispatch_command(Command::InsertText {
            text: label.to_owned(),
        })
        .unwrap();
    }
    let roots = eng.document().root_block_ids().to_vec();
    assert_eq!(roots.len(), 3);

    // Update document title metadata + undo/redo
    let mut meta_patch = PropertyMap::new();
    meta_patch.insert(
        "title".to_owned(),
        PropertyValue::String("Q4 Engineering Spec".to_owned()),
    );
    let meta_cs = eng
        .dispatch_command(Command::UpdateDocumentMetadata { patch: meta_patch })
        .unwrap();
    assert_eq!(
        meta_cs.kind,
        ravz_doc::kernel::TransactionKind::MetadataUpdate
    );
    assert!(meta_cs.has_document_changes());
    assert_eq!(
        eng.document().metadata.attributes.get("title"),
        Some(&PropertyValue::String("Q4 Engineering Spec".to_owned()))
    );
    eng.undo().unwrap();
    assert!(!eng.document().metadata.attributes.contains_key("title"));
    eng.redo().unwrap();
    assert_eq!(
        eng.document().metadata.attributes.get("title"),
        Some(&PropertyValue::String("Q4 Engineering Spec".to_owned()))
    );

    // MoveBlocks: move [Second, Third] before First in ONE atomic undoable transaction
    let move_cs = eng
        .dispatch_command(Command::MoveBlocks {
            block_ids: vec![roots[1], roots[2]],
            new_parent: ParentId::Root,
            after_sibling: None,
        })
        .unwrap();
    assert_eq!(move_cs.kind, ravz_doc::kernel::TransactionKind::BlockMove);
    assert_eq!(
        eng.document().root_block_ids(),
        &[roots[1], roots[2], roots[0]]
    );
    eng.undo().unwrap();
    assert_eq!(eng.document().root_block_ids(), &roots[..]);

    // DuplicateBlocks: duplicate [First, Second] -> [First, Second, First', Second', Third]
    eng.dispatch_command(Command::DuplicateBlocks {
        block_ids: vec![roots[0], roots[1]],
    })
    .unwrap();
    assert_eq!(eng.document().root_block_ids().len(), 5);
    assert_eq!(
        eng.document()
            .block(eng.document().root_block_ids()[2])
            .unwrap()
            .content
            .to_plain_text(),
        "First"
    );
    assert_eq!(
        eng.document()
            .block(eng.document().root_block_ids()[3])
            .unwrap()
            .content
            .to_plain_text(),
        "Second"
    );
    eng.undo().unwrap();
    assert_eq!(eng.document().root_block_ids().len(), 3);

    // Slash command in empty `/h2` paragraph transforms in-place with ZERO orphan paragraphs!
    eng.dispatch_command(Command::InsertBlockAfter {
        block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
        properties: None,
    })
    .unwrap();
    let slash_blk = *eng.document().root_block_ids().last().unwrap();
    eng.dispatch_command(Command::InsertText {
        text: "/h2".to_owned(),
    })
    .unwrap();
    let mut h2_props = PropertyMap::new();
    h2_props.insert("level".to_owned(), PropertyValue::Int(2));
    eng.dispatch_command(Command::ExecuteSlashCommand {
        block_id: slash_blk,
        slash_start_utf16: 0,
        slash_end_utf16: 3,
        block_type: Some(BlockTypeId::from_static(builtin::HEADING)),
        properties: Some(h2_props),
        custom_command: None,
        custom_args: PropertyMap::new(),
    })
    .unwrap();
    assert_eq!(eng.document().root_block_ids().len(), 4);
    assert_eq!(
        eng.document().block(slash_blk).unwrap().block_type.as_str(),
        builtin::HEADING
    );
    assert_eq!(
        eng.document()
            .block(slash_blk)
            .unwrap()
            .content
            .to_plain_text(),
        ""
    );

    // RC-14: Deleting ALL root blocks atomically leaves 1 fresh editable paragraph!
    let all_ids = eng.document().root_block_ids().to_vec();
    eng.dispatch_command(Command::DeleteBlocks { block_ids: all_ids })
        .unwrap();
    assert_eq!(eng.document().root_block_ids().len(), 1);
    let survivor = eng.document().root_block_ids()[0];
    assert_eq!(
        eng.document().block(survivor).unwrap().block_type.as_str(),
        builtin::PARAGRAPH
    );
    assert_eq!(
        eng.state().selection,
        Selection::Collapsed(TextPosition::new(survivor, 0))
    );
}
