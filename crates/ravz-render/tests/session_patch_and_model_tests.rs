//! Model-based PRNG sessions, coalescing laws, epoch resynchronization, atomic `patch::apply`,
//! single-char typing minimality, decoration clamping/merging, selection fragments, and `FakeLayout`
//! geometry tests (`§8`, `§9`, `§12`, `§14`, `§18.2`).

use std::collections::BTreeSet;
use std::sync::Arc;

use ravz_doc::kernel::{Bias, Selection, TextPosition};
use ravz_doc::{
    builtin, codes, BlockId, BlockRegistry, BlockTypeId, Document, Meter, NewBlock, ParentId,
    PropertyMap, SeededIdGenerator,
};
use ravz_editor::history::Clock;
use ravz_editor::plugins::{Decoration, DecorationId, DecorationTarget};
use ravz_editor::{EditorConfig, EditorEngine, InputIntent};

use ravz_render::testing::{run_random_editor_render_session, FakeLayout, FakeLayoutConfig};
use ravz_render::{
    apply_patches, build_full, encode_render_tree_canonical, pretty_print_projection,
    BlockMetricsCache, CaretAffinity, CaretRectQuery, GeometryPort, HitRegion, HitTestQuery,
    OffsetUnit, PatchOp, ReferenceRenderer, RenderConfig, RenderEpoch, RenderInput, RenderSession,
    ResetReason, ScrollPolicy, ScrollRequest, ScrollTarget, SelectionEndpoint, SelectionRectsQuery,
    SelectionView, SiblingAnchor, ThemeMode, UpdateBody, ViewRegistry, VisualDirection,
};

#[derive(Debug)]
struct ZeroClock;
impl Clock for ZeroClock {
    fn now_millis(&self) -> u64 {
        0
    }
}

#[test]
fn regression_fuzz_seed_1_in_place_retag_and_delete_backward_rebuilds_dirty_target() {
    // Permanent regression test captured from `fuzz_update` seed=1 (`§18.2` regression discipline):
    // Verifies `fast_in_place_path_update` removes `id` from `next_index` before rebuilding `id`
    // so `id` is never self-reused from `prev.node_index` while reusing clean children.
    let summary = run_random_editor_render_session(1, 10, OffsetUnit::Utf8)
        .expect("fuzz_update seed=1 regression must hold REN-005 parity");
    assert_eq!(summary.steps_executed, 10);
}

#[test]
fn model_based_random_editor_sessions_hold_across_utf8_utf16_and_scalar_units() {
    for unit in [OffsetUnit::Utf8, OffsetUnit::Utf16, OffsetUnit::Scalar] {
        for seed in 1..=25u64 {
            let summary = run_random_editor_render_session(seed, 30, unit)
                .unwrap_or_else(|e| panic!("session failed at seed={seed} unit={unit:?}: {e}"));
            assert_eq!(summary.steps_executed, 30);
            assert!(summary.incremental_updates + summary.reset_updates > 0);
        }
    }
}

