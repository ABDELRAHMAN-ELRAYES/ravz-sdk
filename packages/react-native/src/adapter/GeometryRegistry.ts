import type { BlockIdString } from '../types/wire';

export interface LayoutRect {
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
}

export type GeometryListener = () => void;

/**
 * Transient derived UI block measurement store batched per animation frame (`§7.3`).
 * Strictly UI-local; block pixel coordinates never cross into the Rust core.
 */
export class GeometryRegistry {
  private rects = new Map<BlockIdString, LayoutRect>();
  private pending = new Map<BlockIdString, LayoutRect>();
  private listeners = new Set<GeometryListener>();
  private rafScheduled = false;

  recordLayout(blockId: BlockIdString, rect: LayoutRect): void {
    this.pending.set(blockId, rect);
    if (!this.rafScheduled) {
      this.rafScheduled = true;
      const schedule =
        typeof globalThis.requestAnimationFrame === 'function'
          ? globalThis.requestAnimationFrame
          : (cb: () => void) => setTimeout(cb, 0);
      schedule(() => this.flushNow());
    }
  }

  flushNow(): void {
    this.rafScheduled = false;
    if (this.pending.size === 0) {
      return;
    }
    for (const [id, rect] of this.pending) {
      this.rects.set(id, rect);
    }
    this.pending.clear();
    for (const listener of this.listeners) {
      listener();
    }
  }

  getRect(blockId: BlockIdString): LayoutRect | undefined {
    return this.rects.get(blockId);
  }

  deleteBlock(blockId: BlockIdString): void {
    this.pending.delete(blockId);
    this.rects.delete(blockId);
  }

  subscribe(listener: GeometryListener): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }
}
