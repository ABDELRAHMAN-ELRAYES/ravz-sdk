/**
 * Browser Implementation of Phase 3 Geometry & Measurement Ports (`@ravz/web/src/geometry/port.ts`, §8.4, ADR-R04).
 *
 * - Expresses coordinates in `Q26.6` `FixedPx` (`1/64` logical px integer) tagged with `RenderEpoch`,
 *   as well as viewport `DOMRectReadOnly`-compatible logical rectangles for floating UI layers.
 * - Performs DOM layout reads strictly outside DOM write phases (zero forced-layout thrash on typing path).
 * - Cooperates with nested scroll containers, page zoom, RTL, and `visualViewport` mobile keyboards.
 */

import type { WirePosition, WireSelection } from '@ravz/core';
import { getDefaultView } from '../env/dom';
import type { DomRenderer } from '../renderer/dom-renderer';
import {
  mapDomPointToEnginePosition,
  mapEnginePositionToDomPoint,
} from '../selection/mapping';

/**
 * Logical rectangle in CSS pixels (viewport-relative) plus `Q26.6` `FixedPx` integer coordinates.
 * @public
 */
export interface LogicalSelectionRect {
  readonly epoch: string;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
  readonly left: number;
  readonly fixedQ26_6: {
    readonly x: number;
    readonly y: number;
    readonly width: number;
    readonly height: number;
  };
}

/** @public */
export interface ScrollIntoViewOptions {
  readonly paddingTopPx?: number | undefined;
  readonly paddingBottomPx?: number | undefined;
  readonly behavior?: ScrollBehavior | undefined;
}

/** @public */
export interface WebGeometryPort {
  readonly toFixedPx: (cssPx: number) => number;
  readonly fromFixedPx: (fixedPx: number) => number;
  hitTest(clientX: number, clientY: number): { readonly epoch: string; readonly position: WirePosition } | null;
  caretRect(position?: WirePosition): LogicalSelectionRect | null;
  selectionRects(selection?: WireSelection): readonly LogicalSelectionRect[];
  blockRect(blockId: string): LogicalSelectionRect | null;
  blockIdAtPoint(clientX: number, clientY: number): string | null;
  scrollPositionIntoView(position: WirePosition, options?: ScrollIntoViewOptions): void;
}

export function toFixedPxQ26_6(cssPx: number): number {
  if (!Number.isFinite(cssPx)) return 0;
  return Math.round(cssPx * 64);
}

export function fromFixedPxQ26_6(fixedPx: number): number {
  return fixedPx / 64;
}

function buildLogicalRect(rect: DOMRect | DOMRectReadOnly, epoch: string): LogicalSelectionRect {
  return Object.freeze({
    epoch,
    x: rect.x,
    y: rect.y,
    width: rect.width,
    height: rect.height,
    top: rect.top,
    right: rect.right,
    bottom: rect.bottom,
    left: rect.left,
    fixedQ26_6: Object.freeze({
      x: toFixedPxQ26_6(rect.x),
      y: toFixedPxQ26_6(rect.y),
      width: toFixedPxQ26_6(rect.width),
      height: toFixedPxQ26_6(rect.height),
    }),
  });
}

