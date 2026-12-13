/**
 * Swappable Internal Overlay & Positioning Wrapper Interfaces (`@ravz/react/src/primitives/internal/overlay-adapters.ts`, §10.3–§10.5, ADR-W05).
 *
 * Isolates Menu, Dialog, Tooltip, and Floating-Positioning behavior behind narrow internal contracts
 * so implementations can be swapped without changing any public `@ravz/react` signature or behavior.
 */

import type { FloatingPlacementOption, VirtualAnchorRect } from '../types';

export type FloatingPlacement = FloatingPlacementOption;
export type { VirtualAnchorRect };

export interface ViewportBoundary {
  readonly width: number;
  readonly height: number;
  readonly offsetLeft: number;
  readonly offsetTop: number;
}

export interface ComputedFloatingCoordinates {
  readonly x: number;
  readonly y: number;
  readonly actualPlacement: FloatingPlacement;
}

export interface FloatingPositionAdapter {
  readonly id: string;
  computePosition(params: {
    readonly anchor: VirtualAnchorRect;
    readonly floatingWidth: number;
    readonly floatingHeight: number;
    readonly viewport: ViewportBoundary;
    readonly preferredPlacement: FloatingPlacement;
    readonly offsetPx: number;
    readonly paddingPx: number;
    readonly rtl: boolean;
  }): ComputedFloatingCoordinates;
}

/**
 * Default zero-dependency collision-flipping & viewport-shifting positioning adapter (`ADR-W05`).
 */
export const defaultFloatingPositionAdapter: FloatingPositionAdapter = Object.freeze<FloatingPositionAdapter>({
  id: 'ravz.builtin-floating',
  computePosition(params: Parameters<FloatingPositionAdapter['computePosition']>[0]): ComputedFloatingCoordinates {
    const {
      anchor,
      floatingWidth,
      floatingHeight,
      viewport,
      preferredPlacement,
      offsetPx,
      paddingPx,
      rtl,
    } = params;
    const prefersTop = preferredPlacement.startsWith('top');
    const spaceAbove = anchor.top - viewport.offsetTop - paddingPx;
    const spaceBelow = viewport.offsetTop + viewport.height - anchor.bottom - paddingPx;

    let useTop = prefersTop;
    if (prefersTop && spaceAbove < floatingHeight + offsetPx && spaceBelow > spaceAbove) {
      useTop = false;
    } else if (!prefersTop && spaceBelow < floatingHeight + offsetPx && spaceAbove > spaceBelow) {
      useTop = true;
    }

    const rawY = useTop
      ? anchor.top - floatingHeight - offsetPx
      : anchor.bottom + offsetPx;
    const minY = viewport.offsetTop + paddingPx;
    const maxY = Math.max(minY, viewport.offsetTop + viewport.height - floatingHeight - paddingPx);
    const y = Math.min(maxY, Math.max(minY, Math.round(rawY)));

    const isStart = preferredPlacement.endsWith('-start');
    const isEnd = preferredPlacement.endsWith('-end');
    let rawX: number;
    if (isStart) {
      rawX = rtl ? anchor.right - floatingWidth : anchor.left;
    } else if (isEnd) {
      rawX = rtl ? anchor.left : anchor.right - floatingWidth;
    } else {
      rawX = anchor.left + anchor.width / 2 - floatingWidth / 2;
    }

    const minX = viewport.offsetLeft + paddingPx;
    const maxX = Math.max(minX, viewport.offsetLeft + viewport.width - floatingWidth - paddingPx);
    const x = Math.min(maxX, Math.max(minX, Math.round(rawX)));

    const suffix = isStart ? '-start' : isEnd ? '-end' : '';
    const actualPlacement = `${useTop ? 'top' : 'bottom'}${suffix}` as FloatingPlacement;

    return { x, y, actualPlacement };
  },
});

export interface MenuKeyboardControllerContract {
  readonly id: string;
  resolveNextIndex(params: {
    readonly items: ReadonlyArray<{ readonly disabled: boolean; readonly label: string }>;
    readonly currentIndex: number;
    readonly key: string;
    readonly typeaheadBuffer: string;
  }): { readonly nextIndex: number; readonly nextBuffer: string; readonly handled: boolean };
}

