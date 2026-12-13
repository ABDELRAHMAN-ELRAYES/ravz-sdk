/**
 * Bidirectional UTF-16 DOM ↔ Engine Position & Selection Mapping, Canonical DOM Normalization,
 * and Independent Naive Full-DOM-Walk Oracle (`@ravz/web/src/selection/mapping.ts`, §8.1, ADR-W02).
 *
 * Zero hand-rolled UTF-8 conversion: all positions use `WireOffset { unit: 'utf16', value }`
 * matching `CreateConfig.offsetUnit = 'utf16'` (`ADR-B03`).
 * Lookup cost: `O(depth + runs_in_block)`.
 */

import type { WirePosition, WireSelection } from '@ravz/core';
import { DOM_CONTRACT_ATTRIBUTES } from '../contract/attributes';
import type { BlockDomRecord, DomBlockIndex } from '../renderer/index-map';

export interface DomPoint {
  readonly node: Node;
  readonly offset: number;
}

export function makeUtf16WirePosition(blockId: string, offsetUtf16: number): WirePosition {
  return {
    blockId,
    offset: { unit: 'utf16', value: Math.max(0, Math.floor(offsetUtf16)) },
  };
}

function childIndexOf(parent: Node, target: Node): number {
  let idx = 0;
  for (let c = parent.firstChild; c !== null; c = c.nextSibling) {
    if (c === target) return idx;
    idx += 1;
  }
  return -1;
}

/**
 * Maps any equivalent browser `(node, offset)` representation inside `surfaceRoot` to an engine
 * `WirePosition` in `O(depth + runs_in_block)` (`§8.1.1`–`§8.1.3`).
 * Returns `null` when `node` lies outside `surfaceRoot` or cannot be mapped (`WEB-011`).
 */
export function mapDomPointToEnginePosition(
  point: DomPoint,
  index: DomBlockIndex,
  surfaceRoot: HTMLElement,
): WirePosition | null {
  if (!surfaceRoot.contains(point.node)) {
    return null;
  }

  // Case 1: Point directly on `surfaceRoot` (e.g. `Select All` sets `(surfaceRoot, 0)` .. `(surfaceRoot, childCount)`)
  if (point.node === surfaceRoot) {
    const blockEls: HTMLElement[] = [];
    for (let c = surfaceRoot.firstElementChild; c !== null; c = c.nextElementSibling) {
      if (c.hasAttribute(DOM_CONTRACT_ATTRIBUTES.blockId)) {
        blockEls.push(c as HTMLElement);
      }
    }
    if (blockEls.length === 0) return null;
    if (point.offset <= 0) {
      const firstId = blockEls[0]!.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId)!;
      return makeUtf16WirePosition(firstId, 0);
    }
    const clampedIdx = Math.min(blockEls.length - 1, point.offset - 1);
    const targetEl = blockEls[clampedIdx]!;
    const lastDesc = findLastLeafBlockRecord(targetEl, index);
    if (!lastDesc) return null;
    return makeUtf16WirePosition(lastDesc.blockId, lastDesc.totalUtf16Len);
  }

  const record = index.resolveClosestBlockRecord(point.node, surfaceRoot);
  if (!record) return null;

  // Non-text island / placeholder / divider blocks clamp to offset 0
  if (!record.contentEl || record.runs.length === 0) {
    return makeUtf16WirePosition(record.blockId, 0);
  }

  // Case 2: Point inside a text node belonging to one of `record.runs`
  if (point.node.nodeType === 3) {
    for (const span of record.runs) {
      if (span.kind === 'text' && span.domNode === point.node) {
        const localClamped = Math.max(0, Math.min(span.text.length, point.offset));
        return makeUtf16WirePosition(record.blockId, span.startUtf16 + localClamped);
      }
    }
  }

  // Case 3: Element + child-index endpoint inside `record.contentEl` or inline mark wrapper
  if (point.node.nodeType === 1) {
    const el = point.node as Element;
    if (el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.atom)) {
      for (const span of record.runs) {
        if (span.domNode === el) {
          return makeUtf16WirePosition(record.blockId, point.offset > 0 ? span.endUtf16 : span.startUtf16);
        }
      }
    }
    // Count UTF-16 length of runs preceding child index `point.offset` inside `el`
    const childNodes = el.childNodes;
    if (point.offset <= 0) {
      const firstSpan = findFirstSpanInSubtree(el, record);
      return makeUtf16WirePosition(record.blockId, firstSpan ? firstSpan.startUtf16 : 0);
    }
    if (point.offset >= childNodes.length) {
      const lastSpan = findLastSpanInSubtree(el, record);
      return makeUtf16WirePosition(
        record.blockId,
        lastSpan ? lastSpan.endUtf16 : record.totalUtf16Len,
      );
    }
    const targetChild = childNodes[point.offset]!;
    if (targetChild.nodeType === 1 && (targetChild as Element).hasAttribute(DOM_CONTRACT_ATTRIBUTES.filler)) {
      return makeUtf16WirePosition(record.blockId, record.totalUtf16Len);
    }
    const spanAtChild = findFirstSpanInSubtree(targetChild, record);
    if (spanAtChild) {
      return makeUtf16WirePosition(record.blockId, spanAtChild.startUtf16);
    }
    const prevChild = childNodes[point.offset - 1]!;
    const prevSpan = findLastSpanInSubtree(prevChild, record);
    if (prevSpan) {
      return makeUtf16WirePosition(record.blockId, prevSpan.endUtf16);
    }
  }

  return makeUtf16WirePosition(record.blockId, 0);
}

