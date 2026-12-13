/**
 * Foreign-Mutation Detection, Repair, and Storm Circuit Breaker (`@ravz/web/src/guard/mutation-guard.ts`, §7.9, WEB-003, WEB-014).
 *
 * - Pauses observation during adapter-owned DOM writes (`beginAdapterMutation` / `endAdapterMutation`).
 * - Ignores mutations strictly inside `[data-ravz-island]` containers (`WEB-005`), inside `[data-ravz-announcer]`,
 *   or inside an active IME composing block (`WEB-004`).
 * - Repairs unexpected third-party mutations (browser extensions, grammar/translation injectors, autofill)
 *   from the engine's `RenderTree` without ever importing foreign DOM nodes into the document.
 * - Enforces backlog limits (`LIM-WEB-OBSERVER-BACKLOG`) and a rolling repair-storm circuit breaker (`WEB-014`).
 */

import { DOM_CONTRACT_ATTRIBUTES } from '../contract/attributes';
import { getDefaultView } from '../env/dom';
import { isInsideIslandBoundary } from '../islands/host';
import type { DomRenderer } from '../renderer/dom-renderer';

export const MAX_OBSERVER_BACKLOG_RECORDS = 256;
export const STORM_WINDOW_MS = 1000;
export const MAX_REPAIRS_PER_WINDOW = 12;

export interface ForeignMutationGuardOptions {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly renderer: DomRenderer;
  readonly onAfterRepair?: (() => void) | undefined;
  readonly onDiagnostic?: ((code: string, detail: string) => void) | undefined;
  readonly trackObserver?: ((label: string) => () => void) | undefined;
}

export class ForeignMutationGuard {
  private readonly opts: ForeignMutationGuardOptions;
  private observer: MutationObserver | null = null;
  private releaseLedger: (() => void) | null = null;
  private adapterWriteDepth = 0;
  private circuitTripped = false;
  private disposed = false;
  private readonly repairTimestampsMs: number[] = [];

  public constructor(opts: ForeignMutationGuardOptions) {
    this.opts = opts;
    this.start();
  }

  public get isCircuitTripped(): boolean {
    return this.circuitTripped;
  }

  public beginAdapterMutation(): void {
    this.adapterWriteDepth += 1;
    if (this.adapterWriteDepth === 1 && this.observer) {
      // Flush any pre-existing foreign records before adapter mutates, then disconnect transiently
      const pending = this.observer.takeRecords();
      if (pending.length > 0) {
        this.handleRecords(pending);
      }
      this.observer.disconnect();
    }
  }

  public endAdapterMutation(): void {
    if (this.adapterWriteDepth > 0) {
      this.adapterWriteDepth -= 1;
    }
    if (this.adapterWriteDepth === 0 && !this.disposed && !this.circuitTripped && this.observer) {
      this.observeSurface();
    }
  }

  private start(): void {
    const view = getDefaultView(this.opts.doc) as unknown as {
      MutationObserver?: typeof MutationObserver;
    } | null;
    const ObsCtor = view?.MutationObserver ?? (typeof MutationObserver !== 'undefined' ? MutationObserver : null);
    if (!ObsCtor) return;

    this.observer = new ObsCtor((records) => {
      if (this.disposed || this.adapterWriteDepth > 0 || this.circuitTripped) return;
      this.handleRecords(records);
    });
    this.releaseLedger = this.opts.trackObserver?.('surface:foreign-mutation-guard') ?? null;
    this.observeSurface();
  }

  private observeSurface(): void {
    this.observer?.observe(this.opts.surfaceEl, {
      childList: true,
      characterData: true,
      attributes: true,
      subtree: true,
    });
  }

  private handleRecords(records: readonly MutationRecord[]): void {
    if (records.length === 0 || this.circuitTripped || this.disposed) return;

    const composingId = this.opts.renderer.getComposingBlock();
    const affectedBlocks = new Set<string>();
    let needsFullRepair = false;
    const mutationKinds = new Set<string>();

    if (records.length > MAX_OBSERVER_BACKLOG_RECORDS) {
      this.opts.onDiagnostic?.(
        'LIM-WEB-OBSERVER-BACKLOG',
        `Observer record batch (${records.length}) exceeded ${MAX_OBSERVER_BACKLOG_RECORDS}; running full repair`,
      );
      needsFullRepair = true;
      mutationKinds.add('backlog-overflow');
    } else {
      for (const rec of records) {
        if (this.isIgnoredTarget(rec.target, composingId)) {
          continue;
        }
        mutationKinds.add(rec.type);
        const blockRec = this.opts.renderer.index.resolveClosestBlockRecord(rec.target, this.opts.surfaceEl);
        if (blockRec) {
          if (composingId !== null && blockRec.blockId === composingId) continue;
          affectedBlocks.add(blockRec.blockId);
        } else {
          needsFullRepair = true;
        }
      }
    }

    if (!needsFullRepair && affectedBlocks.size === 0) {
      return;
    }

    // Storm circuit breaker (`§7.9.4`, `WEB-014`)
    const now = typeof performance !== 'undefined' ? performance.now() : Date.now();
    while (this.repairTimestampsMs.length > 0 && now - this.repairTimestampsMs[0]! > STORM_WINDOW_MS) {
      this.repairTimestampsMs.shift();
    }
    this.repairTimestampsMs.push(now);

    if (this.repairTimestampsMs.length > MAX_REPAIRS_PER_WINDOW) {
      this.circuitTripped = true;
      this.observer?.disconnect();
      this.opts.onDiagnostic?.(
        'WEB-014',
        `Foreign-mutation repair storm (${this.repairTimestampsMs.length} repairs within ${STORM_WINDOW_MS}ms) tripped circuit breaker`,
      );
      return;
    }

    // Report content-free `WEB-003` diagnostic and repair from engine (`§7.9.2`)
    this.opts.onDiagnostic?.(
      'WEB-003',
      `Repaired foreign DOM mutation(s): [${Array.from(mutationKinds).sort().join(',')}]`,
    );

    if (needsFullRepair) {
      this.opts.renderer.repairFromEngine();
    } else {
      this.opts.renderer.repairFromEngine(Array.from(affectedBlocks));
    }
    this.opts.onAfterRepair?.();
  }

  private isIgnoredTarget(target: Node, composingBlockId: string | null): boolean {
    let cur: Node | null = target;
    while (cur !== null && cur !== this.opts.surfaceEl) {
      if (cur.nodeType === 1) {
        const el = cur as Element;
        if (el.getAttribute(DOM_CONTRACT_ATTRIBUTES.announcer) === 'true') return true;
        if (el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)) {
          // Mutations INSIDE an island belong to the island's developer portal (`WEB-005`)
          return target !== el;
        }
        if (composingBlockId !== null && el.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId) === composingBlockId) {
          return true;
        }
      }
      cur = cur.parentNode;
    }
    return isInsideIslandBoundary(target, this.opts.surfaceEl);
  }

  public dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.observer?.disconnect();
    this.observer = null;
    this.releaseLedger?.();
    this.releaseLedger = null;
    this.repairTimestampsMs.length = 0;
  }
}
