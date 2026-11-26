#![forbid(unsafe_code)]
//! Headless Rust micro-benchmarks for Pillar 1 (`ravz-doc`) and Pillar 2 (`ravz-editor`)
//! across 100 / 1,000 / 10,000 / 50,000 synthetic mixed blocks.

mod document_bench;
mod editor_bench;
mod fixture;

pub use document_bench::{run_scale_benchmark, BenchStats};
pub use editor_bench::{
    run_insert_text_latency_bench, run_structural_editor_latency_bench, LatencySummary,
};
pub use fixture::build_synthetic_document;