function findFirstSpanInSubtree(subtreeRoot: Node, record: BlockDomRecord) {
  for (const span of record.runs) {
    if (subtreeRoot === span.domNode || subtreeRoot.contains(span.domNode)) {
      return span;
    }
  }
  return null;
}

function findLastSpanInSubtree(subtreeRoot: Node, record: BlockDomRecord) {
  for (let i = record.runs.length - 1; i >= 0; i--) {
    const span = record.runs[i]!;
    if (subtreeRoot === span.domNode || subtreeRoot.contains(span.domNode)) {
      return span;
    }
  }
  return null;
}

function findLastLeafBlockRecord(blockEl: HTMLElement, index: DomBlockIndex): BlockDomRecord | null {
  const bid = blockEl.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
  if (!bid) return null;
  const rec = index.get(bid);
  if (!rec) return null;
  if (rec.childrenEl && rec.childrenEl.lastElementChild) {
    const sub = findLastLeafBlockRecord(rec.childrenEl.lastElementChild as HTMLElement, index);
    if (sub) return sub;
  }
  return rec;
}

/**
 * Maps an engine `WirePosition` (`unit: 'utf16'`) to its single **canonical normalized DOM position** (`§8.1.2`):
 * - Empty editable block -> `(contentEl, 0)` (before `<br data-ravz-filler="true">`)
 * - Inside or at end of a text run -> `(textNode, localOffset)` (preferring end of preceding text run at run boundaries unless offset === 0)
 * - Immediately after an inline atom or `<br data-ravz-hard-break>` -> `(parentElement, childIndex + 1)`
 */
