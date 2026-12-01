/**
 * Framework-free external-store contract with slice-flag-gated selector subscriptions
 * (`@ravz/core/store.ts`, §13.6, ADR-B09).
 */
import { type CoreSnapshot, type SliceKey } from './events.js';
import type { BoundaryEventWire, SliceFlags, StateSlicesWire } from './generated/protocol.js';
export type StoreListener = () => void;
export interface RavzExternalStore {
    /** Standard `useSyncExternalStore`-compatible subscription returning an idempotent `unsubscribe`. */
    subscribe(listener: StoreListener): () => void;
    /** Referentially stable snapshot between state changes (§13.6). */
    getSnapshot(): CoreSnapshot;
    /**
     * Slice-flag-aware selector subscription: skips invoking `selector` altogether when `slice`
     * did not change in the committed batch (`O(1)` flag check, zero deep comparison).
     */
    subscribeSelector<T>(slice: SliceKey, selector: (snapshot: CoreSnapshot) => T, listener: (selected: T) => void, isEqual?: (a: T, b: T) => boolean): () => void;
}
export declare class CoreStoreController implements RavzExternalStore {
    private snapshot;
    private readonly rawListeners;
    private readonly selectorListeners;
    private notifying;
    private disposed;
    private readonly deferredTasks;
    constructor(initial: CoreSnapshot);
    get isNotifying(): boolean;
    getSnapshot(): CoreSnapshot;
    subscribe(listener: StoreListener): () => void;
    subscribeSelector<T>(slice: SliceKey, selector: (snapshot: CoreSnapshot) => T, listener: (selected: T) => void, isEqual?: (a: T, b: T) => boolean): () => void;
    /**
     * Queues a follow-up action dispatched by a listener during notification so listeners never
     * observe half-applied state (no tearing, §13.6).
     */
    enqueueDuringNotify(task: () => void): void;
    commitBatch(events: readonly BoundaryEventWire[], slices: StateSlicesWire, flags: SliceFlags): void;
    dispose(): void;
}
