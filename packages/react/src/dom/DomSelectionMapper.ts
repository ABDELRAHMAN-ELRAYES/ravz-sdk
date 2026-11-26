import type { BlockIdString, SelectionInput, SelectionSnapshot } from '../types/wire';

export interface DomCaretPoint {
  readonly node: Node;
  readonly offset: number;
}

function isElement(node: Node): node is HTMLElement {
  return node.nodeType === 1;
}

function isTrailingBr(node: Node): boolean {
  return isElement(node) && node.getAttribute('data-ravz-trailing-br') === 'true';
}

function isHardBreakBr(node: Node): boolean {
  return isElement(node) && node.getAttribute('data-ravz-break') === 'true';
}

function isInlineAtom(node: Node): boolean {
  return isElement(node) && node.getAttribute('data-ravz-inline') === 'true';
}

/** Computes the canonical UTF-16 code-unit length represented by `node` inside an editable block root. */
export function measureNodeUtf16Length(node: Node): number {
  if (node.nodeType === 3) {
    return (node as Text).data.length;
  }
  if (!isElement(node)) return 0;
  if (isTrailingBr(node)) return 0;
  if (isHardBreakBr(node) || isInlineAtom(node)) return 1;
  if (node.tagName === 'BR') return 1;

  let sum = 0;
  for (let i = 0; i < node.childNodes.length; i++) {
    const child = node.childNodes[i];
    if (child) sum += measureNodeUtf16Length(child);
  }
  return sum;
}

/** Extracts canonical plain text from an editable block DOM element (mapping inline atoms to `\uFFFC` and `<br>` to `\n`). */
export function extractCanonicalPlainTextFromDom(rootEl: HTMLElement): string {
  let out = '';
  function walk(node: Node): void {
    if (node.nodeType === 3) {
      out += (node as Text).data;
      return;
    }
    if (!isElement(node)) return;
    if (isTrailingBr(node)) return;
    if (isInlineAtom(node)) {
      out += '\uFFFC';
      return;
    }
    if (isHardBreakBr(node) || node.tagName === 'BR') {
      out += '\n';
      return;
    }
    for (let i = 0; i < node.childNodes.length; i++) {
      const child = node.childNodes[i];
      if (child) walk(child);
    }
  }
  walk(rootEl);
  return out;
}

/** Finds the enclosing `[data-ravz-editable]` element and its `blockId` for a DOM node. */
export function findEditableBlockRoot(
  node: Node | null,
): { readonly rootEl: HTMLElement; readonly blockId: BlockIdString } | null {
  let cur: Node | null = node;
  while (cur) {
    if (isElement(cur)) {
      const bid = cur.getAttribute('data-ravz-editable');
      if (bid) {
        return { rootEl: cur, blockId: bid };
      }
    }
    cur = cur.parentNode;
  }
  return null;
}

/**
 * Translates a browser DOM `(targetNode, targetOffset)` inside `rootEl` into a canonical UTF-16 offset.
 */
export function computeUtf16OffsetFromDomPoint(
  rootEl: HTMLElement,
  targetNode: Node,
  targetOffset: number,
): number {
  let acc = 0;
  let found = false;

  function walk(node: Node): void {
    if (found) return;
    if (node === targetNode) {
      if (node.nodeType === 3) {
        const textLen = (node as Text).data.length;
        acc += Math.max(0, Math.min(targetOffset, textLen));
      } else if (isInlineAtom(node)) {
        acc += targetOffset > 0 ? 1 : 0;
      } else {
        const maxChild = Math.max(0, Math.min(targetOffset, node.childNodes.length));
        for (let i = 0; i < maxChild; i++) {
          const c = node.childNodes[i];
          if (c) acc += measureNodeUtf16Length(c);
        }
      }
      found = true;
      return;
    }

    if (isTrailingBr(node)) return;
    if (isInlineAtom(node)) {
      if (node.contains(targetNode)) {
        acc += targetOffset > 0 ? 1 : 0;
        found = true;
        return;
      }
      acc += 1;
      return;
    }
    if (isHardBreakBr(node) || (isElement(node) && node.tagName === 'BR')) {
      acc += 1;
      return;
    }
    if (node.nodeType === 3) {
      acc += (node as Text).data.length;
      return;
    }

    for (let i = 0; i < node.childNodes.length; i++) {
      const child = node.childNodes[i];
      if (child) {
        walk(child);
        if (found) return;
      }
    }
  }

  walk(rootEl);
  return acc;
}

/**
 * Resolves a canonical `targetUtf16` offset inside `rootEl` back to an exact DOM `{ node, offset }`.
 */
