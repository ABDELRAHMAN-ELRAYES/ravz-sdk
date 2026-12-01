//! Emits the canonical JSON conformance report for `skeleton` + `api` vectors executed through
//! `ravz-api` so WASM and Native C-ABI runners can assert byte-identical parity (`BND-017`).

use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();
    let vectors_dir = root.join("contracts/vectors");
    let report =
        ravz_conformance::targets::api::run_api_and_skeleton_canonical_report(&vectors_dir);
    println!("{report}");
}