#[test]
fn one_char_edit_in_large_document_emits_single_text_edit_and_selection_or_theme_emits_zero_content_ops(
) {
    let schema = BlockRegistry::with_builtins();
    let views = Arc::new(ViewRegistry::with_builtins(&schema).unwrap());
    let mut ids = SeededIdGenerator::new(11, 22);
    let mut doc = Document::with_generator(&mut ids);
    let mut all_blocks = Vec::with_capacity(500);
    for i in 0..500 {
        let id = doc
            .insert_block(
                ParentId::Root,
                all_blocks.last().copied(),
                NewBlock::paragraph(format!("Block number {i} with initial content")),
                &schema,
                &mut ids,
            )
            .unwrap();
        all_blocks.push(id);
    }

    let mut engine = EditorEngine::new(
        doc,
        schema,
        SeededIdGenerator::new(33, 44),
        ZeroClock,
        EditorConfig::default(),
    )
    .unwrap();

    let cfg = RenderConfig::default().with_offset_unit(OffsetUnit::Utf16);
    let mut session = RenderSession::new(cfg.clone(), Arc::clone(&views));
    let mut renderer = ReferenceRenderer::new(cfg.capabilities.clone());

    let r0 = session
        .reset(&RenderInput::from_editor_state(
            engine.state(),
            &views,
            ThemeMode::Light,
        ))
        .unwrap();
    renderer.apply_reset(&r0);

    // 1. Typing 1 character in block #250 -> EXACTLY ONE `PatchOp::TextEdit` and nothing else (`§9.3` requirement b)!
    let target_block = all_blocks[250];
    let sel_cs = engine
        .set_selection(Selection::Collapsed(TextPosition::new(target_block, 5)))
        .unwrap();
    let u_sel = session
        .update(
            &RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light),
            &[&sel_cs],
        )
        .unwrap();
    // Selection-only change produces ZERO content ops and ZERO decoration ops (`§8.4`)!
    match &u_sel.body {
        UpdateBody::Incremental {
            content_ops,
            decoration_ops,
        } => {
            assert!(content_ops.is_empty());
            assert!(decoration_ops.is_empty());
        }
        other => panic!("expected empty incremental body, got {other:?}"),
    }
    assert!(u_sel.selection.is_some());
    renderer.apply_update(&u_sel).unwrap();

    let edit_cs = engine
        .dispatch_intent(InputIntent::InsertText {
            text: "Z".to_owned(),
        })
        .unwrap();
    let u_edit = session
        .update(
            &RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light),
            &[&edit_cs],
        )
        .unwrap();
    match &u_edit.body {
        UpdateBody::Incremental {
            content_ops,
            decoration_ops,
        } => {
            assert_eq!(content_ops.len(), 1);
            assert!(matches!(
                &content_ops[0],
                PatchOp::TextEdit {
                    block_id,
                    offset: 5,
                    deleted_len: 0,
                    ..
                } if *block_id == target_block
            ));
            assert!(decoration_ops.is_empty());
        }
        other => panic!("expected single TextEdit, got {other:?}"),
    }
    renderer.apply_update(&u_edit).unwrap();

    // 2. Decoration-only change produces ZERO content ops (`§8.3`)!
    engine.decorations_mut().insert(Decoration {
        id: DecorationId(1),
        kind: "search.active".to_owned(),
        target: DecorationTarget::InlineRange {
            block_id: target_block,
            start: 0,
            end: 6,
            start_bias: Bias::After,
            end_bias: Bias::Before,
        },
        priority: 10,
        attributes: PropertyMap::new(),
    });
    let u_dec = session
        .update(
            &RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light),
            &[],
        )
        .unwrap();
    match &u_dec.body {
        UpdateBody::Incremental {
            content_ops,
            decoration_ops,
        } => {
            assert!(content_ops.is_empty());
            assert_eq!(decoration_ops.len(), 1);
        }
        other => panic!("expected decoration-only incremental update, got {other:?}"),
    }
    renderer.apply_update(&u_dec).unwrap();

    // 3. Theme-only change emits `theme_changed` signal with ZERO content/decoration ops (`ADR R08`)!
    let u_theme = session
        .update(
            &RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Dark),
            &[],
        )
        .unwrap();
    assert_eq!(u_theme.signals.theme_changed, Some((ThemeMode::Dark, 1)));
    if let UpdateBody::Incremental {
        content_ops,
        decoration_ops,
    } = &u_theme.body
    {
        assert!(content_ops.is_empty());
        assert!(decoration_ops.is_empty());
    }
    renderer.apply_update(&u_theme).unwrap();
    let pretty = pretty_print_projection(&renderer.project().unwrap());
    assert!(pretty.contains("theme=dark"));
}

