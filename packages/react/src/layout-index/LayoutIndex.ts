import type {
  BlockIdString,
  CompositionSnapshot,
  SelectionSnapshot,
} from '../types/wire';

export interface LayoutEntry {
  readonly blockId: BlockIdString;
  height: number;
  offsetTop: number;
  measured: boolean;
}

export interface WindowResult {
  readonly renderedBlockIds: BlockIdString[];
  readonly pinnedBlockIds: BlockIdString[];
  readonly topSpacerHeight: number;
  readonly bottomSpacerHeight: number;
  readonly totalHeight: number;
  readonly anchorBlockId: BlockIdString | null;
}

/**
 * Computes the mandatory pinned block set (`LAY-001`):
 * focused, IME-composing, selection anchor/focus, and dragged blocks stay mounted
 * regardless of scroll window offset.
 */
export function computePinnedBlockIds(params: {
  selection: SelectionSnapshot;
  composition: CompositionSnapshot | null;
  focusedBlockId?: BlockIdString | null | undefined;
  draggedBlockId?: BlockIdString | null | undefined;
}): BlockIdString[] {
  const pinned = new Set<BlockIdString>();
  if (params.focusedBlockId) pinned.add(params.focusedBlockId);
  if (params.draggedBlockId) pinned.add(params.draggedBlockId);
  if (params.composition?.active) pinned.add(params.composition.blockId);

  const sel = params.selection;
  if (sel.kind === 'collapsed') {
    pinned.add(sel.blockId);
  } else if (sel.kind === 'textRange') {
    pinned.add(sel.anchor.blockId);
    pinned.add(sel.focus.blockId);
  } else if (sel.kind === 'block') {
    for (const id of sel.blockIds) pinned.add(id);
  }
  return Array.from(pinned);
}

/**
 * Opt-in Tier 2 pure-TypeScript editable virtualization index (`ADR-R06`, `LAY-001`, `LAY-002`).
 * Maintained cleanly outside Rust canonical state; default `<EditorSurface/>` runs Tier 1 until
 * device measurements trigger this gate.
 */
export class LayoutIndex {
  private entries: LayoutEntry[] = [];
  private indexById = new Map<BlockIdString, number>();
  private readonly defaultEstimatedHeight: number;

  constructor(defaultEstimatedHeight = 44) {
    this.defaultEstimatedHeight = defaultEstimatedHeight;
  }

  syncBlockOrder(orderedBlockIds: readonly BlockIdString[]): void {
    const prevById = new Map<BlockIdString, LayoutEntry>();
    for (const entry of this.entries) {
      prevById.set(entry.blockId, entry);
    }

    const next: LayoutEntry[] = [];
    this.indexById.clear();
    let cursorY = 0;
    for (let i = 0; i < orderedBlockIds.length; i++) {
      const id = orderedBlockIds[i]!;
      const old = prevById.get(id);
      const height = old ? old.height : this.defaultEstimatedHeight;
      const entry: LayoutEntry = {
        blockId: id,
        height,
        offsetTop: cursorY,
        measured: old ? old.measured : false,
      };
      next.push(entry);
      this.indexById.set(id, i);
      cursorY += height;
    }
    this.entries = next;
  }

  getTotalHeight(): number {
    const last = this.entries[this.entries.length - 1];
    return last ? last.offsetTop + last.height : 0;
  }

  getOffsetTop(blockId: BlockIdString): number | undefined {
    const idx = this.indexById.get(blockId);
    return idx === undefined ? undefined : this.entries[idx]?.offsetTop;
  }

