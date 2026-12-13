/**
 * Internal selection normalization helper shared inside `@ravz/react` without re-exporting internals.
 */

import type { WirePosition, WireSelection } from '@ravz/core';

function pos(blockId: string, value: number): WirePosition {
  return { blockId, offset: { unit: 'utf16', value: Math.max(0, Math.floor(value)) } };
}

export function normalizeEngineSelectionWire(raw: Readonly<Record<string, unknown>>): WireSelection {
  const kind = String(raw.kind ?? 'none');
  if (kind === 'none') return { kind: 'none' };
  if (kind === 'blocks' || kind === 'node') {
    const ids = Array.isArray(raw.blockIds)
      ? raw.blockIds.map(String)
      : raw.blockId !== undefined
        ? [String(raw.blockId)]
        : [];
    return { kind: 'blocks', blockIds: ids };
  }
  if (kind === 'collapsed' || kind === 'caret') {
    const p = (raw.position ?? raw.caret ?? raw) as {
      blockId?: string | number;
      offset?: number | { value?: number };
    };
    const off = typeof p.offset === 'number' ? p.offset : Number(p.offset?.value ?? 0);
    return { kind: 'collapsed', position: pos(String(p.blockId ?? ''), off) };
  }
  if (kind === 'range' || kind === 'textRange') {
    const a = (raw.anchor ?? {}) as { blockId?: string | number; offset?: number | { value?: number } };
    const f = (raw.focus ?? {}) as { blockId?: string | number; offset?: number | { value?: number } };
    const aOff = typeof a.offset === 'number' ? a.offset : Number(a.offset?.value ?? 0);
    const fOff = typeof f.offset === 'number' ? f.offset : Number(f.offset?.value ?? 0);
    const aBid = String(a.blockId ?? '');
    const fBid = String(f.blockId ?? '');
    if (aBid === fBid && aOff === fOff) {
      return { kind: 'collapsed', position: pos(aBid, aOff) };
    }
    return { kind: 'range', anchor: pos(aBid, aOff), focus: pos(fBid, fOff) };
  }
  return { kind: 'none' };
}