#[test]
fn coalescing_create_then_delete_cancels_and_epoch_protocol_recovers_on_reset() {
    let schema = BlockRegistry::with_builtins();
    let views = Arc::new(ViewRegistry::with_builtins(&schema).unwrap());
    let mut ids = SeededIdGenerator::new(55, 66);
    let mut doc = Document::with_generator(&mut ids);
    let b1 = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("First"),
            &schema,
            &mut ids,
        )
        .unwrap();

    let mut engine_k = EditorEngine::new(
        doc.clone(),
        BlockRegistry::with_builtins(),
        SeededIdGenerator::new(77, 88),
        ZeroClock,
        EditorConfig::default(),
    )
    .unwrap();
    let mut engine_step = EditorEngine::new(
        doc,
        schema,
        SeededIdGenerator::new(77, 88),
        ZeroClock,
        EditorConfig::default(),
    )
    .unwrap();

    let cfg = RenderConfig::default();
    let mut sess_coalesced = RenderSession::new(cfg.clone(), Arc::clone(&views));
    let mut sess_stepwise = RenderSession::new(cfg.clone(), Arc::clone(&views));
    let mut ren_coalesced = ReferenceRenderer::new(cfg.capabilities.clone());
    let mut ren_stepwise = ReferenceRenderer::new(cfg.capabilities.clone());

    ren_coalesced.apply_reset(
        &sess_coalesced
            .reset(&RenderInput::from_editor_state(
                engine_k.state(),
                &views,
                ThemeMode::Light,
            ))
            .unwrap(),
    );
    ren_stepwise.apply_reset(
        &sess_stepwise
            .reset(&RenderInput::from_editor_state(
                engine_step.state(),
                &views,
                ThemeMode::Light,
            ))
            .unwrap(),
    );

    // Insert a new block then immediately delete it, plus edit `b1`!
    let cmds = [
        ravz_editor::Command::InsertBlockAfterTarget {
            target_block_id: b1,
            block_type: BlockTypeId::from_static(builtin::PARAGRAPH),
            properties: None,
        },
        ravz_editor::Command::Undo, // deletes the just-created block!
        ravz_editor::Command::InsertText {
            text: "Updated ".to_owned(),
        },
    ];

    let mut batch_cs = Vec::new();
    for cmd in cmds {
        let cs_k = engine_k.dispatch_command(cmd.clone()).unwrap();
        batch_cs.push(cs_k);

        let cs_s = engine_step.dispatch_command(cmd).unwrap();
        let u_s = sess_stepwise
            .update(
                &RenderInput::from_editor_state(engine_step.state(), &views, ThemeMode::Light),
                &[&cs_s],
            )
            .unwrap();
        ren_stepwise.apply_update(&u_s).unwrap();
    }

    let refs: Vec<&_> = batch_cs.iter().collect();
    let u_c = sess_coalesced
        .update(
            &RenderInput::from_editor_state(engine_k.state(), &views, ThemeMode::Light),
            &refs,
        )
        .unwrap();
    // Create-then-delete cancelled: zero BlockInsert/BlockRemove emitted!
    if let UpdateBody::Incremental { content_ops, .. } = &u_c.body {
        assert!(!content_ops.iter().any(|op| matches!(
            op,
            PatchOp::BlockInsert { .. } | PatchOp::BlockRemove { .. }
        )));
    }
    ren_coalesced.apply_update(&u_c).unwrap();

    // Coalesced projection == stepwise projection (ignoring epoch counter)!
    let mut p_c = ren_coalesced.project().unwrap();
    let p_s = ren_stepwise.project().unwrap();
    p_c.epoch = p_s.epoch;
    assert_eq!(p_c, p_s);

    // Epoch protocol: duplicate delivery (`u_c` again) & skipped epoch fail with `RESYNC_REQUIRED`, leaving renderer untouched!
    let snap_before = ren_coalesced.project_canonical_json().unwrap();
    let dup_err = ren_coalesced.apply_update(&u_c).unwrap_err();
    assert_eq!(dup_err.code(), codes::RESYNC_REQUIRED);
    assert_eq!(dup_err.invariant_code(), codes::REN_014);
    assert_eq!(ren_coalesced.project_canonical_json().unwrap(), snap_before);

    // Discontinuous ChangeSet revision forces automatic `ResetReason::DiscontinuousChanges`!
    let mut fake_gap_cs = batch_cs[2].clone();
    fake_gap_cs.revision += 10;
    let u_gap = sess_coalesced
        .update(
            &RenderInput::from_editor_state(engine_k.state(), &views, ThemeMode::Light),
            &[&fake_gap_cs],
        )
        .unwrap();
    assert!(matches!(
        u_gap.body,
        UpdateBody::Reset {
            reason: ResetReason::DiscontinuousChanges,
            ..
        }
    ));
    ren_coalesced.apply_update(&u_gap).unwrap();
}

