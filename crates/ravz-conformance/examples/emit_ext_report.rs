//! Emits the canonical JSON conformance report for all Phase 5 `ext` vectors executed through
//! `ravz-api` so WASM (`@ravz/core`) and Native C-ABI (`ravz-uniffi`) runners can assert
//! byte-identical cross-binding parity (`Phase 5 §15.3`, `§17`).

use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();
    let vectors_dir = root.join("contracts/vectors");
    let report = ravz_conformance::targets::ext::run_ext_canonical_report(&vectors_dir);
    println!("{report}");
}
