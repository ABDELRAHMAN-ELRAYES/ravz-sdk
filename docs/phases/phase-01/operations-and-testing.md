# Phase 01 — Operations, Resource Limits & Testing

## 1. Resource Bounds & Hostile-Input Ceilings

| Limit / Constant | Default Value | Enforced In | Error Code on Violation |
| --- | --- | --- | --- |
| `MAX_NESTING_DEPTH` | `32` levels | `document.rs`, `transforms.rs`, `invariants.rs` | `STR-MAX-DEPTH` |
| `MAX_POSITION_KEY_LEN` | `64` ASCII bytes | `ordering.rs` (`new`, `between`) | `ORD-INVALID-KEY` (or triggers parent rebalance) |
| `MAX_URL_BYTES` | `4,096` bytes | `crates/ravz-doc/src/richtext/src/url.rs` | `TXT-UNSAFE-URL` |
| `CodecLimits::max_payload_bytes` | `33,554,432` (`32 MiB`) | `codec.rs` (pre-parse & encode) | `SER-LIMIT-EXCEEDED` |
| `CodecLimits::max_blocks` | `100,000` blocks | `codec.rs` (`encode` & `decode`) | `SER-LIMIT-EXCEEDED` |
| `CodecLimits::max_json_depth` | `64` nested containers | `codec.rs` (`parse_json_bounded` heap stack) | `SER-LIMIT-EXCEEDED` |
| `CodecLimits::max_block_text_bytes` | `1,048,576` (`1 MiB`) | `codec.rs` (`encode` & `decode`) | `SER-LIMIT-EXCEEDED` |

## 2. Verification & Test Suite Inventory

Run the complete verification gate via `make check`:

| Gate | Command | What It Verifies |
| --- | --- | --- |
| **Zero-Dep Audit** | `make zero-dep-audit` | Zero external crate sources in `Cargo.lock`; zero non-path dependencies in `Cargo.toml`; `crates/ravz-doc/src/richtext` has 0 deps; `crates/ravz-doc` depends only on `ravz-doc`. |
| **Lint & Panic Ban** | `make lint` | `rustfmt` check + `clippy --all-targets -D warnings` + non-test ban on `unwrap_used`, `expect_used`, and `panic` in `crates/ravz-doc/src/richtext` and `crates/ravz-doc`. |
| **Architecture** | `make architecture` | `#![forbid(unsafe_code)]`, zero `unsafe` blocks, inward `cargo tree` graph, ban on `std::{fs,net,env,process}` and `SystemTime`/`Instant` in domain crates, and 1-to-1 parity between `BlockRegistry` and `builtin-blocks.json`. |
| **Unit & Invariant Suite** | `cargo test -p ravz-doc -p ravz-doc` | Positive and negative tests covering every `ID-*`, `STR-*`, `ORD-*`, `SCH-*`, `TXT-*`, and `SER-*` error code, 250-prepend rebalance locality, max-depth chains, and index parity recovery. |
| **PRNG & Naive Oracle** | `cargo test -p ravz-conformance --lib` | **1,050 seeded PRNG runs** (12–28 mixed valid/invalid ops each) comparing `Document` step-by-step against `NaiveTreeOracle` (`Vec<NaiveNode>`) plus delta-debugging sequence shrinking (`shrink_sequence`). |
| **Conformance Vectors** | `make conformance` | Executes JSON conformance suites in `contracts/vectors/{rich-text-unicode,ordering,document-operations,serialization}/` and validates `specifications/` + `tests/perf/corpus/multilingual-sample.json`. |

## 3. Release Benchmark Summary (`tests/perf/baselines/RESULTS.md`)

Measured on 12th Gen Intel Core i7-12700H (`rustc 1.99.0`, `--release`):

| Scale (Blocks) | Lookup (`ns`) | Direct Children (`ns`) | Sibling Insert (`µs`) | 200 Prepends + Rebalance (`µs`) | Subtree Move (`µs`) | Index Rebuild (`ms`) | JSON Round-Trip (`ms`) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| **100** | 45 | 24 | 8.80 | 212.67 | 2.50 | 0.092 | 1.479 |
| **1,000** | 26 | 15 | 0.86 | 143.40 | 2.08 | 0.264 | 6.718 |
| **10,000** | 61 | 16 | 1.20 | 148.05 | 4.96 | 4.389 | 63.659 |
| **50,000** | 178 | 30 | 3.32 | 175.20 | 20.63 | 26.615 | 354.761 |

Full environment details and raw payload sizes are recorded in [`tests/perf/baselines/RESULTS.md`](../../../tests/perf/baselines/RESULTS.md).
