/**
 * Internal low-level pure-std WebAssembly carrier (`@ravz/wasm`, Phase 4 §13.2–§13.3).
 * SSR-safe: touches zero browser/DOM globals on module import.
 */
export interface HostGeometryCallbackInput {
    readonly epoch: string;
    readonly blockId: string;
    readonly offset: number;
    readonly direction: string;
}
export interface HostGeometryCallbackAnswer {
    readonly epoch: string;
    readonly targetBlockId: string;
    readonly targetUtf8Offset: number;
}
export interface WasmHostCallbacks {
    readonly onEntropy?: (dest: Uint8Array) => void;
    readonly onGeometry?: (query: HostGeometryCallbackInput) => HostGeometryCallbackAnswer | null;
    readonly onNotify?: (handleId: string, revision: string) => void;
    readonly onExtensionIdentity?: (extensionId: string) => string | null | undefined;
    readonly onExtensionHandler?: (requestJson: string) => string;
}
export interface WasmInitOptions {
    readonly wasmBytes?: Uint8Array | ArrayBuffer;
    readonly wasmUrl?: string | URL;
    readonly fetchImpl?: (input: string | URL) => Promise<{
        readonly ok: boolean;
        readonly status: number;
        readonly headers?: {
            get(name: string): string | null;
        };
        arrayBuffer(): Promise<ArrayBuffer>;
    }>;
}
export interface WasmCarrierErrorPayload {
    readonly code: string;
    readonly errorClass: string;
    readonly message?: string;
    readonly context: Record<string, string>;
}
export type WasmRawResult = {
    readonly ok: true;
    readonly json: string;
} | {
    readonly ok: false;
    readonly error: WasmCarrierErrorPayload;
};
export interface RavzWasmCarrier {
    readonly isTrapped: boolean;
    readonly memoryBytes: () => number;
    readonly crossingCount: () => number;
    readonly resetCrossingCount: () => void;
    readonly setActiveCallbacks: (cb: WasmHostCallbacks | undefined) => void;
    readonly negotiate: (helloJson: string) => WasmRawResult;
    readonly create: (configJson: string, flags: {
        hasGeometry: boolean;
        hasNotify: boolean;
        hasEntropy: boolean;
        hasExtensionHandlers?: boolean;
    }) => WasmRawResult;
    readonly call: (handleId: string, batchJson: string) => WasmRawResult;
    readonly drain: (handleId: string) => WasmRawResult;
    readonly dispose: (handleId: string) => WasmRawResult;
    readonly simulateTrapForTesting: () => void;
}
export declare function instantiateRavzWasm(options?: WasmInitOptions): Promise<RavzWasmCarrier>;
