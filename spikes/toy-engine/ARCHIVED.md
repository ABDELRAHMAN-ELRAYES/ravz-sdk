# Archived: Phase 0 Toy Engine (`spikes/toy-engine`)

Archived in **Phase 04 (`§2.5`, `§5.1` Row 6, `§18.4`)**.

All four Phase 0 skeleton vectors (`contracts/vectors/skeleton/skeleton-{batch,error,large,unicode}-001.json`), panic containment checks (`BND-011`), and deliberate wrong-target negative assertions are now executed directly against the production **`crates/ravz-api`** facade via:

- `crates/ravz-conformance/src/targets/api.rs` (`cargo test -p ravz-conformance --test conformance`)
- `tests/conformance/wasm/` (`@ravz/wasm` + `@ravz/core` WebAssembly runner)
- `tests/conformance/native-host/` (`ravz-uniffi` native C-ABI runner)
