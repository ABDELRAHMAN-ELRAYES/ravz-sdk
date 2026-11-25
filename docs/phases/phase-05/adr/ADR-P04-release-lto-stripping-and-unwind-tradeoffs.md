# ADR-P04: Full LTO, Symbol Stripping, Path Remapping & Mandatory `panic = "unwind"`

- **Status:** Accepted (Phase 05)
- **Context:** Reducing native binary footprint (`REL-001`) while preserving FFI safety (`FFI-PANIC-CAUGHT` via `std::panic::catch_unwind`) requires careful release profile configuration. Setting `panic = "abort"` shrinks binaries further but silently disables `catch_unwind`, turning trapped panics into immediate process aborts (UB across `extern "C"`).
- **Decision:** Configure root `[profile.release]` with `opt-level = 3`, `lto = true`, `codegen-units = 1`, and **`panic = "unwind"`**. Pair this with `--remap-path-prefix` (`RUSTFLAGS`) so workstation paths are stripped, archive unstripped `.debug` artifacts under `target/symbols/`, and strip shipped binaries with `strip --strip-unneeded` / `llvm-strip` (`1,351,240 bytes` on host x86_64 `.so`).
- **Consequences:** Distributed native libraries stay comfortably under the `1.5 MiB` ceiling, zero workstation paths leak (`verify-bundle-size.sh`), crash symbols remain archived for triage, and every C-ABI panic fence remains 100% functional.
- **When to Revisit:** Only if C-ABI contract drops `catch_unwind` recovery guarantees.
