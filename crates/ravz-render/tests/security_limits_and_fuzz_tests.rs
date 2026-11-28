//! Security, resource limits (`REN-019`..`REN-028`), deep-tree iterative `Drop` on a 256 KiB stack,
//! `catch_unwind` mid-update session atomicity fault injection, hostile-input corpus execution, and
//! structured fuzz harness driver (`§16`, `§18.3`).

#[path = "../fuzz/targets.rs"]
mod fuzz_targets;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ravz_doc::kernel::{Bias, Selection, SelectionDirection, TextPosition};
use ravz_doc::richtext::{InlineSegment, Mark, MarkSet, RichText};
use ravz_doc::{
    builtin, codes, parse_json_bounded, AtomicCancellationToken, BlockDefinition, BlockId,
    BlockRegistry, BlockTypeId, ChildConstraint, CodecLimits, Document, Meter, NewBlock, ParentId,
    PropertyMap, PropertyValidator, PropertyValue, SeededIdGenerator, TextCapability,
    UnknownBlockPolicy,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::{Decoration, DecorationId, DecorationSet, DecorationTarget};
use ravz_editor::{EditorConfig, EditorEngine, EditorMode, InputIntent};

use ravz_render::{
    apply_patches, build_full, encode_render_tree_canonical, project_decorations,
    segments_for_block, BlockNode, BlockNodeHandle, FixedPx, LogicalRect, OffsetUnit, PatchOp,
    ReferenceRenderer, RenderConfig, RenderEpoch, RenderInput, RenderLimits, RenderSession,
    SelectionEndpoint, SelectionView, SizePolicy, ThemeMode, TreeContext, ViewClass, ViewRegistry,
    ViewRegistryBuilder, VisualDirection,
};

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

#[derive(Debug)]
struct AnyProps;
impl PropertyValidator for AnyProps {
    fn default_properties(&self) -> PropertyMap {
        PropertyMap::new()
    }
    fn validate(&self, _: &PropertyMap) -> Result<(), ravz_doc::DocumentError> {
        Ok(())
    }
}

#[derive(Debug)]
struct FixedClock;
impl Clock for FixedClock {
    fn now_millis(&self) -> u64 {
        100
    }
}

#[test]
fn iterative_drop_of_deep_render_tree_succeeds_on_small_256kib_stack() {
    // Construct a 3,000-level deep RenderTree directly on heap and drop it inside a 256 KiB stack thread!
    let handle = std::thread::Builder::new()
        .name("small-stack-drop".to_owned())
        .stack_size(256 * 1024)
        .spawn(|| {
            let schema = BlockRegistry::with_builtins();
            let views = ViewRegistry::with_builtins(&schema).unwrap();
            let mut ids = SeededIdGenerator::new(1, 1);
            let mut doc = Document::with_generator(&mut ids);
            let b1 = doc
                .insert_block(
                    ParentId::Root,
                    None,
                    NewBlock::paragraph("leaf"),
                    &schema,
                    &mut ids,
                )
                .unwrap();

            let cfg = RenderConfig::default();
            let decs = DecorationSet::new();
            let input = RenderInput {
                doc: &doc,
                schema: &schema,
                views: &views,
                selection: &Selection::None,
                editor_mode: EditorMode::Editable,
                composition: None,
                decorations: &decs,
                theme_mode: ThemeMode::Light,
                toggle_states: None,
                unknown_marks: None,
                cancel: None,
            };
            let mut meter = Meter::new(cfg.limits.to_doc_limits());
            let (base_tree, _) = build_full(&input, &cfg, &mut meter).unwrap();
            let template: BlockNode = base_tree.find_block(b1).unwrap().as_ref().clone();

            let mut cur: BlockNodeHandle = Arc::new(template.clone());
            for depth in 1..=3_000u128 {
                let mut parent = template.clone();
                parent.id = BlockId::new(depth + 100).unwrap();
                parent.children = vec![cur];
                cur = Arc::new(parent);
            }
            let deep_tree = ravz_render::RenderTree {
                epoch: RenderEpoch::new(1),
                root: vec![cur],
                context: TreeContext::default(),
            };
            drop(deep_tree);
        })
        .unwrap();
    handle
        .join()
        .expect("deep RenderTree drop must not overflow 256 KiB stack");
}

#[test]
fn fault_injection_mid_update_leaves_render_session_completely_unchanged_and_reset_recovers() {
    let schema = BlockRegistry::with_builtins();
    let views = Arc::new(ViewRegistry::with_builtins(&schema).unwrap());
    let mut ids = SeededIdGenerator::new(2, 2);
    let mut doc = Document::with_generator(&mut ids);
    let _ = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("Before fault"),
            &schema,
            &mut ids,
        )
        .unwrap();

    let mut engine = EditorEngine::new(
        doc,
        schema,
        SeededIdGenerator::new(3, 3),
        FixedClock,
        EditorConfig::default(),
    )
    .unwrap();

    let cfg = RenderConfig::default();
    let mut session = RenderSession::new(cfg, Arc::clone(&views));
    let r0 = session
        .reset(&RenderInput::from_editor_state(
            engine.state(),
            &views,
            ThemeMode::Light,
        ))
        .unwrap();
    let epoch_before = session.current_epoch();
    let tree_json_before = encode_render_tree_canonical(session.current_tree().unwrap());
    assert_eq!(r0.to_epoch, RenderEpoch::new(1));

    let cs = engine
        .dispatch_intent(InputIntent::InsertText {
            text: "Mutated ".to_owned(),
        })
        .unwrap();

    session.arm_fault_injection_mid_update();
    let panic_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let input = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
        let _ = session.update(&input, &[&cs]);
    }));
    assert!(panic_res.is_err(), "fault injection should unwind");

    // Session state is 100% untouched!
    assert_eq!(session.current_epoch(), epoch_before);
    assert_eq!(
        encode_render_tree_canonical(session.current_tree().unwrap()),
        tree_json_before
    );

    // Subsequent update with `[&cs]` (or reset) succeeds cleanly!
    let recovered = session
        .update(
            &RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light),
            &[&cs],
        )
        .unwrap();
    assert_eq!(recovered.from_epoch, RenderEpoch::new(1));
    assert_eq!(recovered.to_epoch, RenderEpoch::new(2));
}

