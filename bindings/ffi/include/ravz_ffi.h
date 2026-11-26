#ifndef RAVZ_FFI_H
#define RAVZ_FFI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * Opaque heap-allocated handle owning a pure-Rust EditorEngine instance.
 * Owned by the caller; release via ravz_editor_destroy().
 */
typedef struct RavzEditorHandle RavzEditorHandle;

/**
 * Rust-owned UTF-8 byte buffer allocated on the Rust heap.
 * Must be released exclusively via ravz_buffer_free() or ravz_buffer_free_parts() (`FFI-002`).
 */
typedef struct {
  uint8_t* ptr;
  size_t len;
  size_t cap;
} RavzOwnedBuffer;

/**
 * Status code returned by every fallible FFI boundary function (`FFI-001`).
 */
typedef enum {
  RAVZ_OK = 0,
  RAVZ_INVALID_ARG = 1,
  RAVZ_EDITOR_ERROR = 2,
  RAVZ_INTERNAL_PANIC = 3
} RavzStatus;

/** Returns the normative C-ABI version (`1`). */
uint32_t ravz_abi_version(void);

/** Returns the normative cross-FFI extension manifest ABI version (`1`). */
uint32_t ravz_extension_abi_version(void);

/**
 * Creates a new EditorEngine handle from an optional UTF-8 JSON config object.
 * Caller owns `*out_handle` and any populated `*out_err` buffer.
 */
RavzStatus ravz_editor_create(
    const uint8_t* config_ptr,
    size_t config_len,
    RavzEditorHandle** out_handle,
    RavzOwnedBuffer* out_err);

/**
 * Creates a new EditorEngine handle with a declarative JSON ExtensionManifest validated and
 * sealed pre-init (`EXT-REG-SEALED`). Caller owns `*out_handle` and any populated `*out_err`.
 */
RavzStatus ravz_editor_create_with_extensions(
    const uint8_t* config_ptr,
    size_t config_len,
    const uint8_t* manifest_ptr,
    size_t manifest_len,
    RavzEditorHandle** out_handle,
    RavzOwnedBuffer* out_err);

/** Destroys an EditorEngine handle. Passing NULL is a safe no-op. */
void ravz_editor_destroy(RavzEditorHandle* handle);

/** Updates the monotonic millisecond clock on handles configured with manual/WASM clock mode. */
void ravz_editor_set_clock_ms(RavzEditorHandle* handle, uint64_t now_ms);

/**
 * Returns the full initial hydration snapshot (mount / reload use only) in `*out_snapshot`.
 */
RavzStatus ravz_editor_get_state_snapshot(const RavzEditorHandle* handle,
                                          RavzOwnedBuffer* out_snapshot,
                                          RavzOwnedBuffer* out_err);

/**
 * Validates and loads a canonical serialized JSON document into an existing handle (`FFI-004`).
 * Writes the new full hydration snapshot to `*out_snapshot`.
 */
RavzStatus ravz_editor_load_serialized(RavzEditorHandle* handle,
                                       const uint8_t* doc_ptr, size_t doc_len,
                                       RavzOwnedBuffer* out_snapshot,
                                       RavzOwnedBuffer* out_err);

/**
 * Validates a serialized JSON document against the editor's sealed BlockRegistry without
 * mutating state (`*out_result` receives `{"valid":true|false,...}`).
 */
RavzStatus ravz_editor_validate_serialized(const RavzEditorHandle* handle,
                                           const uint8_t* doc_ptr,
                                           size_t doc_len,
                                           RavzOwnedBuffer* out_result,
                                           RavzOwnedBuffer* out_err);

/**
 * Exports the canonical serialized JSON document (`FFI-004`) into `*out_doc`.
 */
RavzStatus ravz_editor_export_serialized(const RavzEditorHandle* handle,
                                         RavzOwnedBuffer* out_doc,
                                         RavzOwnedBuffer* out_err);