export const defaultMenuKeyboardAdapter: MenuKeyboardControllerContract = Object.freeze<MenuKeyboardControllerContract>({
  id: 'ravz.builtin-menu-keyboard',
  resolveNextIndex(params: Parameters<MenuKeyboardControllerContract['resolveNextIndex']>[0]) {
    const { items, currentIndex, key, typeaheadBuffer } = params;
    const enabledIndices: number[] = [];
    for (let i = 0; i < items.length; i++) {
      if (!items[i]!.disabled) enabledIndices.push(i);
    }
    if (enabledIndices.length === 0) {
      return { nextIndex: -1, nextBuffer: '', handled: false };
    }

    if (key === 'ArrowDown') {
      const pos = enabledIndices.indexOf(currentIndex);
      const next = pos === -1 ? enabledIndices[0]! : enabledIndices[(pos + 1) % enabledIndices.length]!;
      return { nextIndex: next, nextBuffer: '', handled: true };
    }
    if (key === 'ArrowUp') {
      const pos = enabledIndices.indexOf(currentIndex);
      const next =
        pos <= 0
          ? enabledIndices[enabledIndices.length - 1]!
          : enabledIndices[pos - 1]!;
      return { nextIndex: next, nextBuffer: '', handled: true };
    }
    if (key === 'Home') {
      return { nextIndex: enabledIndices[0]!, nextBuffer: '', handled: true };
    }
    if (key === 'End') {
      return { nextIndex: enabledIndices[enabledIndices.length - 1]!, nextBuffer: '', handled: true };
    }
    if (key.length === 1 && /\S/.test(key)) {
      const query = (typeaheadBuffer + key).toLowerCase();
      const startOffset = currentIndex >= 0 ? currentIndex + 1 : 0;
      for (let step = 0; step < items.length; step++) {
        const idx = (startOffset + step) % items.length;
        const item = items[idx]!;
        if (!item.disabled && item.label.trim().toLowerCase().startsWith(query)) {
          return { nextIndex: idx, nextBuffer: query, handled: true };
        }
      }
      return { nextIndex: currentIndex, nextBuffer: query, handled: true };
    }
    return { nextIndex: currentIndex, nextBuffer: typeaheadBuffer, handled: false };
  },
});

export interface DialogFocusTrapContract {
  readonly id: string;
  trapTabKey(container: HTMLElement, shiftKey: boolean): boolean;
  setSiblingsInert(dialogEl: HTMLElement): () => void;
}

const FOCUSABLE_SELECTOR =
  'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

export const defaultDialogFocusTrapAdapter: DialogFocusTrapContract = Object.freeze<DialogFocusTrapContract>({
  id: 'ravz.builtin-dialog-trap',
  trapTabKey(container: HTMLElement, shiftKey: boolean): boolean {
    const doc = container.ownerDocument;
    const nodes = Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
      (el) => !el.hasAttribute('hidden') && el.getAttribute('aria-hidden') !== 'true',
    );
    if (nodes.length === 0) {
      container.focus();
      return true;
    }
    const first = nodes[0]!;
    const last = nodes[nodes.length - 1]!;
    const active = doc.activeElement;
    if (shiftKey && (active === first || !container.contains(active))) {
      last.focus();
      return true;
    }
    if (!shiftKey && (active === last || !container.contains(active))) {
      first.focus();
      return true;
    }
    return false;
  },

  setSiblingsInert(dialogEl: HTMLElement): () => void {
    const parent = dialogEl.parentElement;
    if (!parent) return () => {};
    const modified: Array<{ el: HTMLElement; prevInert: boolean; prevAriaHidden: string | null }> = [];
    for (let c = parent.firstElementChild; c !== null; c = c.nextElementSibling) {
      if (c === dialogEl || c.contains(dialogEl)) continue;
      const htmlEl = c as HTMLElement & { inert?: boolean };
      modified.push({
        el: htmlEl,
        prevInert: Boolean(htmlEl.inert),
        prevAriaHidden: htmlEl.getAttribute('aria-hidden'),
      });
      htmlEl.inert = true;
      htmlEl.setAttribute('aria-hidden', 'true');
    }
    return () => {
      for (const m of modified) {
        (m.el as HTMLElement & { inert?: boolean }).inert = m.prevInert;
        if (m.prevAriaHidden === null) m.el.removeAttribute('aria-hidden');
        else m.el.setAttribute('aria-hidden', m.prevAriaHidden);
      }
    };
  },
});