export function mapEnginePositionToDomPoint(
  pos: { readonly blockId: string | number; readonly offset: number | { readonly value: number } },
  index: DomBlockIndex,
): DomPoint | null {
  const rec = index.get(String(pos.blockId));
  if (!rec) return null;
  const rawOffset = typeof pos.offset === 'number' ? pos.offset : pos.offset.value;
  const targetOffset = Math.max(0, Math.min(rec.totalUtf16Len, rawOffset));

  if (!rec.contentEl) {
    return { node: rec.element, offset: 0 };
  }
  if (rec.runs.length === 0) {
    return { node: rec.contentEl, offset: 0 };
  }

  if (targetOffset === 0) {
    const first = rec.runs[0]!;
    if (first.kind === 'text') {
      return { node: first.domNode, offset: 0 };
    }
    const parent = first.domNode.parentNode ?? rec.contentEl;
    const idx = Math.max(0, childIndexOf(parent, first.domNode));
    return { node: parent, offset: idx };
  }

  for (let i = 0; i < rec.runs.length; i++) {
    const span = rec.runs[i]!;
    if (targetOffset > span.startUtf16 && targetOffset <= span.endUtf16) {
      if (span.kind === 'text') {
        return { node: span.domNode, offset: targetOffset - span.startUtf16 };
      }
      // End of atom or hardBreak (`targetOffset === span.endUtf16`)
      // If next span is a text node, canonical position is `(nextTextNode, 0)` when adjacent, else `(parent, idx + 1)`
      const nextSpan = rec.runs[i + 1];
      if (nextSpan && nextSpan.kind === 'text') {
        return { node: nextSpan.domNode, offset: 0 };
      }
      const parent = span.domNode.parentNode ?? rec.contentEl;
      const idx = childIndexOf(parent, span.domNode);
      return { node: parent, offset: idx >= 0 ? idx + 1 : 0 };
    }
  }

  const last = rec.runs[rec.runs.length - 1]!;
  if (last.kind === 'text') {
    return { node: last.domNode, offset: last.text.length };
  }
  const parent = last.domNode.parentNode ?? rec.contentEl;
  const idx = childIndexOf(parent, last.domNode);
  return { node: parent, offset: idx >= 0 ? idx + 1 : 0 };
}

export function normalizeEngineSelectionWire(raw: Readonly<Record<string, unknown>>): WireSelection {
  const kind = String(raw.kind ?? 'none');
  if (kind === 'none') {
    return { kind: 'none' };
  }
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
    const bid = String(p.blockId ?? '');
    const off = typeof p.offset === 'number' ? p.offset : Number(p.offset?.value ?? 0);
    return { kind: 'collapsed', position: makeUtf16WirePosition(bid, off) };
  }
  if (kind === 'range' || kind === 'textRange') {
    const a = (raw.anchor ?? {}) as { blockId?: string | number; offset?: number | { value?: number } };
    const f = (raw.focus ?? {}) as { blockId?: string | number; offset?: number | { value?: number } };
    const aBid = String(a.blockId ?? '');
    const fBid = String(f.blockId ?? '');
    const aOff = typeof a.offset === 'number' ? a.offset : Number(a.offset?.value ?? 0);
    const fOff = typeof f.offset === 'number' ? f.offset : Number(f.offset?.value ?? 0);
    if (aBid === fBid && aOff === fOff) {
      return { kind: 'collapsed', position: makeUtf16WirePosition(aBid, aOff) };
    }
    return {
      kind: 'range',
      anchor: makeUtf16WirePosition(aBid, aOff),
      focus: makeUtf16WirePosition(fBid, fOff),
    };
  }
  return { kind: 'none' };
}

export function areWireSelectionsEqual(a: WireSelection, b: WireSelection): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === 'none') return true;
  if (a.kind === 'collapsed' && b.kind === 'collapsed') {
    return (
      a.position.blockId === b.position.blockId &&
      a.position.offset.value === b.position.offset.value
    );
  }
  if (a.kind === 'range' && b.kind === 'range') {
    return (
      a.anchor.blockId === b.anchor.blockId &&
      a.anchor.offset.value === b.anchor.offset.value &&
      a.focus.blockId === b.focus.blockId &&
      a.focus.offset.value === b.focus.offset.value
    );
  }
  if (a.kind === 'blocks' && b.kind === 'blocks') {
    if (a.blockIds.length !== b.blockIds.length) return false;
    return a.blockIds.every((id, i) => id === b.blockIds[i]);
  }
  return false;
}

