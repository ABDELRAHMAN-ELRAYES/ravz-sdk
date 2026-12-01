/**
 * Framework-free external-store contract with slice-flag-gated selector subscriptions
 * (`@ravz/core/store.ts`, §13.6, ADR-B09).
 */
import { applyBatchEventsAndSlices, } from './events.js';
export class CoreStoreController {
    snapshot;
    rawListeners = new Map();
    selectorListeners = new Set();
    notifying = false;
    disposed = false;
    deferredTasks = [];
    constructor(initial) {
        this.snapshot = initial;
    }
    get isNotifying() {
        return this.notifying;
    }
    getSnapshot() {
        return this.snapshot;
    }
    subscribe(listener) {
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
            if (unsubscribed)
                return;
            unsubscribed = true;
            activeReg.active = false;
            if (this.rawListeners.get(listener) === activeReg) {
                this.rawListeners.delete(listener);
            }
        };
    }
    subscribeSelector(slice, selector, listener, isEqual = Object.is) {
        if (this.disposed) {
            return () => { };
        }
        const entry = {
            slice,
            selector,
            isEqual,
            listener,
            lastValue: selector(this.snapshot),
            active: true,
        };
        this.selectorListeners.add(entry);
        let unsubscribed = false;
        return () => {
            if (unsubscribed)
                return;
            unsubscribed = true;
            entry.active = false;
            this.selectorListeners.delete(entry);
        };
    }
    /**
     * Queues a follow-up action dispatched by a listener during notification so listeners never
     * observe half-applied state (no tearing, §13.6).
     */
    enqueueDuringNotify(task) {
        if (this.deferredTasks.length < 64) {
            this.deferredTasks.push(task);
        }
    }
    commitBatch(events, slices, flags) {
        if (this.disposed)
            return;
        const prev = this.snapshot;
        const { next, documentChanged } = applyBatchEventsAndSlices(prev, events, slices, flags);
        if (next === prev)
            return;
        this.snapshot = next;
        this.notifying = true;
        try {
            // Snapshot current listener sets so subscribe/unsubscribe during notification is deterministic
            const rawSnapshot = Array.from(this.rawListeners.values());
            for (const reg of rawSnapshot) {
                if (this.disposed)
                    break;
                if (reg.active) {
                    reg.listener();
                }
            }
            const selSnapshot = Array.from(this.selectorListeners);
            for (const reg of selSnapshot) {
                if (this.disposed)
                    break;
                if (!reg.active)
                    continue;
                // Skip unchanged slices strictly via sliceFlags without invoking selector or deep-comparing (§8.6, §13.6)!
                const sliceDirty = reg.slice === 'document' ? documentChanged : Boolean(flags[reg.slice]);
                if (!sliceDirty)
                    continue;
                const nextVal = reg.selector(this.snapshot);
                if (!reg.isEqual(reg.lastValue, nextVal)) {
                    reg.lastValue = nextVal;
                    reg.listener(nextVal);
                }
            }
        }
        finally {
            this.notifying = false;
        }
        // Drain any dispatches queued during listener notification after pass completes (§13.6)
        while (!this.disposed && this.deferredTasks.length > 0) {
            const task = this.deferredTasks.shift();
            task?.();
        }
    }
    dispose() {
        this.disposed = true;
        this.rawListeners.clear();
        this.selectorListeners.clear();
        this.deferredTasks.length = 0;
    }
}