#[test]
fn atomic_patch_apply_rejects_cycles_duplicates_and_bad_offsets_leaving_tree_byte_identical() {
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).unwrap();
    let mut ids = SeededIdGenerator::new(123, 456);
    let mut doc = Document::with_generator(&mut ids);
    let parent = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::TOGGLE),
                content: ravz_doc::richtext::RichText::plain("Parent"),
                properties: Some({
                    let mut m = PropertyMap::new();
                    m.insert(
                        "collapsed_default".to_owned(),
                        ravz_doc::PropertyValue::Bool(false),
                    );
                    m
                }),
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    let child = doc
        .insert_block(
            ParentId::Block(parent),
            None,
            NewBlock::paragraph("Child 👨‍👩‍👧‍👦"),
            &schema,
            &mut ids,
        )
        .unwrap();

    let cfg = RenderConfig::default().with_offset_unit(OffsetUnit::Utf16);
    let decs = ravz_editor::plugins::DecorationSet::new();
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: ravz_editor::EditorMode::Editable,
        composition: None,
        decorations: &decs,
        theme_mode: ThemeMode::Light,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&input, &cfg, &mut meter).unwrap();
    let baseline_json = encode_render_tree_canonical(&tree);

    let invalid_batches: Vec<Vec<PatchOp>> = vec![
        // 1. Move parent into its own child (`cycle`)
        vec![PatchOp::BlockMove {
            block_id: parent,
            new_parent: ParentId::Block(child),
            anchor: SiblingAnchor::FirstChild,
        }],
        // 2. Duplicate BlockInsert
        vec![PatchOp::BlockInsert {
            parent: ParentId::Root,
            anchor: SiblingAnchor::FirstChild,
            subtree: Arc::clone(tree.find_block(child).unwrap()),
        }],
        // 3. Valid op followed by mid-surrogate UTF-16 offset (proves multi-op rollback!)
        vec![
            PatchOp::BlockMove {
                block_id: child,
                new_parent: ParentId::Root,
                anchor: SiblingAnchor::AfterSibling(parent),
            },
            PatchOp::TextEdit {
                block_id: child,
                offset: 7, // inside surrogate pair of 👨‍👩‍👧‍👦!
                deleted_len: 1,
                inserted_runs: Vec::new(),
                unit: OffsetUnit::Utf16,
            },
        ],
    ];

    for bad_ops in &invalid_batches {
        let err = apply_patches(&tree, bad_ops, RenderEpoch::new(2), None).unwrap_err();
        assert_eq!(err.code(), codes::PATCH_INVALID);
        assert_eq!(err.invariant_code(), codes::REN_004);
        assert_eq!(encode_render_tree_canonical(&tree), baseline_json);
    }
}

