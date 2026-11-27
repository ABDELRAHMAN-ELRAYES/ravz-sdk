# ADR-F01: Hand-Written `extern "C"` C-ABI with Opaque Handles & `RavzOwnedBuffer`

- **Status:** Accepted (Phase 03)
- **Context:** `ravz-sdk` targets React Native JSI (Part 3), plus Kotlin JNI, Swift, and Dart FFI (Part 6), while obeying a strict zero external crate rule.
- **Decision:** Expose a compact, hand-written C99 header (`bindings/ffi/include/ravz_ffi.h`) using opaque `RavzEditorHandle*` pointers and Rust-allocated `RavzOwnedBuffer` structs freed exclusively via `ravz_buffer_free`. C++ wraps both in move-only RAII (`UniqueEditorHandle`, `UniqueRavzBuffer`).
- **Consequences:** Zero codegen crate dependencies (`cbindgen`/`uniffi` unnecessary), explicit memory ownership verified cleanly under ASan/LSan, and direct reuse across JSI, JNI, Swift, and Dart.
- **When to Revisit:** Never without evaluating all 4 target platform bindings together.