export function resolveDomPointFromUtf16(
  rootEl: HTMLElement,
  targetUtf16: number,
): DomCaretPoint {
  const clampedTarget = Math.max(0, targetUtf16);
  let remaining = clampedTarget;

  function search(container: Node): DomCaretPoint | null {
    for (let i = 0; i < container.childNodes.length; i++) {
      const child = container.childNodes[i];
      if (!child) continue;
      if (isTrailingBr(child)) {
        if (remaining === 0) {
          return { node: container, offset: i };
        }
        continue;
      }
      if (child.nodeType === 3) {
        const len = (child as Text).data.length;
        if (remaining <= len) {
          return { node: child, offset: remaining };
        }
        remaining -= len;
        continue;
      }
      if (isInlineAtom(child) || isHardBreakBr(child) || (isElement(child) && child.tagName === 'BR')) {
        if (remaining === 0) {
          return { node: container, offset: i };
        }
        if (remaining === 1) {
          return { node: container, offset: i + 1 };
        }
        remaining -= 1;
        continue;
      }
      if (isElement(child)) {
        const subLen = measureNodeUtf16Length(child);
        if (remaining <= subLen) {
          const inner = search(child);
          if (inner) return inner;
          return { node: child, offset: child.childNodes.length };
        }
        remaining -= subLen;
      }
    }
    return null;
  }

  const hit = search(rootEl);
  if (hit) return hit;

  // Fallback to end of rootEl (before any trailing <br>)
  const childCount = rootEl.childNodes.length;
  if (childCount > 0) {
    const last = rootEl.childNodes[childCount - 1];
    if (last && isTrailingBr(last)) {
      return { node: rootEl, offset: childCount - 1 };
    }
  }
  return { node: rootEl, offset: childCount };
}

/** Reads browser `window.getSelection()` inside `surfaceEl` into a canonical `SelectionInput` (including cross-block ranges). */
export function readDomSelectionInSurface(surfaceEl: HTMLElement): SelectionInput | null {
  if (typeof window === 'undefined') return null;
  const winSel = window.getSelection();
  if (!winSel || winSel.rangeCount === 0 || !winSel.anchorNode || !winSel.focusNode) {
    return null;
  }
  if (!surfaceEl.contains(winSel.anchorNode) || !surfaceEl.contains(winSel.focusNode)) {
    return null;
  }
  const anchorHit = findEditableBlockRoot(winSel.anchorNode);
  const focusHit = findEditableBlockRoot(winSel.focusNode);
  if (!anchorHit || !focusHit) return null;

  const anchorUtf16 = computeUtf16OffsetFromDomPoint(
    anchorHit.rootEl,
    winSel.anchorNode,
    winSel.anchorOffset,
  );
  const focusUtf16 = computeUtf16OffsetFromDomPoint(
    focusHit.rootEl,
    winSel.focusNode,
    winSel.focusOffset,
  );

  if (anchorHit.blockId === focusHit.blockId && anchorUtf16 === focusUtf16) {
    return {
      kind: 'collapsed',
      blockId: anchorHit.blockId,
      offsetUtf16: anchorUtf16,
    };
  }
  return {
    kind: 'textRange',
    anchor: { blockId: anchorHit.blockId, offsetUtf16: anchorUtf16 },
    focus: { blockId: focusHit.blockId, offsetUtf16: focusUtf16 },
  };
}

/** Restores canonical `SelectionSnapshot` onto browser `window.getSelection()` without unnecessary DOM churn. */
export function applyCanonicalSelectionToDom(
  surfaceEl: HTMLElement,
  selection: SelectionSnapshot,
): boolean {
  if (typeof window === 'undefined' || typeof document === 'undefined') return false;
  const winSel = window.getSelection();
  if (!winSel) return false;

  if (selection.kind === 'collapsed') {
    const blockEl = surfaceEl.querySelector<HTMLElement>(
      `[data-ravz-editable="${CSS.escape(selection.blockId)}"]`,
    );
    if (!blockEl) return false;
    const pt = resolveDomPointFromUtf16(blockEl, selection.offsetUtf16);
    if (
      winSel.rangeCount === 1 &&
      winSel.isCollapsed &&
      winSel.anchorNode === pt.node &&
      winSel.anchorOffset === pt.offset
    ) {
      return true;
    }
    if (document.activeElement !== blockEl) {
      blockEl.focus({ preventScroll: true });
    }
    winSel.setBaseAndExtent(pt.node, pt.offset, pt.node, pt.offset);
    return true;
  }

  if (selection.kind === 'textRange') {
    const anchorEl = surfaceEl.querySelector<HTMLElement>(
      `[data-ravz-editable="${CSS.escape(selection.anchor.blockId)}"]`,
    );
    const focusEl = surfaceEl.querySelector<HTMLElement>(
      `[data-ravz-editable="${CSS.escape(selection.focus.blockId)}"]`,
    );
    if (!anchorEl || !focusEl) return false;
    const aPt = resolveDomPointFromUtf16(anchorEl, selection.anchor.offsetUtf16);
    const fPt = resolveDomPointFromUtf16(focusEl, selection.focus.offsetUtf16);
    if (
      winSel.rangeCount === 1 &&
      winSel.anchorNode === aPt.node &&
      winSel.anchorOffset === aPt.offset &&
      winSel.focusNode === fPt.node &&
      winSel.focusOffset === fPt.offset
    ) {
      return true;
    }
    if (document.activeElement !== focusEl && document.activeElement !== anchorEl) {
      focusEl.focus({ preventScroll: true });
    }
    winSel.setBaseAndExtent(aPt.node, aPt.offset, fPt.node, fPt.offset);
    return true;
  }

  return false;
}
