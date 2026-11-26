import type { RavzNativeHost } from '../bridge/types';
import { RavzSdkError } from '../types/wire';
import type { RavzWasmExports } from './exports';
import { createHostFromExports } from './hostFactory';

let cachedHost: RavzNativeHost | null = null;
let cachedExports: RavzWasmExports | null = null;
let pendingInit: Promise<RavzNativeHost> | null = null;

/** Returns `true` once `initRavzWasm()` or `initRavzWasmSync()` has instantiated `ravz_ffi.wasm`. */
export function isRavzWasmInitialized(): boolean {
  return cachedHost !== null;
}

/** Returns the current WASM linear memory size in bytes (`0` if uninitialized). */
export function getRavzWasmMemoryBytes(): number {
  return cachedExports ? cachedExports.memory.buffer.byteLength : 0;
}

/** Synchronously instantiates `ravz_ffi.wasm` from bytes or a compiled `WebAssembly.Module`. */
export function initRavzWasmSync(source: BufferSource | WebAssembly.Module): RavzNativeHost {
  if (cachedHost) return cachedHost;
  const mod = source instanceof WebAssembly.Module ? source : new WebAssembly.Module(source);
  const instance = new WebAssembly.Instance(mod, {});
  cachedExports = instance.exports as unknown as RavzWasmExports;
  cachedHost = createHostFromExports(cachedExports);
  return cachedHost;
}

async function readLocalFileBytes(fileUrl: URL): Promise<BufferSource> {
  const dynImport = new Function('s', 'return import(s)') as (
    s: string,
  ) => Promise<{ readFile(path: URL): Promise<BufferSource> }>;
  const fsMod = await dynImport('node:fs/promises');
  return fsMod.readFile(fileUrl);
}

/**
 * Asynchronously loads and instantiates the pure-Rust `ravz_ffi.wasm` engine once per tab/process.
 */
export async function initRavzWasm(
  source?: BufferSource | WebAssembly.Module | string | URL,
): Promise<RavzNativeHost> {
  if (cachedHost) return cachedHost;
  if (pendingInit) return pendingInit;

  pendingInit = (async () => {
    let instance: WebAssembly.Instance;
    if (source instanceof WebAssembly.Module) {
      instance = await WebAssembly.instantiate(source, {});
    } else if (source !== undefined && typeof source !== 'string' && !(source instanceof URL)) {
      const res = await WebAssembly.instantiate(source, {});
      instance = res.instance;
    } else {
      const resolvedUrl =
        source instanceof URL
          ? source
          : typeof source === 'string'
            ? new URL(source, typeof location !== 'undefined' ? location.href : import.meta.url)
            : new URL('../../wasm/ravz_ffi.wasm', import.meta.url);
      if (resolvedUrl.protocol === 'file:') {
        const bytes = await readLocalFileBytes(resolvedUrl);
        const res = await WebAssembly.instantiate(bytes, {});
        instance = res.instance;
      } else {
        const response = await fetch(resolvedUrl.toString());
        if (!response.ok) {
          throw new RavzSdkError(
            'FFI-WASM-LOAD-FAILED',
            `Failed to fetch ravz_ffi.wasm from ${resolvedUrl.toString()} (HTTP ${response.status})`,
          );
        }
        if (
          typeof WebAssembly.instantiateStreaming === 'function' &&
          response.headers.get('content-type')?.includes('application/wasm')
        ) {
          const streamed = await WebAssembly.instantiateStreaming(response, {});
          instance = streamed.instance;
        } else {
          const buf = await response.arrayBuffer();
          const res = await WebAssembly.instantiate(buf, {});
          instance = res.instance;
        }
      }
    }

    cachedExports = instance.exports as unknown as RavzWasmExports;
    cachedHost = createHostFromExports(cachedExports);
    return cachedHost;
  })().finally(() => {
    pendingInit = null;
  });

  return pendingInit;
}

/** Returns the initialized WASM host or throws `FFI-HOST-UNAVAILABLE`. */
export function getRavzWasmHost(): RavzNativeHost {
  if (!cachedHost) {
    throw new RavzSdkError(
      'FFI-HOST-UNAVAILABLE',
      'Ravz WASM engine is not initialized yet. Await `initRavzWasm()` before calling `createEditor()`, or use the `useEditor()` hook.',
    );
  }
  return cachedHost;
}
