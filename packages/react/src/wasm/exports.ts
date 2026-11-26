/** Raw WASM function exports and low-level memory helpers. */

export interface RavzWasmExports {
  readonly memory: WebAssembly.Memory;
  ravz_abi_version(): number;
  ravz_extension_abi_version(): number;
  ravz_wasm_alloc(len: number): number;
  ravz_wasm_dealloc(ptr: number, cap: number): void;
  ravz_buffer_free_parts(ptr: number, len: number, cap: number): void;
  ravz_editor_create(
    cfgPtr: number,
    cfgLen: number,
    outHandlePtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_create_with_extensions(
    cfgPtr: number,
    cfgLen: number,
    manifestPtr: number,
    manifestLen: number,
    outHandlePtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_destroy(handle: number): void;
  ravz_editor_set_clock_ms(handle: number, nowMs: bigint): void;
  ravz_editor_get_state_snapshot(handle: number, outPtr: number, errOutPtr: number): number;
  ravz_editor_load_serialized(
    handle: number,
    docPtr: number,
    docLen: number,
    outPtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_validate_serialized(
    handle: number,
    docPtr: number,
    docLen: number,
    outPtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_export_serialized(handle: number, outPtr: number, errOutPtr: number): number;
  ravz_editor_dispatch_command(
    handle: number,
    cmdPtr: number,
    cmdLen: number,
    outPtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_dispatch_intent(
    handle: number,
    intentPtr: number,
    intentLen: number,
    outPtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_can_execute(
    handle: number,
    cmdPtr: number,
    cmdLen: number,
    outBoolPtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_set_selection(
    handle: number,
    selPtr: number,
    selLen: number,
    outPtr: number,
    errOutPtr: number,
  ): number;
  ravz_editor_set_mode(handle: number, mode: number, outPtr: number, errOutPtr: number): number;
  ravz_editor_undo(handle: number, outPtr: number, errOutPtr: number): number;
  ravz_editor_redo(handle: number, outPtr: number, errOutPtr: number): number;
  ravz_editor_extract_slice(handle: number, outPtr: number, errOutPtr: number): number;
}

/** Byte size of an `OwnedBuffer` struct on wasm32 (3 × u32: ptr, len, cap). */
export const OWNED_BUFFER_SIZE = 12;

export const wasmEncoder = new TextEncoder();
export const wasmDecoder = new TextDecoder('utf-8');
