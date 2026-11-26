# Platform Contract: C-ABI Ownership, Memory Safety & Wire Rules (`bindings/ffi`)

**Contract Version:** `ffiAbiVersion: 1` (`contracts/versions.json`)  
**Header Source of Truth:** `bindings/ffi/include/ravz_ffi.h`

---

## 1. Mandatory Rules (`FFI-001` – `FFI-004`)

| Rule ID | Requirement | Verification |
| --- | --- | --- |
| `FFI-001` | Every `extern "C"` entry validates pointers/alignment/lengths before forming slices, documents `// SAFETY:`, and executes inside `std::panic::catch_unwind`. Panics map to `RAVZ_INTERNAL_PANIC` (`FFI-PANIC-CAUGHT`). | C++17 ASan selftest + `ravz-ffi` unit tests |
| `FFI-002` | Every non-empty `RavzOwnedBuffer` allocated by Rust (`*out_delta`, `*out_snapshot`, `*out_doc`, `*out_slice`, `*out_err`) MUST be freed exclusively via `ravz_buffer_free(buf)`. Passing zeroed `{ null, 0, 0 }` is a safe no-op. | C++ `UniqueRavzBuffer` RAII + 1,000-lifecycle ASan leak test |
| `FFI-003` | `ravz_editor_dispatch_command`, `ravz_editor_dispatch_intent`, `ravz_editor_set_selection`, `ravz_editor_set_mode`, `ravz_editor_undo`, and `ravz_editor_redo` MUST return **only** `changeSet`, `upsertedBlocks` (`inserted ∪ updated ∪ moved`), changed `parentChildren`, `selection`, `toolbar`, and `composition`—never the untouched document. | `ravz-ffi` test + `tests/perf/harness/ffi` payload size comparison |
| `FFI-004` | `ravz_editor_load_serialized` and `ravz_editor_export_serialized` execute full-document serialization ONLY at open/save boundaries. | C-ABI lifecycle tests |

---

## 2. Exported C-ABI Symbols

- `uint32_t ravz_abi_version(void);` -> `1`
- `RavzStatus ravz_editor_create(const uint8_t* config_ptr, size_t config_len, RavzEditorHandle** out_handle, RavzOwnedBuffer* out_err);`
- `void ravz_editor_destroy(RavzEditorHandle* handle);`
- `RavzStatus ravz_editor_get_state_snapshot(const RavzEditorHandle* handle, RavzOwnedBuffer* out_snapshot, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_load_serialized(RavzEditorHandle* handle, const uint8_t* doc_ptr, size_t doc_len, RavzOwnedBuffer* out_snapshot, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_export_serialized(const RavzEditorHandle* handle, RavzOwnedBuffer* out_doc, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_dispatch_command(RavzEditorHandle* handle, const uint8_t* cmd_ptr, size_t cmd_len, RavzOwnedBuffer* out_delta, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_dispatch_intent(RavzEditorHandle* handle, const uint8_t* intent_ptr, size_t intent_len, RavzOwnedBuffer* out_delta, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_set_selection(RavzEditorHandle* handle, const uint8_t* sel_ptr, size_t sel_len, RavzOwnedBuffer* out_delta, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_set_mode(RavzEditorHandle* handle, uint8_t mode_code, RavzOwnedBuffer* out_delta, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_undo(RavzEditorHandle* handle, RavzOwnedBuffer* out_delta, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_redo(RavzEditorHandle* handle, RavzOwnedBuffer* out_delta, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_can_execute(const RavzEditorHandle* handle, const uint8_t* cmd_ptr, size_t cmd_len, uint8_t* out_can_execute, RavzOwnedBuffer* out_err);`
- `RavzStatus ravz_editor_extract_slice(const RavzEditorHandle* handle, RavzOwnedBuffer* out_slice, RavzOwnedBuffer* out_err);`
- `void ravz_buffer_free(RavzOwnedBuffer buf);`
- `RavzStatus ravz_ffi_selftest_panic(RavzOwnedBuffer* out_err);`

---

## 3. FFI Error Taxonomy

| Code | `RavzStatus` | Meaning |
| --- | --- | --- |
| `FFI-NULL-POINTER` | `RAVZ_INVALID_ARG` (`1`) | Required pointer argument was null |
| `FFI-INVALID-UTF8` | `RAVZ_INVALID_ARG` (`1`) | Caller byte slice is invalid UTF-8 |
| `FFI-INVALID-WIRE` | `RAVZ_INVALID_ARG` (`1`) | Wire JSON payload malformed or unknown command/intent |
| `FFI-PAYLOAD-TOO-LARGE` | `RAVZ_INVALID_ARG` (`1`) | Wire payload exceeded `MAX_FFI_COMMAND_BYTES` (`4 MiB`) or `CodecLimits` (`32 MiB`) |
| `FFI-INVALID-MODE` | `RAVZ_INVALID_ARG` (`1`) | Mode integer was not `0` (`Editable`) or `1` (`ReadOnly`) |
| `FFI-PANIC-CAUGHT` | `RAVZ_INTERNAL_PANIC` (`3`) | Rust panic caught safely inside `catch_unwind` |
| Pass-through Domain Errors | `RAVZ_EDITOR_ERROR` (`2`) | Underlying Pillar 1 / Pillar 2 error (`TXT-*`, `STR-*`, `TX-*`, `CMD-*`, `SEL-*`, `CMP-*`, `HIS-*`, `EXT-*`) |
