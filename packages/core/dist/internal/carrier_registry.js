/**
 * Internal carrier cache & FinalizationRegistry backstop (`@ravz/core/internal`, not exported).
 */
import { instantiateRavzWasm, } from '@ravz/wasm';
let sharedCarrierPromise = null;
let sharedCarrierInstance = null;
export async function getOrInitSharedCarrier(options) {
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
export function resetSharedCarrier() {
    sharedCarrierPromise = null;
    sharedCarrierInstance = null;
}
const finalizerRegistry = typeof FinalizationRegistry !== 'undefined'
    ? new FinalizationRegistry((held) => {
        // Backstop ONLY (§11, ADR-B07): explicit `dispose()` is mandatory; GC timing is never relied upon.
        held.hooks?.onLeakedHandle?.(held.handleId);
        if (!held.carrier.isTrapped) {
            held.carrier.dispose(held.handleId);
        }
    })
    : null;
export function registerFinalizerBackstop(target, unsubscribeToken, held) {
    finalizerRegistry?.register(target, held, unsubscribeToken);
}
export function unregisterFinalizerBackstop(unsubscribeToken) {
    finalizerRegistry?.unregister(unsubscribeToken);
}
