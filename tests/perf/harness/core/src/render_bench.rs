use std::sync::Arc;
use std::time::Instant;

use ravz_conformance::{DeterministicIdGenerator, MockClock};
use ravz_doc::kernel::{Bias, Selection, TextPosition};
use ravz_doc::richtext::MarkKind;
use ravz_doc::{
    builtin, BlockRegistry, BlockTypeId, ChildConversionPolicy, Document, Meter, NewBlock,
    ParentId, PropertyMap, PropertyValue,
};
use ravz_editor::plugins::{Decoration, DecorationId, DecorationSet, DecorationTarget};
use ravz_editor::{Command, EditorConfig, EditorEngine, EditorMode, InputIntent};
use ravz_render::{
    build_full, encode_update_canonical, project_decorations, segments_for_block, BlockNode,
    RenderConfig, RenderInput, RenderSession, ThemeMode, ViewRegistry,
};

use crate::document_bench::duration_to_us;
use crate::editor_bench::LatencySummary;
use crate::fixture::build_synthetic_document;

/// Full build, structural-sharing, and memory-estimate metrics for `ravz-render` (`§17`, `ADR R07`).
#[derive(Clone, Debug)]
pub struct RenderBuildStats {
    pub block_scale: usize,
    pub build_full_ms: f64,
    pub approx_tree_bytes: usize,
    pub bytes_per_block: usize,
    pub arc_shared_nodes_after_typing: usize,
    pub arc_rebuilt_nodes_after_typing: usize,
    pub single_char_typing: LatencySummary,
    pub single_char_patch_bytes: usize,
}

/// Detailed incremental workload benchmark result (`§17`).
#[derive(Clone, Debug)]
pub struct RenderWorkloadResult {
    pub name: &'static str,
    pub samples: usize,
    pub latency: LatencySummary,
    pub last_update_bytes: usize,
}

fn summarize_us(samples: &mut [f64]) -> LatencySummary {
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    let sum: f64 = samples.iter().sum();
    let idx =
        |pct: usize| -> usize { ((n.saturating_sub(1)) * pct / 100).min(n.saturating_sub(1)) };
    LatencySummary {
        mean_us: sum / (n as f64),
        p50_us: samples[idx(50)],
        p95_us: samples[idx(95)],
        p99_us: samples[idx(99)],
    }
}

fn estimate_tree_bytes(tree: &ravz_render::RenderTree) -> usize {
    let mut total = std::mem::size_of::<ravz_render::RenderTree>();
    for node in tree.preorder_nodes() {
        total += std::mem::size_of::<BlockNode>();
        total += node.kind.capacity();
        total += node.children.capacity() * std::mem::size_of::<Arc<BlockNode>>();
        match &node.content {
            ravz_render::Content::None => {}
            ravz_render::Content::Plain(s) => total += s.len(),
            ravz_render::Content::Rich(runs) => {
                total += runs.capacity() * std::mem::size_of::<ravz_render::Run>();
                for r in runs {
                    total += r.text.len();
                }
            }
        }
    }
    total
}