  findTopVisibleAnchor(scrollOffset: number): BlockIdString | null {
    if (this.entries.length === 0) return null;
    const clamped = Math.max(0, scrollOffset);
    let lo = 0;
    let hi = this.entries.length - 1;
    let ans = 0;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      const e = this.entries[mid]!;
      if (e.offsetTop <= clamped) {
        ans = mid;
        lo = mid + 1;
      } else {
        hi = mid - 1;
      }
    }
    return this.entries[ans]?.blockId ?? null;
  }

  /**
   * Updates `blockId`'s measured height and computes exact `scrollOffsetDelta` (`LAY-002`)
   * when an entry above `anchorBlockId` grows or shrinks so visible reading position never jumps.
   */
  applyMeasuredHeightWithAnchor(
    blockId: BlockIdString,
    measuredHeight: number,
    anchorBlockId: BlockIdString | null,
  ): { changed: boolean; scrollOffsetDelta: number } {
    const idx = this.indexById.get(blockId);
    if (idx === undefined) {
      return { changed: false, scrollOffsetDelta: 0 };
    }
    const target = this.entries[idx]!;
    const rounded = Math.max(1, Math.round(measuredHeight));
    const deltaH = rounded - target.height;
    if (deltaH === 0 && target.measured) {
      return { changed: false, scrollOffsetDelta: 0 };
    }

    target.height = rounded;
    target.measured = true;

    const anchorIdx = anchorBlockId ? this.indexById.get(anchorBlockId) : undefined;
    const oldAnchorTop = anchorIdx !== undefined ? this.entries[anchorIdx]!.offsetTop : 0;

    let cursorY = idx === 0 ? 0 : this.entries[idx - 1]!.offsetTop + this.entries[idx - 1]!.height;
    for (let i = idx; i < this.entries.length; i++) {
      const e = this.entries[i]!;
      e.offsetTop = cursorY;
      cursorY += e.height;
    }

    const newAnchorTop = anchorIdx !== undefined ? this.entries[anchorIdx]!.offsetTop : 0;
    const scrollOffsetDelta =
      anchorIdx !== undefined && idx < anchorIdx ? newAnchorTop - oldAnchorTop : 0;
    return { changed: true, scrollOffsetDelta };
  }

  computeWindow(params: {
    scrollOffset: number;
    viewportHeight: number;
    overscanPx?: number;
    selection: SelectionSnapshot;
    composition: CompositionSnapshot | null;
    focusedBlockId?: BlockIdString | null;
    draggedBlockId?: BlockIdString | null;
  }): WindowResult {
    const totalHeight = this.getTotalHeight();
    if (this.entries.length === 0) {
      return {
        renderedBlockIds: [],
        pinnedBlockIds: [],
        topSpacerHeight: 0,
        bottomSpacerHeight: 0,
        totalHeight: 0,
        anchorBlockId: null,
      };
    }

    const overscan = params.overscanPx ?? 240;
    const minY = Math.max(0, params.scrollOffset - overscan);
    const maxY = params.scrollOffset + Math.max(1, params.viewportHeight) + overscan;

    let startIdx = 0;
    let lo = 0;
    let hi = this.entries.length - 1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      const e = this.entries[mid]!;
      if (e.offsetTop + e.height >= minY) {
        startIdx = mid;
        hi = mid - 1;
      } else {
        lo = mid + 1;
      }
    }

    let endIdx = startIdx;
    while (endIdx < this.entries.length - 1 && this.entries[endIdx]!.offsetTop <= maxY) {
      endIdx += 1;
    }

    const pinnedList = computePinnedBlockIds({
      selection: params.selection,
      composition: params.composition,
      focusedBlockId: params.focusedBlockId,
      draggedBlockId: params.draggedBlockId,
    });
    const pinnedSet = new Set(pinnedList);
    const rendered = new Set<BlockIdString>();

    // Keep pre-window pinned blocks mounted cleanly, and contiguous visible slice
    for (let i = 0; i < this.entries.length; i++) {
      const id = this.entries[i]!.blockId;
      if ((i >= startIdx && i <= endIdx) || pinnedSet.has(id)) {
        rendered.add(id);
      }
    }

    const firstVisible = this.entries[startIdx]!;
    const lastVisible = this.entries[endIdx]!;
    const topSpacerHeight = firstVisible.offsetTop;
    const bottomSpacerHeight = Math.max(0, totalHeight - (lastVisible.offsetTop + lastVisible.height));
    const anchorBlockId = this.findTopVisibleAnchor(params.scrollOffset);

    return {
      renderedBlockIds: Array.from(rendered),
      pinnedBlockIds: pinnedList,
      topSpacerHeight,
      bottomSpacerHeight,
      totalHeight,
      anchorBlockId,
    };
  }
}
