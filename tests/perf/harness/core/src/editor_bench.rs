use std::time::Instant;

use ravz_conformance::{DeterministicIdGenerator, MockClock};
use ravz_doc::{BlockRegistry, ParentId};
use ravz_editor::{Command, EditorConfig, EditorEngine, Selection, TextPosition};

use crate::document_bench::duration_to_us;
use crate::fixture::build_synthetic_document;

/// Percentile summary in microseconds for Pillar 2 transaction latency benchmarks.
#[derive(Clone, Debug)]
pub struct LatencySummary {
    pub mean_us: f64,
    pub p50_us: f64,
    pub p95_us: f64,
    pub p99_us: f64,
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

/// Benchmarks 1,000 consecutive `InsertText` transactions on a mid-document paragraph via
/// `EditorEngine` at `scale` total blocks.
pub fn run_insert_text_latency_bench(scale: usize) -> LatencySummary {
    let registry = BlockRegistry::with_builtins();
    let mut id_gen = DeterministicIdGenerator::new();
    let (doc, all_ids, _) = build_synthetic_document(scale, &registry, &mut id_gen);

    // Pick a mid-document paragraph block (`i % 10 == 2` is guaranteed to be a Paragraph).
    let target_idx = (all_ids.len() / 2 / 10) * 10 + 2;
    let target_id = all_ids[target_idx.min(all_ids.len() - 1)];

    let clock = MockClock::new(1_000);
    let mut engine = EditorEngine::new(
        doc,
        registry,
        id_gen,
        clock.clone(),
        EditorConfig::default(),
    )
    .expect("init engine");
    engine
        .set_selection(Selection::Collapsed(TextPosition::new(target_id, 0)))
        .expect("select mid-doc paragraph");

    let mut samples = Vec::with_capacity(1_000);
    for step in 0..1_000u64 {
        clock.advance(20);
        let t = Instant::now();
        let cs = engine
            .dispatch_command(Command::InsertText {
                text: "a".to_owned(),
            })
            .expect("insert text");
        samples.push(duration_to_us(t.elapsed()));
        if step == 0 {
            assert_eq!(cs.updated_blocks, vec![target_id]);
            assert!(cs.affected_parents.is_empty());
        }
    }

    summarize_us(&mut samples)
}

/// Benchmarks Split, Merge, Move, Undo, and Redo latencies on a `scale`-block document.
pub fn run_structural_editor_latency_bench(
    scale: usize,
) -> (
    LatencySummary,
    LatencySummary,
    LatencySummary,
    LatencySummary,
    LatencySummary,
) {
    let registry = BlockRegistry::with_builtins();
    let mut id_gen = DeterministicIdGenerator::new();
    let (doc, all_ids, toggle_ids) = build_synthetic_document(scale, &registry, &mut id_gen);
    let target_idx = (all_ids.len() / 2 / 10) * 10 + 2;
    let target_id = all_ids[target_idx.min(all_ids.len() - 1)];

    let clock = MockClock::new(1_000);
    let mut engine = EditorEngine::new(
        doc,
        registry,
        id_gen,
        clock.clone(),
        EditorConfig::default(),
    )
    .expect("init engine");

    let iters = 100usize;
    let mut split_s = Vec::with_capacity(iters);
    let mut merge_s = Vec::with_capacity(iters);
    let mut move_s = Vec::with_capacity(iters);
    let mut undo_s = Vec::with_capacity(iters);
    let mut redo_s = Vec::with_capacity(iters);

    for _ in 0..iters {
        clock.advance(1_000);
        engine
            .set_selection(Selection::Collapsed(TextPosition::new(target_id, 4)))
            .expect("select");
        let ts = Instant::now();
        let cs_split = engine
            .dispatch_command(Command::SplitBlockAtSelection)
            .expect("split");
        split_s.push(duration_to_us(ts.elapsed()));
        let new_id = cs_split.inserted_blocks[0];

        clock.advance(1_000);
        let tm = Instant::now();
        engine
            .dispatch_command(Command::MergeWithPreviousBlock)
            .expect("merge");
        merge_s.push(duration_to_us(tm.elapsed()));
        let _ = new_id;

        if toggle_ids.len() >= 3 {
            let moving = toggle_ids[2];
            let dest = toggle_ids[0];
            clock.advance(1_000);
            let tmv = Instant::now();
            engine
                .dispatch_command(Command::MoveBlock {
                    block_id: moving,
                    new_parent: ParentId::Block(dest),
                    after_sibling: None,
                })
                .expect("move");
            move_s.push(duration_to_us(tmv.elapsed()));

            let tu = Instant::now();
            engine.undo().expect("undo");
            undo_s.push(duration_to_us(tu.elapsed()));

            let tr = Instant::now();
            engine.redo().expect("redo");
            redo_s.push(duration_to_us(tr.elapsed()));

            engine
                .dispatch_command(Command::MoveBlock {
                    block_id: moving,
                    new_parent: ParentId::Root,
                    after_sibling: None,
                })
                .expect("restore");
        }
    }

    (
        summarize_us(&mut split_s),
        summarize_us(&mut merge_s),
        summarize_us(&mut move_s),
        summarize_us(&mut undo_s),
        summarize_us(&mut redo_s),
    )
}
