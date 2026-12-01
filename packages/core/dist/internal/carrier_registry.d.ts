/**
 * Internal carrier cache & FinalizationRegistry backstop (`@ravz/core/internal`, not exported).
 */
import { type RavzWasmCarrier, type WasmInitOptions } from '@ravz/wasm';
export declare function getOrInitSharedCarrier(options?: WasmInitOptions): Promise<RavzWasmCarrier>;
export declare function resetSharedCarrier(): void;
export interface LeakBackstopHooks {
    onLeakedHandle?: (handleId: string) => void;
}
interface HeldHandleToken {
    readonly carrier: RavzWasmCarrier;
    readonly handleId: string;
    readonly hooks?: LeakBackstopHooks;
}
export declare function registerFinalizerBackstop(target: object, unsubscribeToken: object, held: HeldHandleToken): void;
export declare function unregisterFinalizerBackstop(unsubscribeToken: object): void;
export {};
