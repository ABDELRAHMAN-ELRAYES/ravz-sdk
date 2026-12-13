/**
 * Framework-free external-store contract with slice-flag-gated selector subscriptions
 * (`@ravz/core/store.ts`, §13.6, ADR-B09).
 */

import {
  applyBatchEventsAndSlices,
  type CoreSnapshot,
  type SliceKey,
} from './events';
import type { BoundaryEventWire, SliceFlags, StateSlicesWire } from './generated/protocol';

export type StoreListener = () => void;

interface SelectorRegistration<T> {
  readonly slice: SliceKey;
  readonly selector: (snap: CoreSnapshot) => T;
  readonly isEqual: (a: T, b: T) => boolean;
  readonly listener: (value: T) => void;
  lastValue: T;
  active: boolean;
}

interface RawRegistration {
  readonly listener: StoreListener;
  active: boolean;
}

export interface RavzExternalStore {
  /** Standard `useSyncExternalStore`-compatible subscription returning an idempotent `unsubscribe`. */
  subscribe(listener: StoreListener): () => void;
  /** Referentially stable snapshot between state changes (§13.6). */
  getSnapshot(): CoreSnapshot;
  /**
   * Slice-flag-aware selector subscription: skips invoking `selector` altogether when `slice`
   * did not change in the committed batch (`O(1)` flag check, zero deep comparison).
   */
  subscribeSelector<T>(
    slice: SliceKey,
    selector: (snapshot: CoreSnapshot) => T,
    listener: (selected: T) => void,
    isEqual?: (a: T, b: T) => boolean,
  ): () => void;
}

export class CoreStoreController implements RavzExternalStore {
  private snapshot: CoreSnapshot;
  private readonly rawListeners = new Map<StoreListener, RawRegistration>();
  private readonly selectorListeners = new Set<SelectorRegistration<unknown>>();
  private notifying = false;
  private disposed = false;
  private readonly deferredTasks: Array<() => void> = [];

  public constructor(initial: CoreSnapshot) {
    this.snapshot = initial;
  }

  public get isNotifying(): boolean {
    return this.notifying;
  }

  public getSnapshot(): CoreSnapshot {
    return this.snapshot;
  }

  public subscribe(listener: StoreListener): () => void {
    if (this.disposed) {
      return () => { };
    }
    // Double-subscribing the same function reference is deduplicated deterministically (§13.6)
    let reg = this.rawListeners.get(listener);
    if (!reg || !reg.active) {
      reg = { listener, active: true };
      this.rawListeners.set(listener, reg);
    }
    const activeReg = reg;
    let unsubscribed = false;
    return () => {
      if (unsubscribed) return;
      unsubscribed = true;
      activeReg.active = false;
      if (this.rawListeners.get(listener) === activeReg) {
        this.rawListeners.delete(listener);
      }
    };
  }

  public subscribeSelector<T>(
    slice: SliceKey,
    selector: (snapshot: CoreSnapshot) => T,
    listener: (selected: T) => void,
    isEqual: (a: T, b: T) => boolean = Object.is,
  ): () => void {
    if (this.disposed) {
      return () => { };
    }
    const entry: SelectorRegistration<T> = {
      slice,
      selector,
      isEqual,
      listener,
      lastValue: selector(this.snapshot),
      active: true,
    };
    this.selectorListeners.add(entry as SelectorRegistration<unknown>);
    let unsubscribed = false;
    return () => {
      if (unsubscribed) return;
      unsubscribed = true;
      entry.active = false;
      this.selectorListeners.delete(entry as SelectorRegistration<unknown>);
    };
  }

  /**
   * Queues a follow-up action dispatched by a listener during notification so listeners never
   * observe half-applied state (no tearing, §13.6).
   */
  public enqueueDuringNotify(task: () => void): void {
    if (this.deferredTasks.length < 64) {
      this.deferredTasks.push(task);
    }
  }

  public commitBatch(
    events: readonly BoundaryEventWire[],
    slices: StateSlicesWire,
    flags: SliceFlags,
  ): void {
    if (this.disposed) return;
    const prev = this.snapshot;
    const { next, documentChanged } = applyBatchEventsAndSlices(prev, events, slices, flags);
    if (next === prev) return;
    this.snapshot = next;

    this.notifying = true;
    try {
      // Snapshot current listener sets so subscribe/unsubscribe during notification is deterministic
      const rawSnapshot = Array.from(this.rawListeners.values());
      for (const reg of rawSnapshot) {
        if (this.disposed) break;
        if (reg.active) {
          reg.listener();
        }
      }

      const selSnapshot = Array.from(this.selectorListeners);
      for (const reg of selSnapshot) {
        if (this.disposed) break;
        if (!reg.active) continue;
        // Skip unchanged slices strictly via sliceFlags without invoking selector or deep-comparing (§8.6, §13.6)!
        const sliceDirty =
          reg.slice === 'document' ? documentChanged : Boolean(flags[reg.slice]);
        if (!sliceDirty) continue;
        const nextVal = reg.selector(this.snapshot);
        if (!reg.isEqual(reg.lastValue, nextVal)) {
          reg.lastValue = nextVal;
          reg.listener(nextVal);
        }
      }
    } finally {
      this.notifying = false;
    }

    // Drain any dispatches queued during listener notification after pass completes (§13.6)
    while (!this.disposed && this.deferredTasks.length > 0) {
      const task = this.deferredTasks.shift();
      task?.();
    }
  }

  public dispose(): void {
    this.disposed = true;
    this.rawListeners.clear();
    this.selectorListeners.clear();
    this.deferredTasks.length = 0;
  }
}