#[test]
fn every_render_limit_ren_019_through_ren_028_and_cancellation_trips_cleanly_without_partial_state()
{
    let mut schema = BlockRegistry::with_builtins();
    let isl_kind = BlockTypeId::new("vendor.big_island").unwrap();
    schema
        .register_custom(BlockDefinition {
            type_id: isl_kind.clone(),
            text_capability: TextCapability::None,
            child_constraint: ChildConstraint::Disallowed,
            convertible_to: Vec::new(),
            validator: Box::new(AnyProps),
        })
        .unwrap();

    let mut vb = ViewRegistryBuilder::with_builtins().unwrap();
    vb.register(ViewRegistry::island_spec_for_custom(
        isl_kind.clone(),
        "Island fallback",
        None,
        SizePolicy::Intrinsic,
    ))
    .unwrap();
    let views = Arc::new(vb.build(&schema).unwrap());

    let mut ids = SeededIdGenerator::new(10, 20);
    let mut doc = Document::with_generator(&mut ids);
    let tog = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TOGGLE),
                content: RichText::from_segments(vec![
                    InlineSegment::Text {
                        text: "run1".to_owned(),
                        marks: MarkSet::new(),
                    },
                    InlineSegment::Text {
                        text: "run2".to_owned(),
                        marks: MarkSet::from_marks([Mark::Bold]).unwrap(),
                    },
                    InlineSegment::Text {
                        text: "run3".to_owned(),
                        marks: MarkSet::from_marks([Mark::Italic]).unwrap(),
                    },
                ])
                .unwrap(),
                properties: Some({
                    let mut m = PropertyMap::new();
                    m.insert("collapsed_default".to_owned(), PropertyValue::Bool(false));
                    m
                }),
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    let child = doc
        .insert_block(
            ParentId::Block(tog),
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::CODE),
                content: RichText::plain("fn main() {}"),
                properties: Some({
                    let mut m = PropertyMap::new();
                    m.insert(
                        "language".to_owned(),
                        PropertyValue::String("rust_lang_identifier_long".to_owned()),
                    );
                    m
                }),
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    let isl_id = doc
        .insert_block(
            ParentId::Root,
            Some(tog),
            NewBlock {
                id: None,
                block_type: isl_kind,
                content: RichText::empty(),
                properties: Some({
                    let mut m = PropertyMap::new();
                    m.insert("payload".to_owned(), PropertyValue::String("x".repeat(200)));
                    m
                }),
            },
            &schema,
            &mut ids,
        )
        .unwrap();

    let empty_decs = DecorationSet::new();
    let run_with_limits = |limits: RenderLimits| {
        let cfg = RenderConfig {
            limits,
            ..RenderConfig::default()
        };
        let input = RenderInput {
            doc: &doc,
            schema: &schema,
            views: &views,
            selection: &Selection::None,
            editor_mode: EditorMode::Editable,
            composition: None,
            decorations: &empty_decs,
            theme_mode: ThemeMode::Light,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        };
        let mut meter = Meter::new(Limits_safe(&limits));
        build_full(&input, &cfg, &mut meter)
    };

    // REN-019: max_nodes
    assert_eq!(
        run_with_limits(RenderLimits {
            max_nodes: 2,
            ..RenderLimits::default()
        })
        .unwrap_err()
        .code(),
        codes::REN_019
    );

    // REN-020: max_depth
    assert_eq!(
        run_with_limits(RenderLimits {
            max_depth: 1,
            ..RenderLimits::default()
        })
        .unwrap_err()
        .code(),
        codes::REN_020
    );

    // REN-021: max_runs_per_block
    assert_eq!(
        run_with_limits(RenderLimits {
            max_runs_per_block: 2,
            ..RenderLimits::default()
        })
        .unwrap_err()
        .code(),
        codes::REN_021
    );

    // REN-026: max_attr_bytes
    assert_eq!(
        run_with_limits(RenderLimits {
            max_attr_bytes: 4,
            ..RenderLimits::default()
        })
        .unwrap_err()
        .code(),
        codes::REN_026
    );

    // REN-027: max_island_prop_bytes
    assert_eq!(
        run_with_limits(RenderLimits {
            max_island_prop_bytes: 32,
            ..RenderLimits::default()
        })
        .unwrap_err()
        .code(),
        codes::REN_027
    );

    // REN-022 & REN-023: max_decorations_per_set / max_segments_per_block
    let mut many_decs = DecorationSet::new();
    for i in 0..4usize {
        many_decs.insert(Decoration {
            id: DecorationId((i + 1) as u64),
            kind: "search.match".to_owned(),
            target: DecorationTarget::InlineRange {
                block_id: tog,
                start: i,
                end: i + 1,
                start_bias: Bias::After,
                end_bias: Bias::Before,
            },
            priority: 1,
            attributes: PropertyMap::new(),
        });
    }
    let mut cfg_dec = RenderConfig::default();
    cfg_dec.limits.max_decorations_per_set = 2;
    assert_eq!(
        project_decorations(&doc, &many_decs, &cfg_dec)
            .unwrap_err()
            .code(),
        codes::REN_022
    );

    let cfg_ok = RenderConfig::default();
    let mut m_ok = Meter::new(cfg_ok.limits.to_doc_limits());
    let (tree_ok, _) = build_full(
        &RenderInput {
            doc: &doc,
            schema: &schema,
            views: &views,
            selection: &Selection::None,
            editor_mode: EditorMode::Editable,
            composition: None,
            decorations: &many_decs,
            theme_mode: ThemeMode::Light,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        },
        &cfg_ok,
        &mut m_ok,
    )
    .unwrap();
    let (proj_decs, _) = project_decorations(&doc, &many_decs, &cfg_ok).unwrap();
    let tight_seg_limits = RenderLimits {
        max_segments_per_block: 2,
        ..RenderLimits::default()
    };
    assert_eq!(
        segments_for_block(
            tree_ok.find_block(tog).unwrap(),
            proj_decs.for_block(tog),
            OffsetUnit::Utf16,
            &tight_seg_limits
        )
        .unwrap_err()
        .code(),
        codes::REN_023
    );

    // REN-024 & REN-025: max_ops_per_update & max_update_bytes leave session unchanged!
    let mut tight_sess_cfg = RenderConfig::default();
    tight_sess_cfg.limits.max_ops_per_update = 1;
    let mut sess = RenderSession::new(tight_sess_cfg, Arc::clone(&views));
    let _ = sess
        .reset(&RenderInput {
            doc: &doc,
            schema: &schema,
            views: &views,
            selection: &Selection::None,
            editor_mode: EditorMode::Editable,
            composition: None,
            decorations: &empty_decs,
            theme_mode: ThemeMode::Light,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        })
        .unwrap();
    let ep_before = sess.current_epoch();
    assert_eq!(
        sess.update(
            &RenderInput {
                doc: &doc,
                schema: &schema,
                views: &views,
                selection: &Selection::None,
                editor_mode: EditorMode::Editable,
                composition: None,
                decorations: &many_decs, // 4 decoration ops > max_ops_per_update=1!
                theme_mode: ThemeMode::Light,
                toggle_states: None,
                unknown_marks: None,
                cancel: None,
            },
            &[]
        )
        .unwrap_err()
        .code(),
        codes::REN_024
    );
    assert_eq!(sess.current_epoch(), ep_before);

    let mut byte_sess_cfg = RenderConfig::default();
    byte_sess_cfg.limits.max_update_bytes = 32;
    let mut byte_sess = RenderSession::new(byte_sess_cfg, Arc::clone(&views));
    let _ = byte_sess
        .reset(&RenderInput {
            doc: &doc,
            schema: &schema,
            views: &views,
            selection: &Selection::None,
            editor_mode: EditorMode::Editable,
            composition: None,
            decorations: &empty_decs,
            theme_mode: ThemeMode::Light,
            toggle_states: None,
            unknown_marks: None,
            cancel: None,
        })
        .unwrap();
    assert_eq!(
        byte_sess
            .update(
                &RenderInput {
                    doc: &doc,
                    schema: &schema,
                    views: &views,
                    selection: &Selection::Collapsed(TextPosition::new(child, 0)),
                    editor_mode: EditorMode::Editable,
                    composition: None,
                    decorations: &empty_decs,
                    theme_mode: ThemeMode::Dark,
                    toggle_states: None,
                    unknown_marks: None,
                    cancel: None,
                },
                &[]
            )
            .unwrap_err()
            .code(),
        codes::REN_025
    );

    // REN-028: max_fragments & max_diagnostics
    let sel_view = SelectionView::Range {
        anchor: SelectionEndpoint {
            block_id: tog,
            offset: 0,
        },
        focus: SelectionEndpoint {
            block_id: isl_id,
            offset: 0,
        },
        direction: SelectionDirection::Forward,
    };
    let frag_limits = RenderLimits {
        max_fragments: 1,
        ..RenderLimits::default()
    };
    let frag_results: Vec<_> = sel_view
        .fragments(&doc, &views, OffsetUnit::Utf16, &frag_limits)
        .unwrap()
        .collect();
    assert_eq!(
        frag_results.last().unwrap().as_ref().unwrap_err().code(),
        codes::REN_028
    );

    // Cooperative cancellation (`SER-CANCELLED`): pre-cancelled token cancels cleanly on >=64 blocks!
    let mut big_ids = SeededIdGenerator::new(70, 80);
    let mut big_doc = Document::with_generator(&mut big_ids);
    for _ in 0..70 {
        let _ = big_doc.insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("cancel test"),
            &schema,
            &mut big_ids,
        );
    }
    let token = AtomicCancellationToken::new();
    token.cancel();
    let cancel_input = RenderInput {
        doc: &big_doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: EditorMode::Editable,
        composition: None,
        decorations: &empty_decs,
        theme_mode: ThemeMode::Light,
        toggle_states: None,
        unknown_marks: None,
        cancel: Some(&token),
    };
    let mut cm = Meter::new(cfg_ok.limits.to_doc_limits());
    assert_eq!(
        build_full(&cancel_input, &cfg_ok, &mut cm)
            .unwrap_err()
            .code(),
        codes::SER_CANCELLED
    );
}

