/**
 * Internal carrier cache & FinalizationRegistry backstop (`@ravz/core/internal`, not exported).
 */

import {
  instantiateRavzWasm,
  type RavzWasmCarrier,
  type WasmInitOptions,
} from '@ravz/wasm';

let sharedCarrierPromise: Promise<RavzWasmCarrier> | null = null;
let sharedCarrierInstance: RavzWasmCarrier | null = null;

export async function getOrInitSharedCarrier(options?: WasmInitOptions): Promise<RavzWasmCarrier> {
  if (options?.wasmBytes || options?.wasmUrl) {
    return instantiateRavzWasm(options);
  }
  if (sharedCarrierInstance && !sharedCarrierInstance.isTrapped) {
    return sharedCarrierInstance;
  }
  if (!sharedCarrierPromise || sharedCarrierInstance?.isTrapped) {
    sharedCarrierPromise = instantiateRavzWasm(options).then((c) => {
      sharedCarrierInstance = c;
      return c;
    });
  }
  return sharedCarrierPromise;
}

export function resetSharedCarrier(): void {
  sharedCarrierPromise = null;
  sharedCarrierInstance = null;
}

export interface LeakBackstopHooks {
  onLeakedHandle?: (handleId: string) => void;
}

interface HeldHandleToken {
  readonly carrier: RavzWasmCarrier;
  readonly handleId: string;
  readonly hooks?: LeakBackstopHooks;
}

const finalizerRegistry: FinalizationRegistry<HeldHandleToken> | null =
  typeof FinalizationRegistry !== 'undefined'
    ? new FinalizationRegistry((held) => {
        // Backstop ONLY (§11, ADR-B07): explicit `dispose()` is mandatory; GC timing is never relied upon.
        held.hooks?.onLeakedHandle?.(held.handleId);
        if (!held.carrier.isTrapped) {
          held.carrier.dispose(held.handleId);
        }
      })
    : null;

export function registerFinalizerBackstop(
  target: object,
  unsubscribeToken: object,
  held: HeldHandleToken,
): void {
  finalizerRegistry?.register(target, held, unsubscribeToken);
}

export function unregisterFinalizerBackstop(unsubscribeToken: object): void {
  finalizerRegistry?.unregister(unsubscribeToken);
}