/// Measures `build_full`, estimated tree memory, `Arc<BlockNode>` structural sharing ratio, and
/// single-character incremental typing latency at `scale` blocks (`1k`..`100k`).
pub fn run_render_build_scale_bench(scale: usize) -> RenderBuildStats {
    let schema = BlockRegistry::with_builtins();
    let views = Arc::new(ViewRegistry::with_builtins(&schema).expect("builtin views"));
    let mut id_gen = DeterministicIdGenerator::new();
    let (doc, all_ids, _) = build_synthetic_document(scale, &schema, &mut id_gen);

    let cfg = RenderConfig::default();
    let decs = DecorationSet::new();
    let r_in = RenderInput {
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

    let t0 = Instant::now();
    let mut meter = Meter::new(cfg.limits.to_doc_limits());
    let (tree, _) = build_full(&r_in, &cfg, &mut meter).expect("build_full");
    let build_full_ms = duration_to_us(t0.elapsed()) / 1_000.0;
    let approx_tree_bytes = estimate_tree_bytes(&tree);
    let bytes_per_block = approx_tree_bytes / scale.max(1);

    // Pick a mid-document paragraph for incremental typing benchmark (`i % 10 == 2`).
    let target_idx = (all_ids.len() / 2 / 10) * 10 + 2;
    let target_id = all_ids[target_idx.min(all_ids.len() - 1)];

    let clock = MockClock::new(1_000);
    let mut engine = EditorEngine::new(doc, schema, id_gen, clock.clone(), EditorConfig::default())
        .expect("init engine");
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(target_id, 0)))
        .expect("select paragraph");

    let mut session = RenderSession::new(cfg, Arc::clone(&views));
    let init_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
    let r0 = session.reset(&init_in).expect("reset");
    let prev_root_ptrs: Vec<*const BlockNode> = r0.tree.root.iter().map(Arc::as_ptr).collect();

    let iters = if cfg!(debug_assertions) { 25 } else { 200 };
    let mut samples = Vec::with_capacity(iters);
    let mut last_patch_bytes = 0usize;
    let mut shared_count = 0usize;
    let mut rebuilt_count = 0usize;

    for step in 0..iters {
        clock.advance(20);
        let cs = engine
            .dispatch_intent(InputIntent::InsertText {
                text: "x".to_owned(),
            })
            .expect("insert text");
        let cur_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
        let t = Instant::now();
        let upd = session.update(&cur_in, &[&cs]).expect("session update");
        samples.push(duration_to_us(t.elapsed()));

        if step == 0 {
            last_patch_bytes = encode_update_canonical(&upd).len();
            let cur_tree = session.current_tree().expect("committed tree");
            for (old_ptr, new_arc) in prev_root_ptrs.iter().zip(cur_tree.root.iter()) {
                if std::ptr::eq(*old_ptr, Arc::as_ptr(new_arc)) {
                    shared_count += 1;
                } else {
                    rebuilt_count += 1;
                }
            }
        }
    }

    RenderBuildStats {
        block_scale: scale,
        build_full_ms,
        approx_tree_bytes,
        bytes_per_block,
        arc_shared_nodes_after_typing: shared_count,
        arc_rebuilt_nodes_after_typing: rebuilt_count,
        single_char_typing: summarize_us(&mut samples),
        single_char_patch_bytes: last_patch_bytes,
    }
}

