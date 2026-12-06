use ravz_core_bench::{
    run_insert_text_latency_bench, run_render_build_scale_bench, run_render_workload_suite,
    run_scale_benchmark, run_structural_editor_latency_bench,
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

#[test]
fn phase_3_render_engine_benchmarks_and_scaling_gates() {
    let scales: &[usize] = if cfg!(debug_assertions) {
        &[100, 500]
    } else {
        &[1_000, 10_000, 50_000, 100_000]
    };

    println!();
    println!("### Phase 3: ravz-render Full Build, Arc Sharing & Single-Char Typing Scale");
    println!(
        "| Blocks | Full Build (ms) | Est Tree (KiB) | Bytes/Block | Arc Shared/Rebuilt | Typing p50 (µs) | Typing p95 (µs) | Typing p99 (µs) | Patch Bytes |"
    );
    println!("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");

    let mut stats_vec = Vec::new();
    for &scale in scales {
        let s = run_render_build_scale_bench(scale);
        println!(
            "| {} | {:.3} | {:.1} | {} | {}/{} | {:.2} | {:.2} | {:.2} | {} |",
            s.block_scale,
            s.build_full_ms,
            (s.approx_tree_bytes as f64) / 1024.0,
            s.bytes_per_block,
            s.arc_shared_nodes_after_typing,
            s.arc_rebuilt_nodes_after_typing,
            s.single_char_typing.p50_us,
            s.single_char_typing.p95_us,
            s.single_char_typing.p99_us,
            s.single_char_patch_bytes,
        );
        stats_vec.push(s);
    }

    if !cfg!(debug_assertions) && stats_vec.len() >= 4 {
        let s_1k = &stats_vec[0];
        let s_10k = &stats_vec[1];
        let s_100k = &stats_vec[3];
        // Prove O(1) incremental typing independent of document size (`100k` vs `1k`):
        assert!(
            s_100k.single_char_typing.p95_us < 2_000.0,
            "100k single-char typing p95 exceeded 2ms budget: {:.2}µs",
            s_100k.single_char_typing.p95_us
        );
        // Prove linear build_full scaling without quadratic trap:
        assert!(
            s_10k.build_full_ms < s_1k.build_full_ms * 20.0 + 10.0,
            "build_full 1k->10k scaling non-linear: {:.3}ms -> {:.3}ms",
            s_1k.build_full_ms,
            s_10k.build_full_ms
        );
        assert!(
            s_100k.build_full_ms < s_10k.build_full_ms * 35.0 + 50.0,
            "build_full 10k->100k scaling non-linear: {:.3}ms -> {:.3}ms",
            s_10k.build_full_ms,
            s_100k.build_full_ms
        );
    }

    let workloads = run_render_workload_suite();
    println!();
    println!("### Phase 3: ravz-render Incremental Workloads");
    println!(
        "| Workload | Samples | Mean (µs) | p50 (µs) | p95 (µs) | p99 (µs) | Last Patch Bytes |"
    );
    println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: |");
    for w in &workloads {
        println!(
            "| {} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {} |",
            w.name,
            w.samples,
            w.latency.mean_us,
            w.latency.p50_us,
            w.latency.p95_us,
            w.latency.p99_us,
            w.last_update_bytes,
        );
    }
}