/**
 * Dispatches a JSON-encoded high-level Command and returns ONLY a compact ChangeSet delta
 * + touched block snapshots in `*out_delta` (`FFI-003`).
 */
RavzStatus ravz_editor_dispatch_command(RavzEditorHandle* handle,
                                        const uint8_t* cmd_ptr, size_t cmd_len,
                                        RavzOwnedBuffer* out_delta,
                                        RavzOwnedBuffer* out_err);

/**
 * Dispatches a JSON-encoded platform InputIntent (typing, IME composition,
 * UTF-16 ReplaceRange, Paste) and returns ONLY a compact delta in `*out_delta` (`FFI-003`).
 */
RavzStatus ravz_editor_dispatch_intent(RavzEditorHandle* handle,
                                       const uint8_t* intent_ptr,
                                       size_t intent_len,
                                       RavzOwnedBuffer* out_delta,
                                       RavzOwnedBuffer* out_err);

/**
 * Updates the active Selection (supports UTF-16 or UTF-8 offsets) and returns a delta.
 */
RavzStatus ravz_editor_set_selection(RavzEditorHandle* handle,
                                     const uint8_t* sel_ptr, size_t sel_len,
                                     RavzOwnedBuffer* out_delta,
                                     RavzOwnedBuffer* out_err);

/**
 * Switches editor mutability mode (`0` = Editable, `1` = ReadOnly) and returns a delta.
 */
RavzStatus ravz_editor_set_mode(RavzEditorHandle* handle, uint8_t mode_code,
                                RavzOwnedBuffer* out_delta,
                                RavzOwnedBuffer* out_err);

/** Undoes the top grouped history entry and returns ONLY a compact delta in `*out_delta`. */
RavzStatus ravz_editor_undo(RavzEditorHandle* handle,
                            RavzOwnedBuffer* out_delta,
                            RavzOwnedBuffer* out_err);

/** Redoes the top undone history entry and returns ONLY a compact delta in `*out_delta`. */
RavzStatus ravz_editor_redo(RavzEditorHandle* handle,
                            RavzOwnedBuffer* out_delta,
                            RavzOwnedBuffer* out_err);

/** Evaluates two-phase `Command::can_execute` without mutating state (`1` = true, `0` = false). */
RavzStatus ravz_editor_can_execute(const RavzEditorHandle* handle,
                                   const uint8_t* cmd_ptr, size_t cmd_len,
                                   uint8_t* out_can_execute,
                                   RavzOwnedBuffer* out_err);

/** Extracts a JSON-encoded DocumentSlice from the active selection for rich clipboard Copy/Cut. */
RavzStatus ravz_editor_extract_slice(const RavzEditorHandle* handle,
                                     RavzOwnedBuffer* out_slice,
                                     RavzOwnedBuffer* out_err);

/** Releases any RavzOwnedBuffer allocated by Rust (`FFI-002`). Safe on zeroed buffers. */
void ravz_buffer_free(RavzOwnedBuffer buf);

/** Releases a RavzOwnedBuffer by raw `(ptr, len, cap)` components (WASM linear-memory helper). */
void ravz_buffer_free_parts(uint8_t* ptr, size_t len, size_t cap);

/** Allocates `size` bytes in Rust/WASM linear memory for input marshaling. */
uint8_t* ravz_wasm_alloc(size_t size);

/** Deallocates a byte buffer previously allocated by `ravz_wasm_alloc(size)`. */
void ravz_wasm_dealloc(uint8_t* ptr, size_t size);

/**
 * Diagnostic panic-fence probe: intentionally panics inside `catch_unwind` to verify C-ABI
 * callers receive `RAVZ_INTERNAL_PANIC` (`FFI-PANIC-CAUGHT`) instead of UB.
 */
RavzStatus ravz_ffi_selftest_panic(RavzOwnedBuffer* out_err);

#ifdef __cplusplus
}
#endif

#endif /* RAVZ_FFI_H */