#[allow(non_snake_case)]
fn Limits_safe(r: &RenderLimits) -> ravz_doc::Limits {
    r.to_doc_limits()
}

#[test]
fn hostile_render_corpus_and_all_seven_structured_fuzz_targets_execute_cleanly() {
    let root = workspace_root();
    let corpus_raw =
        std::fs::read_to_string(root.join("tests/security/hostile-inputs/render-corpus.json"))
            .unwrap();
    let corpus_json = parse_json_bounded(&corpus_raw, &CodecLimits::default()).unwrap();
    let cases = corpus_json
        .as_object()
        .unwrap()
        .get("cases")
        .unwrap()
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 8);

    for c in cases {
        let obj = c.as_object().unwrap();
        let id = obj.get("id").unwrap().as_str().unwrap();
        let cat = obj.get("category").unwrap().as_str().unwrap();
        let inp = obj.get("input").unwrap().as_object().unwrap();

        match cat {
            "inert-text" => {
                let text = inp.get("text").unwrap().as_str().unwrap();
                let lang = inp.get("codeLanguage").unwrap().as_str().unwrap();
                let schema = BlockRegistry::with_builtins();
                let views = ViewRegistry::with_builtins(&schema).unwrap();
                let mut ids = SeededIdGenerator::new(1, 2);
                let mut doc = Document::with_generator(&mut ids);
                let b_p = doc
                    .insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph(text),
                        &schema,
                        &mut ids,
                    )
                    .unwrap();
                let mut cprops = PropertyMap::new();
                cprops.insert(
                    "language".to_owned(),
                    PropertyValue::String(lang.to_owned()),
                );
                let b_c = doc
                    .insert_block(
                        ParentId::Root,
                        Some(b_p),
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::from_static(builtin::CODE),
                            content: RichText::plain(text),
                            properties: Some(cprops),
                        },
                        &schema,
                        &mut ids,
                    )
                    .unwrap();
                let cfg = RenderConfig::default();
                let decs = DecorationSet::new();
                let mut m = Meter::new(cfg.limits.to_doc_limits());
                let (tree, _) = build_full(
                    &RenderInput {
                        doc: &doc,
                        schema: &schema,
                        views: &views,
                        selection: &Selection::None,
                        editor_mode: EditorMode::Editable,
                        composition: None,
                        decorations: &decs,
                        theme_mode: ThemeMode::Light,
                        toggle_states: None,
                        unknown_marks: None,
                        cancel: None,
                    },
                    &cfg,
                    &mut m,
                )
                .unwrap();
                assert_eq!(
                    tree.find_block(b_p).unwrap().content.to_canonical_text(),
                    text
                );
                assert_eq!(tree.find_block(b_c).unwrap().role.as_str(), "block.code");
            }
            "link-classification" => {
                let urls = inp.get("urls").unwrap().as_array().unwrap();
                let exp = obj
                    .get("expectedClassifications")
                    .unwrap()
                    .as_array()
                    .unwrap();
                let policy = RenderConfig::default().link_policy;
                for (u, e) in urls.iter().zip(exp.iter()) {
                    assert_eq!(
                        policy.classify(u.as_str().unwrap()).as_str(),
                        e.as_str().unwrap(),
                        "case {id}"
                    );
                }
            }
            "unknown-content" => {
                let mut schema = BlockRegistry::with_builtins();
                schema.set_unknown_block_policy(UnknownBlockPolicy::PreserveInert);
                let views = ViewRegistry::with_builtins(&schema).unwrap();
                let uk = inp.get("unknownBlockKind").unwrap().as_str().unwrap();
                let ua = inp.get("unknownAtomKind").unwrap().as_str().unwrap();
                let um = inp.get("unknownMarkKey").unwrap().as_str().unwrap();

                let mut writer_schema = BlockRegistry::with_builtins();
                writer_schema.register(BlockDefinition {
                    type_id: BlockTypeId::new(uk).unwrap(),
                    text_capability: TextCapability::RichText,
                    child_constraint: ChildConstraint::Disallowed,
                    convertible_to: Vec::new(),
                    validator: Box::new(AnyProps),
                });
                let mut ids = SeededIdGenerator::new(3, 4);
                let mut wdoc = Document::with_generator(&mut ids);
                let bid = wdoc
                    .insert_block(
                        ParentId::Root,
                        None,
                        NewBlock {
                            id: None,
                            block_type: BlockTypeId::new(uk).unwrap(),
                            content: RichText::from_segments(vec![InlineSegment::InlineNode {
                                kind: ua.to_owned(),
                                attrs: BTreeMap::new(),
                                marks: MarkSet::new(),
                            }])
                            .unwrap(),
                            properties: None,
                        },
                        &writer_schema,
                        &mut ids,
                    )
                    .unwrap();
                let raw_json = ravz_doc::encode_document(&wdoc).unwrap();
                let doc = ravz_doc::decode_document(&raw_json, &schema).unwrap();
                let mut umap = BTreeMap::new();
                umap.insert((bid, 0usize), vec![um.to_owned()]);
                let cfg = RenderConfig::default();
                let decs = DecorationSet::new();
                let mut m = Meter::new(cfg.limits.to_doc_limits());
                let (tree, diags) = build_full(
                    &RenderInput {
                        doc: &doc,
                        schema: &schema,
                        views: &views,
                        selection: &Selection::None,
                        editor_mode: EditorMode::Editable,
                        composition: None,
                        decorations: &decs,
                        theme_mode: ThemeMode::Light,
                        toggle_states: None,
                        unknown_marks: Some(&umap),
                        cancel: None,
                    },
                    &cfg,
                    &mut m,
                )
                .unwrap();
                assert_eq!(tree.find_block(bid).unwrap().class, ViewClass::Placeholder);
                assert!(diags.iter().all(|d| d.code == "REN-009"));
            }
            "decorations" => {
                let txt = inp.get("blockText").unwrap().as_str().unwrap();
                let schema = BlockRegistry::with_builtins();
                let mut ids = SeededIdGenerator::new(5, 6);
                let mut doc = Document::with_generator(&mut ids);
                let bid = doc
                    .insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph(txt),
                        &schema,
                        &mut ids,
                    )
                    .unwrap();
                let mut decs = DecorationSet::new();
                for item in inp.get("decorations").unwrap().as_array().unwrap() {
                    let o = item.as_object().unwrap();
                    let did = o.get("id").unwrap().as_i64().unwrap() as u64;
                    let exists = o.get("blockExists").unwrap().as_bool().unwrap();
                    let s = o.get("start").unwrap().as_i64().unwrap() as usize;
                    let e = o.get("end").unwrap().as_i64().unwrap() as usize;
                    decs.insert(Decoration {
                        id: DecorationId(did),
                        kind: "search.match".to_owned(),
                        target: DecorationTarget::InlineRange {
                            block_id: if exists {
                                bid
                            } else {
                                BlockId::new(999_999).unwrap()
                            },
                            start: s,
                            end: e,
                            start_bias: Bias::After,
                            end_bias: Bias::Before,
                        },
                        priority: 1,
                        attributes: PropertyMap::new(),
                    });
                }
                let cfg = RenderConfig::default();
                let (proj, diags) = project_decorations(&doc, &decs, &cfg).unwrap();
                // Only decoration #4 (`clamped_to_end`) survives; all 5 emit REN-011 diagnostics!
                assert_eq!(proj.for_block(bid).len(), 1);
                assert_eq!(proj.for_block(bid)[0].id, DecorationId(4));
                assert_eq!(diags.len(), 5);
                assert!(diags.iter().all(|d| d.code == "REN-011"));
            }
            "hostile-patches" => {
                let schema = BlockRegistry::with_builtins();
                let views = ViewRegistry::with_builtins(&schema).unwrap();
                let mut ids = SeededIdGenerator::new(7, 8);
                let mut doc = Document::with_generator(&mut ids);
                let b1 = doc
                    .insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph("one"),
                        &schema,
                        &mut ids,
                    )
                    .unwrap();
                let cfg = RenderConfig::default();
                let decs = DecorationSet::new();
                let mut m = Meter::new(cfg.limits.to_doc_limits());
                let (tree, _) = build_full(
                    &RenderInput {
                        doc: &doc,
                        schema: &schema,
                        views: &views,
                        selection: &Selection::None,
                        editor_mode: EditorMode::Editable,
                        composition: None,
                        decorations: &decs,
                        theme_mode: ThemeMode::Light,
                        toggle_states: None,
                        unknown_marks: None,
                        cancel: None,
                    },
                    &cfg,
                    &mut m,
                )
                .unwrap();
                let err = apply_patches(
                    &tree,
                    &[PatchOp::BlockRemove {
                        block_id: BlockId::new(404).unwrap(),
                    }],
                    RenderEpoch::new(2),
                    None,
                )
                .unwrap_err();
                assert_eq!(err.code().as_str(), "PATCH_INVALID");
                let _ = b1;
            }
            "epoch-protocol" => {
                let mut r = ReferenceRenderer::new(RenderConfig::default().capabilities);
                let schema = BlockRegistry::with_builtins();
                let views = Arc::new(ViewRegistry::with_builtins(&schema).unwrap());
                let mut ids = SeededIdGenerator::new(9, 10);
                let doc = Document::with_generator(&mut ids);
                let decs = DecorationSet::new();
                let mut sess = RenderSession::new(RenderConfig::default(), Arc::clone(&views));
                let reset = sess
                    .reset(&RenderInput {
                        doc: &doc,
                        schema: &schema,
                        views: &views,
                        selection: &Selection::None,
                        editor_mode: EditorMode::Editable,
                        composition: None,
                        decorations: &decs,
                        theme_mode: ThemeMode::Light,
                        toggle_states: None,
                        unknown_marks: None,
                        cancel: None,
                    })
                    .unwrap();
                r.apply_reset(&reset);
                let u = sess
                    .update(
                        &RenderInput {
                            doc: &doc,
                            schema: &schema,
                            views: &views,
                            selection: &Selection::None,
                            editor_mode: EditorMode::ReadOnly,
                            composition: None,
                            decorations: &decs,
                            theme_mode: ThemeMode::Light,
                            toggle_states: None,
                            unknown_marks: None,
                            cancel: None,
                        },
                        &[],
                    )
                    .unwrap();
                r.apply_update(&u).unwrap();
                assert_eq!(
                    r.apply_update(&u).unwrap_err().code().as_str(),
                    "RESYNC_REQUIRED"
                );
            }
            "geometry" => {
                let stale = inp.get("staleEpoch").unwrap().as_i64().unwrap() as u64;
                let active = inp.get("activeEpoch").unwrap().as_i64().unwrap() as u64;
                let ox = inp.get("overflowX").unwrap().as_i64().unwrap() as i32;
                let ow = inp.get("overflowWidth").unwrap().as_i64().unwrap() as i32;
                let rep = ravz_render::BlockMetricsReport {
                    epoch: RenderEpoch::new(stale),
                    block_id: BlockId::new(1).unwrap(),
                    content_width: FixedPx(640),
                    block_height: FixedPx(640),
                };
                assert_eq!(
                    rep.validate(RenderEpoch::new(active))
                        .unwrap_err()
                        .code()
                        .as_str(),
                    "STALE_GEOMETRY"
                );
                let bad_rect = LogicalRect {
                    x: FixedPx(ox),
                    y: FixedPx::ZERO,
                    width: FixedPx(ow),
                    height: FixedPx(64),
                    direction: VisualDirection::Ltr,
                };
                assert_eq!(
                    bad_rect.validate().unwrap_err().code(),
                    codes::INVALID_ARGUMENT
                );
            }
            "limits" => {
                let max_n = inp.get("maxNodes").unwrap().as_i64().unwrap() as usize;
                let actual_n = inp.get("actualBlocks").unwrap().as_i64().unwrap() as usize;
                let schema = BlockRegistry::with_builtins();
                let views = ViewRegistry::with_builtins(&schema).unwrap();
                let mut ids = SeededIdGenerator::new(11, 12);
                let mut doc = Document::with_generator(&mut ids);
                for _ in 0..actual_n {
                    let _ = doc.insert_block(
                        ParentId::Root,
                        None,
                        NewBlock::paragraph("x"),
                        &schema,
                        &mut ids,
                    );
                }
                let mut cfg = RenderConfig::default();
                cfg.limits.max_nodes = max_n;
                let decs = DecorationSet::new();
                let mut m = Meter::new(cfg.limits.to_doc_limits());
                let err = build_full(
                    &RenderInput {
                        doc: &doc,
                        schema: &schema,
                        views: &views,
                        selection: &Selection::None,
                        editor_mode: EditorMode::Editable,
                        composition: None,
                        decorations: &decs,
                        theme_mode: ThemeMode::Light,
                        toggle_states: None,
                        unknown_marks: None,
                        cancel: None,
                    },
                    &cfg,
                    &mut m,
                )
                .unwrap_err();
                assert_eq!(err.code().as_str(), "REN-019");
            }
            other => panic!("unexpected hostile corpus category {other}"),
        }
    }

    // Run all 7 structured fuzz entrypoints across 128 deterministic PRNG byte streams!
    let mut state = 0xDEAD_BEEF_CAFE_BABEu64;
    for _ in 0..128 {
        let mut buf = [0u8; 64];
        for slot in &mut buf {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            *slot = (state >> 56) as u8;
        }
        fuzz_targets::fuzz_build(&buf);
        fuzz_targets::fuzz_apply_patch(&buf);
        fuzz_targets::fuzz_decorations(&buf);
        fuzz_targets::fuzz_selection_fragments(&buf);
        fuzz_targets::fuzz_units(&buf);
        fuzz_targets::fuzz_semantics(&buf);
    }
    for i in 0..16u64 {
        let seed_bytes = i.wrapping_mul(0x9E37_79B9_7F4A_7C15).to_le_bytes();
        fuzz_targets::fuzz_update(&seed_bytes);
    }
}
