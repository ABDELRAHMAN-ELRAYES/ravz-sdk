/**
 * Deterministic resource ledger proving zero listener, observer, timer, animation-frame,
 * portal, surface, or editor leaks on dispose (`WEB-007`).
 */

import { RavzError } from '@ravz/core';

export type ResourceCategory =
  | 'listener'
  | 'observer'
  | 'timer'
  | 'raf'
  | 'surface'
  | 'editor'
  | 'portal'
  | 'announcer';

export interface ResourceEntry {
  readonly id: number;
  readonly category: ResourceCategory;
  readonly label: string;
}

export interface ResourceLedgerSnapshot {
  readonly totalActive: number;
  readonly byCategory: Readonly<Record<ResourceCategory, number>>;
  readonly activeEntries: readonly ResourceEntry[];
}

export interface ResourceLedger {
  acquire(category: ResourceCategory, label: string): () => void;
  snapshot(): ResourceLedgerSnapshot;
  assertZero(context?: string): void;
  reset(): void;
}

const ALL_CATEGORIES: readonly ResourceCategory[] = [
  'listener',
  'observer',
  'timer',
  'raf',
  'surface',
  'editor',
  'portal',
  'announcer',
];

export function createResourceLedger(): ResourceLedger {
  let nextId = 1;
  const active = new Map<number, ResourceEntry>();

  return {
    acquire(category: ResourceCategory, label: string): () => void {
      const id = nextId++;
      active.set(id, { id, category, label });
      let released = false;
      return () => {
        if (released) return;
        released = true;
        active.delete(id);
      };
    },

    snapshot(): ResourceLedgerSnapshot {
      const counts: Record<ResourceCategory, number> = {
        listener: 0,
        observer: 0,
        timer: 0,
        raf: 0,
        surface: 0,
        editor: 0,
        portal: 0,
        announcer: 0,
      };
      const entries: ResourceEntry[] = [];
      for (const entry of active.values()) {
        counts[entry.category] += 1;
        entries.push(entry);
      }
      return {
        totalActive: active.size,
        byCategory: Object.freeze(counts),
        activeEntries: Object.freeze(entries),
      };
    },

    assertZero(context = 'dispose'): void {
      if (active.size === 0) return;
      const summary = Array.from(active.values())
        .slice(0, 12)
        .map((e) => `${e.category}#${e.id}(${e.label})`)
        .join(', ');
      throw new RavzError(
        'WEB-007',
        'internal',
        `WEB-007: ${active.size} active resource(s) leaked after ${context}: ${summary}`,
        { activeCount: String(active.size), context },
      );
    },

    reset(): void {
      active.clear();
    },
  };
}
