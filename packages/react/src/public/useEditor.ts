import { useEffect, useRef, useState } from 'react';
import { initRavzWasm, isRavzWasmInitialized } from '../wasm/WasmBridge';
import type { CreateEditorOptions } from './createEditor';
import { createEditor, RavzEditor } from './createEditor';

export interface UseEditorOptions extends CreateEditorOptions {
  /** Optional custom URL or bytes for `ravz_ffi.wasm` when auto-initializing in browser. */
  readonly wasmUrl?: string | URL | BufferSource | WebAssembly.Module | undefined;
}

/**
 * React lifecycle hook creating and deterministically destroying a {@link RavzEditor} instance.
 * If `initRavzWasm()` was already awaited at app startup, returns `RavzEditor` synchronously on first render!
 * If WASM is not yet initialized, automatically calls `initRavzWasm()` and returns `null` briefly until ready.
 */
export function useEditor(
  options: UseEditorOptions = {},
  deps: readonly unknown[] = [],
): RavzEditor | null {
  const [wasmReady, setWasmReady] = useState<boolean>(
    () => Boolean(options.nativeHost) || isRavzWasmInitialized(),
  );
  const editorRef = useRef<RavzEditor | null>(null);
  const [, forceTick] = useState(0);

  useEffect(() => {
    if (wasmReady) return;
    let cancelled = false;
    void initRavzWasm(options.wasmUrl).then(() => {
      if (!cancelled) setWasmReady(true);
    });
    return () => {
      cancelled = true;
    };
  }, [wasmReady, options.wasmUrl]);

  if (wasmReady && (editorRef.current === null || editorRef.current.isDestroyed())) {
    editorRef.current = createEditor(options);
  }

  useEffect(() => {
    if (!wasmReady) return;
    let active = editorRef.current;
    if (active === null || active.isDestroyed()) {
      active = createEditor(options);
      editorRef.current = active;
      forceTick((n) => n + 1);
    }
    return () => {
      active?.destroy();
      if (editorRef.current === active) {
        editorRef.current = null;
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wasmReady, ...deps]);

  return editorRef.current;
}