#[test]
fn fake_layout_geometry_satisfies_caret_hit_test_inversion_rtl_affinity_and_staleness() {
    let schema = BlockRegistry::with_builtins();
    let views = ViewRegistry::with_builtins(&schema).unwrap();
    let mut ids = SeededIdGenerator::new(321, 654);
    let mut doc = Document::with_generator(&mut ids);

    // 1. Wrapped LTR block (25 chars wrapped at 10 columns -> 3 visual lines!)
    let b_ltr = doc
        .insert_block(
            ParentId::Root,
            None,
            NewBlock::paragraph("0123456789abcdefghijKLMNO"),
            &schema,
            &mut ids,
        )
        .unwrap();
    // 2. Arabic RTL block
    let b_rtl = doc
        .insert_block(
            ParentId::Root,
            Some(b_ltr),
            NewBlock::paragraph("مرحبا بالعالم"),
            &schema,
            &mut ids,
        )
        .unwrap();
    // 3. Leaf block (divider) + Unavailable block
    let b_leaf = doc
        .insert_block(
            ParentId::Root,
            Some(b_rtl),
            NewBlock {
                id: None,
                block_type: BlockTypeId::from_static(builtin::DIVIDER),
                content: ravz_doc::richtext::RichText::empty(),
                properties: None,
            },
            &schema,
            &mut ids,
        )
        .unwrap();
    let b_unavail = doc
        .insert_block(
            ParentId::Root,
            Some(b_leaf),
            NewBlock::paragraph("Unmaterialized offscreen block"),
            &schema,
            &mut ids,
        )
        .unwrap();

    let cfg = RenderConfig::default().with_offset_unit(OffsetUnit::Utf16);
    let decs = ravz_editor::plugins::DecorationSet::new();
    let input = RenderInput {
        doc: &doc,
        schema: &schema,
        views: &views,
        selection: &Selection::None,
        editor_mode: ravz_editor::EditorMode::Editable,
        composition: None,
        decorations: &decs,
        theme_mode: ThemeMode::Light,
        toggle_states: None,
        unknown_marks: None,
        cancel: None,
    };
    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let (mut tree, _) = build_full(&input, &cfg, &mut meter).unwrap();
    tree.epoch = RenderEpoch::new(5);

    let mut unavailable = BTreeSet::new();
    unavailable.insert(b_unavail);
    let fake_cfg = FakeLayoutConfig {
        columns_per_line: 10,
        ..FakeLayoutConfig::default()
    };
    let layout = FakeLayout::from_tree(&doc, &views, &tree, fake_cfg, BTreeSet::new(), unavailable);

    // Push metrics cache (`ADR R04`): accepts epoch 5, rejects stale epoch 4, reports unavailable on `b_unavail`
    let mut cache = BlockMetricsCache::new(RenderEpoch::new(5));
    for report in layout.generate_metrics_reports() {
        cache.record_report(report).unwrap();
    }
    assert!(cache.height_of(b_ltr).unwrap().raw_64ths() > 0);
    assert_eq!(
        cache.height_of(b_unavail).unwrap_err().code(),
        codes::GEOMETRY_UNAVAILABLE
    );
    let mut stale_rep = layout.generate_metrics_reports()[0];
    stale_rep.epoch = RenderEpoch::new(4);
    assert_eq!(
        cache.record_report(stale_rep).unwrap_err().code(),
        codes::STALE_GEOMETRY
    );

    // Caret <-> HitTest inversion across LTR wrapped offsets AND Upstream vs Downstream line-wrap boundary (offset 10)!
    for off in [0u32, 4, 9, 10, 15, 25] {
        for affinity in [CaretAffinity::Downstream, CaretAffinity::Upstream] {
            let rect = layout
                .caret_rect(&CaretRectQuery {
                    epoch: RenderEpoch::new(5),
                    block_id: b_ltr,
                    offset: off,
                    unit: OffsetUnit::Utf16,
                    affinity,
                })
                .unwrap();
            let (cx, cy) = rect.center();
            let hit = layout
                .hit_test(&HitTestQuery {
                    epoch: RenderEpoch::new(5),
                    x: cx,
                    y: cy,
                    unit: OffsetUnit::Utf16,
                })
                .unwrap();
            hit.validate(RenderEpoch::new(5), &doc).unwrap();
            assert_eq!(hit.block_id, b_ltr);
            assert_eq!(
                hit.offset, off,
                "inversion mismatch at off={off} affinity={affinity:?}"
            );
        }
    }

    // Verify Upstream vs Downstream at wrap boundary `offset == 10` sit on different visual lines!
    let up_10 = layout
        .caret_rect(&CaretRectQuery {
            epoch: RenderEpoch::new(5),
            block_id: b_ltr,
            offset: 10,
            unit: OffsetUnit::Utf16,
            affinity: CaretAffinity::Upstream,
        })
        .unwrap();
    let down_10 = layout
        .caret_rect(&CaretRectQuery {
            epoch: RenderEpoch::new(5),
            block_id: b_ltr,
            offset: 10,
            unit: OffsetUnit::Utf16,
            affinity: CaretAffinity::Downstream,
        })
        .unwrap();
    assert!(down_10.y > up_10.y);

    // RTL visual box check on Arabic block `b_rtl`: visual direction is `Rtl` and offset 1 is to the LEFT of offset 0!
    let rtl_0 = layout
        .caret_rect(&CaretRectQuery {
            epoch: RenderEpoch::new(5),
            block_id: b_rtl,
            offset: 0,
            unit: OffsetUnit::Utf16,
            affinity: CaretAffinity::Downstream,
        })
        .unwrap();
    let rtl_2 = layout
        .caret_rect(&CaretRectQuery {
            epoch: RenderEpoch::new(5),
            block_id: b_rtl,
            offset: 2,
            unit: OffsetUnit::Utf16,
            affinity: CaretAffinity::Downstream,
        })
        .unwrap();
    assert_eq!(rtl_0.direction, VisualDirection::Rtl);
    assert!(rtl_2.x < rtl_0.x);

    // Selection rectangles across wrapped LTR lines `[5 .. 15]` -> 2 visual boxes (`5..10` on line 0, `0..5` on line 1)
    let sel_rects = layout
        .selection_rects(&SelectionRectsQuery {
            epoch: RenderEpoch::new(5),
            anchor: SelectionEndpoint {
                block_id: b_ltr,
                offset: 5,
            },
            focus: SelectionEndpoint {
                block_id: b_ltr,
                offset: 15,
            },
            unit: OffsetUnit::Utf16,
        })
        .unwrap();
    assert_eq!(sel_rects.len(), 2);

    // Leaf/island hit region & scroll resolution
    let leaf_caret = layout
        .caret_rect(&CaretRectQuery {
            epoch: RenderEpoch::new(5),
            block_id: b_leaf,
            offset: 0,
            unit: OffsetUnit::Utf16,
            affinity: CaretAffinity::Downstream,
        })
        .unwrap();
    let leaf_hit = layout
        .hit_test(&HitTestQuery {
            epoch: RenderEpoch::new(5),
            x: leaf_caret.center().0,
            y: leaf_caret.center().1,
            unit: OffsetUnit::Utf16,
        })
        .unwrap();
    assert_eq!(leaf_hit.region, HitRegion::Island);

    let scroll_y = layout
        .resolve_scroll_offset(
            &ScrollRequest {
                epoch: RenderEpoch::new(5),
                target: ScrollTarget::Block { block_id: b_leaf },
                unit: OffsetUnit::Utf16,
                policy: ScrollPolicy::Center,
                margin: ravz_render::FixedPx::ZERO,
            },
            ravz_render::FixedPx::ZERO,
            ravz_render::FixedPx::from_whole_px(40).unwrap(),
        )
        .unwrap();
    assert!(scroll_y.raw_64ths() > 0);
    let _ = SelectionView::None;
    let _ = BlockId::new(1);
}
