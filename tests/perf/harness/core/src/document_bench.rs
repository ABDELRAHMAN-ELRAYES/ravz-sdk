use std::hint::black_box;
use std::time::{Duration, Instant};

use ravz_conformance::DeterministicIdGenerator;
use ravz_doc::{decode_document, encode_document, BlockRegistry, NewBlock, ParentId};

use crate::fixture::build_synthetic_document;

/// Summary metrics for a single benchmark workload at a given document scale.
#[derive(Clone, Debug)]
pub struct BenchStats {
    pub block_scale: usize,
    pub lookup_ns: u128,
    pub children_ns: u128,
    pub append_insert_us: f64,
    pub prepend_200_total_us: f64,
    pub subtree_move_us: f64,
    pub rebuild_indexes_ms: f64,
    pub serialize_ms: f64,
    pub deserialize_ms: f64,
    pub payload_bytes: usize,
}

/// Runs all 6 Pillar 1 micro-benchmarks at `scale` blocks.
pub fn run_scale_benchmark(scale: usize) -> BenchStats {
    let registry = BlockRegistry::with_builtins();
    let mut id_gen = DeterministicIdGenerator::new();
    let (mut doc, all_ids, toggle_ids) = build_synthetic_document(scale, &registry, &mut id_gen);

    // 1. Single block lookup by BlockId (10,000 lookups averaged)
    let lookup_iters = 10_000usize;
    let t0 = Instant::now();
    for i in 0..lookup_iters {
        let target = all_ids[i % all_ids.len()];
        black_box(doc.block(black_box(target)));
    }
    let lookup_ns = t0.elapsed().as_nanos() / (lookup_iters as u128);

    // 2. Direct children retrieval (10,000 queries averaged)
    let t1 = Instant::now();
    for i in 0..lookup_iters {
        let p = if toggle_ids.is_empty() {
            ParentId::Root
        } else {
            ParentId::Block(toggle_ids[i % toggle_ids.len()])
        };
        black_box(doc.children_of(black_box(p)));
    }
    let children_ns = t1.elapsed().as_nanos() / (lookup_iters as u128);

    // 3a. Localized sibling append under a container
    let target_parent = toggle_ids
        .first()
        .copied()
        .map_or(ParentId::Root, ParentId::Block);
    let last_child = doc.children_of(target_parent).last().copied();
    let t_ins = Instant::now();
    let inserted = doc
        .insert_block(
            target_parent,
            last_child,
            NewBlock::paragraph("Bench sibling insert"),
            &registry,
            &mut id_gen,
        )
        .expect("bench insert");
    let append_insert_us = duration_to_us(t_ins.elapsed());
    black_box(inserted);

    // 3b. 200 consecutive prepends triggering localized parent-scoped rebalance
    let prepend_container = toggle_ids
        .get(1)
        .copied()
        .map_or(ParentId::Root, ParentId::Block);
    let t_prep = Instant::now();
    for p_idx in 0..200 {
        let pid = doc
            .insert_block(
                prepend_container,
                None,
                NewBlock::paragraph(format!("prepend-{p_idx}")),
                &registry,
                &mut id_gen,
            )
            .expect("prepend");
        black_box(pid);
    }
    let prepend_200_total_us = duration_to_us(t_prep.elapsed());

    // 4. Subtree move across parents
    let subtree_move_us = if toggle_ids.len() >= 3 {
        let moving_toggle = toggle_ids[2];
        let dest_toggle = toggle_ids[0];
        let t_mv = Instant::now();
        doc.move_block(moving_toggle, ParentId::Block(dest_toggle), None, &registry)
            .expect("subtree move");
        let elapsed = duration_to_us(t_mv.elapsed());
        // Move back to Root to preserve flat scale structure
        doc.move_block(moving_toggle, ParentId::Root, None, &registry)
            .expect("move back");
        elapsed
    } else {
        0.0
    };

    // 5. Full derived index rebuild (`rebuild_indexes`)
    let t_reb = Instant::now();
    doc.rebuild_indexes();
    let rebuild_indexes_ms = duration_to_ms(t_reb.elapsed());

    // 6. Full JSON serialize + deserialize round-trip
    let t_ser = Instant::now();
    let encoded = encode_document(&doc).expect("encode");
    let serialize_ms = duration_to_ms(t_ser.elapsed());
    let payload_bytes = encoded.len();

    let t_de = Instant::now();
    let decoded = decode_document(&encoded, &registry).expect("decode");
    let deserialize_ms = duration_to_ms(t_de.elapsed());
    assert_eq!(decoded.block_count(), doc.block_count());

    BenchStats {
        block_scale: scale,
        lookup_ns,
        children_ns,
        append_insert_us,
        prepend_200_total_us,
        subtree_move_us,
        rebuild_indexes_ms,
        serialize_ms,
        deserialize_ms,
        payload_bytes,
    }
}

pub(crate) fn duration_to_us(d: Duration) -> f64 {
    d.as_secs_f64() * 1_000_000.0
}

pub(crate) fn duration_to_ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1_000.0
}
