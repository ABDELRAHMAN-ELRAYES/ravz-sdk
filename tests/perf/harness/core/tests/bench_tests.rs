use ravz_core_bench::{
    run_insert_text_latency_bench, run_scale_benchmark, run_structural_editor_latency_bench,
};

#[test]
fn pillar_1_core_microbenchmarks() {
    let scales: &[usize] = if cfg!(debug_assertions) {
        &[100, 500]
    } else {
        &[100, 1_000, 10_000, 50_000]
    };

    println!();
    println!(
        "| Blocks | Lookup (ns) | Children (ns) | Sibling Insert (µs) | 200 Prepends + Rebalance (µs) | Subtree Move (µs) | Index Rebuild (ms) | JSON Serialize (ms) | JSON Deserialize (ms) | Payload (KiB) |"
    );
    println!("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");

    for &scale in scales {
        let s = run_scale_benchmark(scale);
        println!(
            "| {} | {} | {} | {:.2} | {:.2} | {:.2} | {:.3} | {:.3} | {:.3} | {:.1} |",
            s.block_scale,
            s.lookup_ns,
            s.children_ns,
            s.append_insert_us,
            s.prepend_200_total_us,
            s.subtree_move_us,
            s.rebuild_indexes_ms,
            s.serialize_ms,
            s.deserialize_ms,
            (s.payload_bytes as f64) / 1024.0,
        );
    }
}

#[test]
fn pillar_2_editor_transaction_benchmarks() {
    let scales: &[usize] = if cfg!(debug_assertions) {
        &[100, 500]
    } else {
        &[100, 1_000, 10_000, 50_000]
    };

    println!();
    println!("### Pillar 2: InsertText (1,000 consecutive keystrokes via EditorEngine)");
    println!("| Blocks | Mean (µs) | p50 (µs) | p95 (µs) | p99 (µs) |");
    println!("| ---: | ---: | ---: | ---: | ---: |");

    for &scale in scales {
        let summary = run_insert_text_latency_bench(scale);
        println!(
            "| {} | {:.2} | {:.2} | {:.2} | {:.2} |",
            scale, summary.mean_us, summary.p50_us, summary.p95_us, summary.p99_us
        );
        if !cfg!(debug_assertions) {
            assert!(
                summary.p95_us < 10_000.0,
                "InsertText p95 exceeded 10ms budget at {scale} blocks: {:.2}µs",
                summary.p95_us
            );
        }
    }

    let structural_scale = if cfg!(debug_assertions) { 500 } else { 10_000 };
    let (split_s, merge_s, move_s, undo_s, redo_s) =
        run_structural_editor_latency_bench(structural_scale);
    println!();
    println!(
        "### Pillar 2: Structural & History Ops ({structural_scale}-block document, 100 iters)"
    );
    println!("| Operation | Mean (µs) | p50 (µs) | p95 (µs) | p99 (µs) |");
    println!("| --- | ---: | ---: | ---: | ---: |");
    for (label, s) in [
        ("SplitBlockAtSelection", &split_s),
        ("MergeWithPreviousBlock", &merge_s),
        ("MoveBlock (Subtree)", &move_s),
        ("Undo", &undo_s),
        ("Redo", &redo_s),
    ] {
        println!(
            "| {} | {:.2} | {:.2} | {:.2} | {:.2} |",
            label, s.mean_us, s.p50_us, s.p95_us, s.p99_us
        );
        if !cfg!(debug_assertions) {
            assert!(
                s.p95_us < 10_000.0,
                "{label} p95 exceeded 10ms budget: {:.2}µs",
                s.p95_us
            );
        }
    }
}