/// Runs the Phase 3 render workload suite (`§17`): 1 MiB text block typing, list head insert
/// ripple, mark toggle, kind transform, 10k search decorations, selection-only, and theme-only.
pub fn run_render_workload_suite() -> Vec<RenderWorkloadResult> {
    let mut results = Vec::new();
    let schema = BlockRegistry::with_builtins();
    let views = Arc::new(ViewRegistry::with_builtins(&schema).expect("views"));
    let cfg = RenderConfig::default();

    // 1. Typing 1 char inside a ~1 MiB single text block (64 KiB in debug mode)
    {
        let text_len = if cfg!(debug_assertions) {
            64 * 1024
        } else {
            1024 * 1024
        };
        let mut id_gen = DeterministicIdGenerator::new();
        let mut doc = Document::with_generator(&mut id_gen);
        let big_text = "a".repeat(text_len);
        let bid = doc
            .insert_block(
                ParentId::Root,
                None,
                NewBlock::paragraph(big_text),
                &schema,
                &mut id_gen,
            )
            .expect("insert 1MiB block");
        let clock = MockClock::new(0);
        let mut engine = EditorEngine::new(
            doc,
            BlockRegistry::with_builtins(),
            id_gen,
            clock.clone(),
            EditorConfig::default(),
        )
        .expect("engine");
        engine
            .set_selection(Selection::Collapsed(TextPosition::new(bid, text_len / 2)))
            .expect("select mid");
        let mut session = RenderSession::new(cfg.clone(), Arc::clone(&views));
        session
            .reset(&RenderInput::from_editor_state(
                engine.state(),
                &views,
                ThemeMode::Light,
            ))
            .expect("reset");

        let iters = if cfg!(debug_assertions) { 5 } else { 30 };
        let mut samples = Vec::with_capacity(iters);
        let mut patch_bytes = 0usize;
        for _ in 0..iters {
            clock.advance(20);
            let cs = engine
                .dispatch_intent(InputIntent::InsertText {
                    text: "z".to_owned(),
                })
                .expect("insert");
            let cur_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
            let t = Instant::now();
            let upd = session.update(&cur_in, &[&cs]).expect("update");
            samples.push(duration_to_us(t.elapsed()));
            patch_bytes = encode_update_canonical(&upd).len();
        }
        results.push(RenderWorkloadResult {
            name: "typing_1char_in_1MiB_block",
            samples: iters,
            latency: summarize_us(&mut samples),
            last_update_bytes: patch_bytes,
        });
    }

    // 2. List head insert ripple (50 numbered items)
    {
        let mut id_gen = DeterministicIdGenerator::new();
        let mut doc = Document::with_generator(&mut id_gen);
        let mut first_id = None;
        for i in 0..50usize {
            let bid = doc
                .insert_block(
                    ParentId::Root,
                    None,
                    NewBlock {
                        id: None,
                        block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                        content: ravz_doc::richtext::RichText::plain(format!("Item {i}")),
                        properties: None,
                    },
                    &schema,
                    &mut id_gen,
                )
                .expect("list item");
            if first_id.is_none() {
                first_id = Some(bid);
            }
        }
        let clock = MockClock::new(0);
        let mut engine = EditorEngine::new(
            doc,
            BlockRegistry::with_builtins(),
            id_gen,
            clock.clone(),
            EditorConfig::default(),
        )
        .expect("engine");
        let mut session = RenderSession::new(cfg.clone(), Arc::clone(&views));
        session
            .reset(&RenderInput::from_editor_state(
                engine.state(),
                &views,
                ThemeMode::Light,
            ))
            .expect("reset");

        let iters = if cfg!(debug_assertions) { 10 } else { 50 };
        let mut samples = Vec::with_capacity(iters);
        let mut patch_bytes = 0usize;
        let head = first_id.expect("head");
        for _ in 0..iters {
            clock.advance(50);
            let cs = engine
                .dispatch_command(Command::InsertBlockBefore {
                    target_block_id: Some(head),
                    block_type: BlockTypeId::from_static(builtin::NUMBERED_LIST_ITEM),
                    properties: None,
                })
                .expect("insert head");
            let cur_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
            let t = Instant::now();
            let upd = session.update(&cur_in, &[&cs]).expect("update");
            samples.push(duration_to_us(t.elapsed()));
            patch_bytes = encode_update_canonical(&upd).len();
        }
        results.push(RenderWorkloadResult {
            name: "list_head_insert_ripple_50",
            samples: iters,
            latency: summarize_us(&mut samples),
            last_update_bytes: patch_bytes,
        });
    }

    // 3. Mark toggle + Kind transform + Selection-only + Theme-only on 10k-block doc (500 in debug)
    {
        let scale = if cfg!(debug_assertions) { 500 } else { 10_000 };
        let mut id_gen = DeterministicIdGenerator::new();
        let (doc, all_ids, _) = build_synthetic_document(scale, &schema, &mut id_gen);
        let p_id = all_ids[(all_ids.len() / 2 / 10) * 10 + 2];
        let clock = MockClock::new(0);
        let mut engine = EditorEngine::new(
            doc,
            BlockRegistry::with_builtins(),
            id_gen,
            clock.clone(),
            EditorConfig::default(),
        )
        .expect("engine");
        let mut session = RenderSession::new(cfg.clone(), Arc::clone(&views));
        session
            .reset(&RenderInput::from_editor_state(
                engine.state(),
                &views,
                ThemeMode::Light,
            ))
            .expect("reset");

        let iters = if cfg!(debug_assertions) { 10 } else { 100 };

        // 3a. Selection-only move
        let mut sel_samples = Vec::with_capacity(iters);
        let mut sel_bytes = 0usize;
        for i in 0..iters {
            let cs = engine
                .set_selection(Selection::Collapsed(TextPosition::new(p_id, i % 6)))
                .expect("sel");
            let cur_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
            let t = Instant::now();
            let upd = session.update(&cur_in, &[&cs]).expect("update");
            sel_samples.push(duration_to_us(t.elapsed()));
            sel_bytes = encode_update_canonical(&upd).len();
        }
        results.push(RenderWorkloadResult {
            name: "selection_only_10k_doc",
            samples: iters,
            latency: summarize_us(&mut sel_samples),
            last_update_bytes: sel_bytes,
        });

        // 3b. Theme-only switch
        let mut theme_samples = Vec::with_capacity(iters);
        let mut theme_bytes = 0usize;
        for i in 0..iters {
            let mode = if i % 2 == 0 {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            };
            let cur_in = RenderInput::from_editor_state(engine.state(), &views, mode);
            let t = Instant::now();
            let upd = session.update(&cur_in, &[]).expect("update");
            theme_samples.push(duration_to_us(t.elapsed()));
            theme_bytes = encode_update_canonical(&upd).len();
        }
        results.push(RenderWorkloadResult {
            name: "theme_only_10k_doc",
            samples: iters,
            latency: summarize_us(&mut theme_samples),
            last_update_bytes: theme_bytes,
        });

        // 3c. Mark toggle over range
        engine
            .set_selection(Selection::TextRange {
                anchor: TextPosition::new(p_id, 0),
                focus: TextPosition::new(p_id, 10),
                direction: ravz_doc::kernel::SelectionDirection::Forward,
            })
            .expect("range");
        let mut mark_samples = Vec::with_capacity(iters);
        let mut mark_bytes = 0usize;
        for _ in 0..iters {
            clock.advance(50);
            let cs = engine
                .dispatch_command(Command::ToggleMark {
                    mark: MarkKind::Bold,
                })
                .expect("toggle bold");
            let cur_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
            let t = Instant::now();
            let upd = session.update(&cur_in, &[&cs]).expect("update");
            mark_samples.push(duration_to_us(t.elapsed()));
            mark_bytes = encode_update_canonical(&upd).len();
        }
        results.push(RenderWorkloadResult {
            name: "mark_toggle_10k_doc",
            samples: iters,
            latency: summarize_us(&mut mark_samples),
            last_update_bytes: mark_bytes,
        });

        // 3d. Kind transform (paragraph <-> heading)
        let mut retag_samples = Vec::with_capacity(iters);
        let mut retag_bytes = 0usize;
        for i in 0..iters {
            clock.advance(50);
            let (target_kind, props) = if i % 2 == 0 {
                let mut pm = PropertyMap::new();
                pm.insert("level".to_owned(), PropertyValue::Int(2));
                (builtin::HEADING, Some(pm))
            } else {
                (builtin::PARAGRAPH, None)
            };
            let cs = engine
                .dispatch_command(Command::ChangeBlockType {
                    block_id: p_id,
                    new_type: BlockTypeId::from_static(target_kind),
                    new_properties: props,
                    child_policy: ChildConversionPolicy::LiftToParent,
                })
                .expect("retag");
            let cur_in = RenderInput::from_editor_state(engine.state(), &views, ThemeMode::Light);
            let t = Instant::now();
            let upd = session.update(&cur_in, &[&cs]).expect("update");
            retag_samples.push(duration_to_us(t.elapsed()));
            retag_bytes = encode_update_canonical(&upd).len();
        }
        results.push(RenderWorkloadResult {
            name: "kind_transform_10k_doc",
            samples: iters,
            latency: summarize_us(&mut retag_samples),
            last_update_bytes: retag_bytes,
        });
    }

    // 4. 10,000 search decorations projection + sweep-line merge (500 in debug)
    {
        let dec_count = if cfg!(debug_assertions) { 500 } else { 10_000 };
        let mut id_gen = DeterministicIdGenerator::new();
        let (doc, all_ids, _) = build_synthetic_document(dec_count, &schema, &mut id_gen);
        let mut decs = DecorationSet::new();
        for (i, &bid) in all_ids.iter().take(dec_count).enumerate() {
            let len = doc.block(bid).map_or(0, |b| b.content.len_utf8()).min(4);
            if len >= 2 {
                decs.insert(Decoration {
                    id: DecorationId((i + 1) as u64),
                    kind: "search:match".to_owned(),
                    target: DecorationTarget::InlineRange {
                        block_id: bid,
                        start: 0,
                        end: len,
                        start_bias: Bias::After,
                        end_bias: Bias::Before,
                    },
                    priority: 5,
                    attributes: PropertyMap::new(),
                });
            }
        }
        let r_in = RenderInput {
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
        let (tree, _) = build_full(&r_in, &cfg, &mut meter).expect("build");

        let iters = if cfg!(debug_assertions) { 5 } else { 20 };
        let mut samples = Vec::with_capacity(iters);
        for _ in 0..iters {
            let t = Instant::now();
            let (proj, _) = project_decorations(&doc, &decs, &cfg).expect("project_decorations");
            let mut total_segs = 0usize;
            for node in tree.preorder_nodes() {
                let d = proj.for_block(node.id);
                if !d.is_empty() {
                    total_segs += segments_for_block(node, d, cfg.offset_unit, &cfg.limits)
                        .expect("segments")
                        .len();
                }
            }
            assert!(total_segs > 0);
            samples.push(duration_to_us(t.elapsed()));
        }
        results.push(RenderWorkloadResult {
            name: "decorations_10k_project_and_merge",
            samples: iters,
            latency: summarize_us(&mut samples),
            last_update_bytes: 0,
        });
    }

    results
}
