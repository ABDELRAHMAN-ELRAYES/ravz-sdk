/**
 * Framework-free `@ravz/core` editor lifecycle & narrow-protocol client (`§13.4`, `ADR-B01`).
 */
import type { RavzWasmCarrier, WasmHostCallbacks, WasmInitOptions } from '@ravz/wasm';
import { RavzError } from './errors.js';
import { type BatchFailurePolicy, type BatchResultWire, type BoundaryEventWire, type CommandPayload, type CoreHello, type CreateConfig, type HostHello, type IntentPayload, type LoadMode, type ProtocolRequest } from './generated/protocol.js';
import { type LeakBackstopHooks } from './internal/carrier_registry.js';
import { type RavzExternalStore } from './store.js';
export interface CreateCoreEditorOptions extends Omit<CreateConfig, 'protocol'> {
    readonly wasm?: WasmInitOptions;
    readonly carrier?: RavzWasmCarrier;
    readonly services?: WasmHostCallbacks;
    readonly devHooks?: LeakBackstopHooks;
}
export type CommandDispatchOutcome = {
    readonly status: 'applied';
    readonly data: Record<string, unknown>;
    readonly events: readonly BoundaryEventWire[];
} | {
    readonly status: 'not_applicable';
    readonly reason: string;
} | {
    readonly status: 'rejected';
    readonly error: RavzError;
};
export declare function negotiate(hello?: Partial<HostHello>, wasmOptions?: WasmInitOptions): Promise<CoreHello>;
export declare class RavzCoreEditor {
    readonly handleId: string;
    readonly store: RavzExternalStore;
    private readonly storeCtrl;
    private readonly carrier;
    private readonly services;
    private readonly finalizerToken;
    private nextBatchCounter;
    private isDisposedFlag;
    constructor(carrier: RavzWasmCarrier, handleId: string, initialEvent: BoundaryEventWire, services: WasmHostCallbacks | undefined, devHooks: LeakBackstopHooks | undefined);
    get isDisposed(): boolean;
    callBatch(requests: readonly ProtocolRequest[], options?: {
        batchId?: string;
        onError?: BatchFailurePolicy;
        timestampMs?: string;
    }): BatchResultWire;
    /**
     * Dispatches a single typed command in exactly ONE boundary crossing (`BND-018`).
     * Ordinary command rejections return `{ status: 'not_applicable' | 'rejected' }` without throwing (§13.5);
     * lifecycle, fault, and protocol errors throw `RavzError`.
     */
    dispatch(command: CommandPayload): CommandDispatchOutcome;
    /** Dispatches a single platform-neutral input intent in ONE boundary crossing (`BND-018`). */
    dispatchIntent(intent: IntentPayload): CommandDispatchOutcome;
    /** Moves caret along visual layout via host geometry callback (`§9.1`, `BND-019`). */
    moveCaretLayout(direction: 'up' | 'down' | 'left' | 'right' | 'lineStart' | 'lineEnd'): CommandDispatchOutcome;
    /** Executes multiple requests as one atomic all-or-nothing transaction (`group`, `BND-009`). */
    transaction(requests: readonly ProtocolRequest[]): CommandDispatchOutcome;
    loadDocument(documentJson: string, mode?: LoadMode): Record<string, unknown>;
    replaceDocument(documentJson: string, mode?: LoadMode): Record<string, unknown>;
    exportDocument(includeFingerprint?: boolean): {
        readonly documentJson: string;
        readonly revision: string;
        readonly fingerprint?: string;
    };
    resyncSnapshot(): Record<string, unknown>;
    drain(): readonly BoundaryEventWire[];
    /** Deterministic idempotent disposal (`BND-006`, `BND-020`). */
    dispose(): void;
}
export declare function createEditor(options?: CreateCoreEditorOptions): Promise<RavzCoreEditor>;
