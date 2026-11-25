# ADR-F03: Panic-Fence `catch_unwind` + `RavzStatus` Mapping

- **Status:** Accepted (Phase 03)
- **Context:** Unwinding a Rust panic across `extern "C"` into C++/JSI is undefined behavior.
- **Decision:** Every `extern "C"` entrypoint in `bindings/ffi/src/lib.rs` executes inside `std::panic::catch_unwind`, validates pointers/UTF-8/bounds before creating slices, and returns deterministic `RavzStatus` values (`RAVZ_OK=0`, `RAVZ_INVALID_ARG=1`, `RAVZ_EDITOR_ERROR=2`, `RAVZ_INTERNAL_PANIC=3`) alongside structured `{"code","message"}` errors.
- **Consequences:** Verified via `ravz_ffi_selftest_panic` in C++17 ASan tests (`FFI-PANIC-CAUGHT`).
- **When to Revisit:** Never.