/**
 * Deliberately naive full-DOM-walk oracle (`§8.1.4`): ignores `DomBlockIndex` completely and
 * traverses the raw DOM tree from `surfaceRoot` accumulating UTF-16 code units from scratch.
 * Used in property and differential tests to prove `mapDomPointToEnginePosition` accuracy.
 */
export function mapDomPointNaiveOracle(
  point: DomPoint,
  surfaceRoot: HTMLElement,
): WirePosition | null {
  if (!surfaceRoot.contains(point.node)) return null;

  // Walk ancestors to find closest `[data-ravz-block-id]`
  let blockEl: Element | null =
    point.node.nodeType === 1 ? (point.node as Element) : point.node.parentElement;
  while (blockEl && blockEl !== surfaceRoot && !blockEl.hasAttribute(DOM_CONTRACT_ATTRIBUTES.blockId)) {
    blockEl = blockEl.parentElement;
  }
  if (!blockEl || blockEl === surfaceRoot) {
    const firstBlock = surfaceRoot.querySelector(`[${DOM_CONTRACT_ATTRIBUTES.blockId}]`);
    if (!firstBlock) return null;
    if (point.offset <= 0) {
      return makeUtf16WirePosition(firstBlock.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId)!, 0);
    }
    const allBlocks = Array.from(surfaceRoot.querySelectorAll(`[${DOM_CONTRACT_ATTRIBUTES.blockId}]`));
    const lastBlock = allBlocks[allBlocks.length - 1]!;
    const total = computeNaiveBlockUtf16Length(lastBlock);
    return makeUtf16WirePosition(lastBlock.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId)!, total);
  }

  const blockId = blockEl.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId)!;
  const slot =
    blockEl.querySelector(`:scope > [${DOM_CONTRACT_ATTRIBUTES.contentSlot}="true"]`) ?? blockEl;

  let acc = 0;
  let foundOffset: number | null = null;

  const walk = (n: Node): void => {
    if (foundOffset !== null) return;
    if (n === point.node && n.nodeType === 3) {
      const len = (n.nodeValue ?? '').length;
      foundOffset = acc + Math.max(0, Math.min(len, point.offset));
      return;
    }
    if (n.nodeType === 3) {
      acc += (n.nodeValue ?? '').length;
      return;
    }
    if (n.nodeType !== 1) return;
    const el = n as Element;
    if (el.getAttribute(DOM_CONTRACT_ATTRIBUTES.childrenSlot) === 'true') return;
    if (el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.filler)) {
      if (el === point.node) foundOffset = acc;
      return;
    }
    if (el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.atom) || el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.hardBreak)) {
      if (el === point.node) {
        foundOffset = acc + (point.offset > 0 ? 1 : 0);
        return;
      }
      acc += 1;
      return;
    }
    const kids = el.childNodes;
    for (let i = 0; i <= kids.length; i++) {
      if (el === point.node && i === point.offset) {
        foundOffset = acc;
        return;
      }
      if (i < kids.length) {
        walk(kids[i]!);
        if (foundOffset !== null) return;
      }
    }
  };

  walk(slot);
  return makeUtf16WirePosition(blockId, foundOffset ?? 0);
}

function computeNaiveBlockUtf16Length(blockEl: Element): number {
  const slot =
    blockEl.querySelector(`:scope > [${DOM_CONTRACT_ATTRIBUTES.contentSlot}="true"]`) ?? blockEl;
  let len = 0;
  const walk = (n: Node): void => {
    if (n.nodeType === 3) {
      len += (n.nodeValue ?? '').length;
      return;
    }
    if (n.nodeType !== 1) return;
    const el = n as Element;
    if (el.getAttribute(DOM_CONTRACT_ATTRIBUTES.childrenSlot) === 'true') return;
    if (el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.filler)) return;
    if (el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.atom) || el.hasAttribute(DOM_CONTRACT_ATTRIBUTES.hardBreak)) {
      len += 1;
      return;
    }
    for (let c = el.firstChild; c !== null; c = c.nextSibling) walk(c);
  };
  walk(slot);
  return len;
}
