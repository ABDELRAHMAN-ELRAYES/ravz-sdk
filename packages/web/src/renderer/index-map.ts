/**
 * `O(depth + runs_in_block)` DOM-to-Model and Model-to-DOM Index (`@ravz/web/src/renderer/index-map.ts`, §6.3, ADR-W07).
 *
 * Lookup never scans the document:
 * - `byBlockId`: `O(1)` hash lookup from `BlockId` decimal string to `BlockDomRecord`.
 * - `elementToBlockId`: `O(1)` `WeakMap` walk up at most `depth` DOM ancestors (`<= MAX_DEPTH = 32`).
 * - `runs`: per-block ordered `RunDomSpan[]` scanned only within the single target block (`O(runs_in_block)`).
 */

import type { RenderBlockMirror } from '@ravz/core';

export interface RunDomSpan {
  readonly kind: 'text' | 'atom' | 'hardBreak';
  readonly domNode: Node;
  readonly startUtf16: number;
  readonly endUtf16: number;
  readonly text: string;
}

export interface BlockDomRecord {
  readonly blockId: string;
  parentId: string | null;
  element: HTMLElement;
  contentEl: HTMLElement | null;
  childrenEl: HTMLElement | null;
  fillerBr: HTMLBRElement | null;
  runs: readonly RunDomSpan[];
  totalUtf16Len: number;
  mirror: RenderBlockMirror;
}

export class DomBlockIndex {
  private readonly byBlockId = new Map<string, BlockDomRecord>();
  private readonly elementToBlockId = new WeakMap<Node, string>();

  public get size(): number {
    return this.byBlockId.size;
  }

  public get(blockId: string | number): BlockDomRecord | undefined {
    return this.byBlockId.get(String(blockId));
  }

  public has(blockId: string | number): boolean {
    return this.byBlockId.has(String(blockId));
  }

  public set(record: BlockDomRecord): void {
    this.byBlockId.set(record.blockId, record);
    this.elementToBlockId.set(record.element, record.blockId);
    if (record.contentEl) {
      this.elementToBlockId.set(record.contentEl, record.blockId);
    }
  }

  public deleteSubtree(blockId: string | number): string[] {
    const idStr = String(blockId);
    const removed: string[] = [];
    const rec = this.byBlockId.get(idStr);
    if (!rec) return removed;

    const visit = (node: RenderBlockMirror): void => {
      const nid = String(node.id);
      this.byBlockId.delete(nid);
      removed.push(nid);
      for (const child of node.children ?? []) {
        visit(child);
      }
    };
    visit(rec.mirror);
    return removed;
  }

  public resolveClosestBlockRecord(node: Node | null, surfaceRoot: Element): BlockDomRecord | null {
    let cur: Node | null = node;
    while (cur !== null && cur !== surfaceRoot) {
      const bid = this.elementToBlockId.get(cur);
      if (bid !== undefined) {
        return this.byBlockId.get(bid) ?? null;
      }
      cur = cur.parentNode;
    }
    return null;
  }

  public values(): IterableIterator<BlockDomRecord> {
    return this.byBlockId.values();
  }

  public clear(): void {
    this.byBlockId.clear();
  }
}
