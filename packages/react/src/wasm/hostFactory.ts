import type { RavzNativeEditorHandle, RavzNativeHost } from '../bridge/types';
import { RavzSdkError } from '../types/wire';
import type { RavzWasmExports } from './exports';
import { OWNED_BUFFER_SIZE, wasmDecoder, wasmEncoder } from './exports';

export function nowMonotonicMs(): bigint {
  const ms =
    typeof performance !== 'undefined' && typeof performance.now === 'function'
      ? Math.max(0, Math.floor(performance.now()))
      : Date.now();
  return BigInt(ms);
}

/** Wraps a validated set of WASM exports into the `RavzNativeHost` adapter. */
export function createHostFromExports(wasm: RavzWasmExports): RavzNativeHost {
  const activeHandles = new Set<number>();

  function writeUtf8(str: string): { ptr: number; len: number } {
    const bytes = wasmEncoder.encode(str);
    if (bytes.byteLength === 0) {
      return { ptr: 0, len: 0 };
    }
    const ptr = wasm.ravz_wasm_alloc(bytes.byteLength) >>> 0;
    if (ptr === 0) {
      throw new RavzSdkError('FFI-ALLOC-FAILED', 'WASM allocator returned null pointer');
    }
    new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
    return { ptr, len: bytes.byteLength };
  }

  function freeInput(slice: { ptr: number; len: number }): void {
    if (slice.ptr !== 0 && slice.len > 0) {
      wasm.ravz_wasm_dealloc(slice.ptr, slice.len);
    }
  }

  function readAndFreeOwnedBuffer(structPtr: number): string {
    const dv = new DataView(wasm.memory.buffer, structPtr, OWNED_BUFFER_SIZE);
    const ptr = dv.getUint32(0, true);
    const len = dv.getUint32(4, true);
    const cap = dv.getUint32(8, true);
    if (ptr === 0 || cap === 0) {
      return '';
    }
    try {
      if (len === 0) return '';
      const slice = new Uint8Array(wasm.memory.buffer, ptr, len);
      return wasmDecoder.decode(slice);
    } finally {
      wasm.ravz_buffer_free_parts(ptr, len, cap);
    }
  }

  function throwFromErrBuffer(status: number, errStructPtr: number): never {
    const errJson = readAndFreeOwnedBuffer(errStructPtr);
    if (errJson) {
      let parsed: { code?: string; message?: string } | null = null;
      try {
        parsed = JSON.parse(errJson) as { code?: string; message?: string };
      } catch {
        // fall through
      }
      if (parsed && typeof parsed.code === 'string') {
        throw new RavzSdkError(parsed.code, parsed.message ?? `WASM FFI error (${status})`);
      }
      throw new RavzSdkError('FFI-ERROR', errJson);
    }
    throw new RavzSdkError('FFI-ERROR', `WASM FFI call failed with status ${status}`);
  }

  function callOutAndErr(invoke: (outPtr: number, errPtr: number) => number): string {
    const scratch = wasm.ravz_wasm_alloc(OWNED_BUFFER_SIZE * 2) >>> 0;
    const outPtr = scratch;
    const errPtr = scratch + OWNED_BUFFER_SIZE;
    new Uint8Array(wasm.memory.buffer, scratch, OWNED_BUFFER_SIZE * 2).fill(0);
    try {
      const status = invoke(outPtr, errPtr);
      if (status !== 0) {
        readAndFreeOwnedBuffer(outPtr);
        throwFromErrBuffer(status, errPtr);
      }
      readAndFreeOwnedBuffer(errPtr);
      return readAndFreeOwnedBuffer(outPtr);
    } finally {
      wasm.ravz_wasm_dealloc(scratch, OWNED_BUFFER_SIZE * 2);
    }
  }

  function makeEditorHandle(ptrHandle: number): RavzNativeEditorHandle {
    let alive = true;
    const assertAlive = (): number => {
      if (!alive || !activeHandles.has(ptrHandle)) {
        throw new RavzSdkError('JSI-HANDLE-DESTROYED', 'WASM editor handle has already been destroyed');
      }
      return ptrHandle;
    };

    return {
      destroy() {
        if (!alive) return;
        alive = false;
        if (activeHandles.delete(ptrHandle)) {
          wasm.ravz_editor_destroy(ptrHandle);
        }
      },
      setClockMs(nowMs: number) {
        const h = assertAlive();
        wasm.ravz_editor_set_clock_ms(h, BigInt(Math.max(0, Math.floor(nowMs))));
      },
      getStateSnapshot() {
        const h = assertAlive();
        return callOutAndErr((outPtr, errPtr) => wasm.ravz_editor_get_state_snapshot(h, outPtr, errPtr));
      },
      loadSerialized(docJson: string) {
        const h = assertAlive();
        const docSlice = writeUtf8(docJson);
        try {
          return callOutAndErr((outPtr, errPtr) =>
            wasm.ravz_editor_load_serialized(h, docSlice.ptr, docSlice.len, outPtr, errPtr),
          );
        } finally {
          freeInput(docSlice);
        }
      },
      validateSerialized(docJson: string) {
        const h = assertAlive();
        const docSlice = writeUtf8(docJson);
        try {
          return callOutAndErr((outPtr, errPtr) =>
            wasm.ravz_editor_validate_serialized(h, docSlice.ptr, docSlice.len, outPtr, errPtr),
          );
        } finally {
          freeInput(docSlice);
        }
      },
      exportSerialized() {
        const h = assertAlive();
        return callOutAndErr((outPtr, errPtr) => wasm.ravz_editor_export_serialized(h, outPtr, errPtr));
      },
      dispatchCommand(cmdJson: string) {
        const h = assertAlive();
        wasm.ravz_editor_set_clock_ms(h, nowMonotonicMs());
        const cmdSlice = writeUtf8(cmdJson);
        try {
          return callOutAndErr((outPtr, errPtr) =>
            wasm.ravz_editor_dispatch_command(h, cmdSlice.ptr, cmdSlice.len, outPtr, errPtr),
          );
        } finally {
          freeInput(cmdSlice);
        }
      },
      dispatchIntent(intentJson: string) {
        const h = assertAlive();
        wasm.ravz_editor_set_clock_ms(h, nowMonotonicMs());
        const intentSlice = writeUtf8(intentJson);
        try {
          return callOutAndErr((outPtr, errPtr) =>
            wasm.ravz_editor_dispatch_intent(h, intentSlice.ptr, intentSlice.len, outPtr, errPtr),
          );
        } finally {
          freeInput(intentSlice);
        }
      },
      setSelection(selJson: string) {
        const h = assertAlive();
        const selSlice = writeUtf8(selJson);
        try {
          return callOutAndErr((outPtr, errPtr) =>
            wasm.ravz_editor_set_selection(h, selSlice.ptr, selSlice.len, outPtr, errPtr),
          );
        } finally {
          freeInput(selSlice);
        }
      },
      setMode(modeCode: number) {
        const h = assertAlive();
        return callOutAndErr((outPtr, errPtr) => wasm.ravz_editor_set_mode(h, modeCode, outPtr, errPtr));
      },
      undo() {
        const h = assertAlive();
        wasm.ravz_editor_set_clock_ms(h, nowMonotonicMs());
        return callOutAndErr((outPtr, errPtr) => wasm.ravz_editor_undo(h, outPtr, errPtr));
      },
      redo() {
        const h = assertAlive();
        wasm.ravz_editor_set_clock_ms(h, nowMonotonicMs());
        return callOutAndErr((outPtr, errPtr) => wasm.ravz_editor_redo(h, outPtr, errPtr));
      },
      canExecute(cmdJson: string) {
        const h = assertAlive();
        const cmdSlice = writeUtf8(cmdJson);
        const scratch = wasm.ravz_wasm_alloc(OWNED_BUFFER_SIZE + 4) >>> 0;
        const outBoolPtr = scratch;
        const errPtr = scratch + 4;
        new Uint8Array(wasm.memory.buffer, scratch, OWNED_BUFFER_SIZE + 4).fill(0);
        try {
          const status = wasm.ravz_editor_can_execute(h, cmdSlice.ptr, cmdSlice.len, outBoolPtr, errPtr);
          if (status !== 0) {
            throwFromErrBuffer(status, errPtr);
          }
          readAndFreeOwnedBuffer(errPtr);
          return new Uint8Array(wasm.memory.buffer, outBoolPtr, 1)[0] === 1;
        } finally {
          freeInput(cmdSlice);
          wasm.ravz_wasm_dealloc(scratch, OWNED_BUFFER_SIZE + 4);
        }
      },
      extractSlice() {
        const h = assertAlive();
        return callOutAndErr((outPtr, errPtr) => wasm.ravz_editor_extract_slice(h, outPtr, errPtr));
      },
    };
  }

  return {
    abiVersion() {
      return wasm.ravz_abi_version();
    },
    extensionAbiVersion() {
      return wasm.ravz_extension_abi_version();
    },
    createEditor(configJson?: string, manifestJson?: string) {
      const scratch = wasm.ravz_wasm_alloc(OWNED_BUFFER_SIZE + 4) >>> 0;
      const outHandlePtr = scratch;
      const errPtr = scratch + 4;
      new Uint8Array(wasm.memory.buffer, scratch, OWNED_BUFFER_SIZE + 4).fill(0);
      const cfgSlice = configJson ? writeUtf8(configJson) : { ptr: 0, len: 0 };
      const manifestSlice = manifestJson ? writeUtf8(manifestJson) : { ptr: 0, len: 0 };
      try {
        const status =
          manifestJson !== undefined
            ? wasm.ravz_editor_create_with_extensions(
                cfgSlice.ptr,
                cfgSlice.len,
                manifestSlice.ptr,
                manifestSlice.len,
                outHandlePtr,
                errPtr,
              )
            : wasm.ravz_editor_create(cfgSlice.ptr, cfgSlice.len, outHandlePtr, errPtr);
        if (status !== 0) {
          throwFromErrBuffer(status, errPtr);
        }
        readAndFreeOwnedBuffer(errPtr);
        const handle = new DataView(wasm.memory.buffer, outHandlePtr, 4).getUint32(0, true);
        activeHandles.add(handle);
        wasm.ravz_editor_set_clock_ms(handle, nowMonotonicMs());
        return makeEditorHandle(handle);
      } finally {
        freeInput(manifestSlice);
        freeInput(cfgSlice);
        wasm.ravz_wasm_dealloc(scratch, OWNED_BUFFER_SIZE + 4);
      }
    },
  };
}