export function createWebGeometryPort(
  doc: Document,
  surfaceEl: HTMLElement,
  renderer: DomRenderer,
  getCurrentSelection: () => WireSelection,
): WebGeometryPort {
  const currentEpoch = (): string => renderer.epoch ?? '1';

  return {
    toFixedPx: toFixedPxQ26_6,
    fromFixedPx: fromFixedPxQ26_6,

    hitTest(clientX: number, clientY: number): { readonly epoch: string; readonly position: WirePosition } | null {
      const anyDoc = doc as Document & {
        caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null;
        caretRangeFromPoint?: (x: number, y: number) => Range | null;
      };
      let pt: { node: Node; offset: number } | null = null;
      if (typeof anyDoc.caretPositionFromPoint === 'function') {
        const cp = anyDoc.caretPositionFromPoint(clientX, clientY);
        if (cp && cp.offsetNode) {
          pt = { node: cp.offsetNode, offset: cp.offset };
        }
      } else if (typeof anyDoc.caretRangeFromPoint === 'function') {
        const cr = anyDoc.caretRangeFromPoint(clientX, clientY);
        if (cr) {
          pt = { node: cr.startContainer, offset: cr.startOffset };
        }
      }
      if (!pt) return null;
      const mapped = mapDomPointToEnginePosition(pt, renderer.index, surfaceEl);
      if (!mapped) return null;
      return { epoch: currentEpoch(), position: mapped };
    },

    caretRect(position?: WirePosition): LogicalSelectionRect | null {
      const sel = getCurrentSelection();
      const targetPos =
        position ??
        (sel.kind === 'collapsed'
          ? sel.position
          : sel.kind === 'range'
            ? sel.focus
            : null);
      if (!targetPos) return null;
      const domPt = mapEnginePositionToDomPoint(targetPos, renderer.index);
      if (!domPt) return null;

      const range = doc.createRange();
      try {
        range.setStart(domPt.node, domPt.offset);
        range.collapse(true);
      } catch {
        return null;
      }

      const rects = range.getClientRects();
      if (rects.length > 0 && (rects[0]!.height > 0 || rects[0]!.width > 0)) {
        return buildLogicalRect(rects[0]!, currentEpoch());
      }
      const bounding = range.getBoundingClientRect();
      if (bounding.height > 0 || bounding.width > 0) {
        return buildLogicalRect(bounding, currentEpoch());
      }
      // Empty block fallback: measure block element box
      const rec = renderer.index.get(targetPos.blockId);
      if (!rec) return null;
      const elRect = rec.element.getBoundingClientRect();
      const isRtl = getDefaultView(doc)?.getComputedStyle(rec.element).direction === 'rtl';
      const x = isRtl ? elRect.right : elRect.left;
      return buildLogicalRect(new DOMRect(x, elRect.top, 0, elRect.height), currentEpoch());
    },

    selectionRects(selection?: WireSelection): readonly LogicalSelectionRect[] {
      const sel = selection ?? getCurrentSelection();
      const ep = currentEpoch();
      if (sel.kind === 'none') return [];
      if (sel.kind === 'collapsed') {
        const cr = this.caretRect(sel.position);
        return cr ? [cr] : [];
      }
      if (sel.kind === 'blocks') {
        const out: LogicalSelectionRect[] = [];
        for (const bid of sel.blockIds) {
          const rec = renderer.index.get(bid);
          if (rec) {
            out.push(buildLogicalRect(rec.element.getBoundingClientRect(), ep));
          }
        }
        return out;
      }
      const aPt = mapEnginePositionToDomPoint(sel.anchor, renderer.index);
      const fPt = mapEnginePositionToDomPoint(sel.focus, renderer.index);
      if (!aPt || !fPt) return [];

      const range = doc.createRange();
      try {
        const cmp = aPt.node === fPt.node
          ? aPt.offset - fPt.offset
          : aPt.node.compareDocumentPosition(fPt.node) & 4
            ? -1
            : 1;
        if (cmp <= 0) {
          range.setStart(aPt.node, aPt.offset);
          range.setEnd(fPt.node, fPt.offset);
        } else {
          range.setStart(fPt.node, fPt.offset);
          range.setEnd(aPt.node, aPt.offset);
        }
      } catch {
        return [];
      }

      const clientRects = Array.from(range.getClientRects()).filter(
        (r) => r.width > 0 || r.height > 0,
      );
      if (clientRects.length > 0) {
        return clientRects.map((r) => buildLogicalRect(r, ep));
      }
      const b = range.getBoundingClientRect();
      return b.width > 0 || b.height > 0 ? [buildLogicalRect(b, ep)] : [];
    },

    blockRect(blockId: string): LogicalSelectionRect | null {
      const rec = renderer.index.get(blockId);
      if (!rec) return null;
      return buildLogicalRect(rec.element.getBoundingClientRect(), currentEpoch());
    },

    blockIdAtPoint(clientX: number, clientY: number): string | null {
      if (typeof doc.elementFromPoint === 'function') {
        let cur: Element | null = doc.elementFromPoint(clientX, clientY);
        while (cur && cur !== surfaceEl) {
          const bid = cur.getAttribute('data-ravz-block-id');
          if (bid && renderer.index.has(bid)) {
            return bid;
          }
          cur = cur.parentElement;
        }
      }
      // Fallback: vertical band search across rendered blocks for gutter hover & inter-block gaps
      let nearestId: string | null = null;
      let nearestDist = 28;
      for (const rec of renderer.index.values()) {
        const r = rec.element.getBoundingClientRect();
        if (r.height <= 0) continue;
        if (clientY >= r.top && clientY <= r.bottom) {
          return rec.blockId;
        }
        const dist = clientY < r.top ? r.top - clientY : clientY - r.bottom;
        if (dist < nearestDist) {
          nearestDist = dist;
          nearestId = rec.blockId;
        }
      }
      return nearestId;
    },

    scrollPositionIntoView(position: WirePosition, options?: ScrollIntoViewOptions): void {
      const rect = this.caretRect(position);
      if (!rect) return;
      const view = getDefaultView(doc);
      if (!view) return;

      const padTop = options?.paddingTopPx ?? 24;
      const padBottom = options?.paddingBottomPx ?? 24;
      const vvHeight = view.visualViewport?.height ?? view.innerHeight;
      const vvOffsetTop = view.visualViewport?.offsetTop ?? 0;

      // Scroll nearest scrollable ancestor first if present
      let cur: HTMLElement | null = surfaceEl.parentElement;
      while (cur && cur !== doc.body && cur !== doc.documentElement) {
        const style = view.getComputedStyle(cur);
        const overflowY = style.overflowY;
        if ((overflowY === 'auto' || overflowY === 'scroll') && cur.scrollHeight > cur.clientHeight) {
          const cRect = cur.getBoundingClientRect();
          if (rect.top < cRect.top + padTop) {
            cur.scrollBy({
              top: rect.top - (cRect.top + padTop),
              behavior: options?.behavior ?? 'auto',
            });
            return;
          }
          if (rect.bottom > cRect.bottom - padBottom) {
            cur.scrollBy({
              top: rect.bottom - (cRect.bottom - padBottom),
              behavior: options?.behavior ?? 'auto',
            });
            return;
          }
        }
        cur = cur.parentElement;
      }

      const visibleTop = vvOffsetTop + padTop;
      const visibleBottom = vvOffsetTop + vvHeight - padBottom;
      if (rect.top < visibleTop) {
        view.scrollBy({ top: rect.top - visibleTop, behavior: options?.behavior ?? 'auto' });
      } else if (rect.bottom > visibleBottom) {
        view.scrollBy({ top: rect.bottom - visibleBottom, behavior: options?.behavior ?? 'auto' });
      }
    },
  };
}
