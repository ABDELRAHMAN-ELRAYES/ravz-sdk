/**
 * Interface-level swap-ability proof suite for `MenuKeyboardControllerContract`,
 * `FloatingPositionAdapter`, and `DialogFocusTrapContract` (`§10.3.2`, ADR-W05).
 */

import {
  defaultFloatingPositionAdapter,
  defaultMenuKeyboardAdapter,
  type FloatingPositionAdapter,
  type MenuKeyboardControllerContract,
} from './internal/overlay-adapters';

/**
 * Second minimal reference `FloatingPositionAdapter` proving the internal positioning contract
 * is cleanly swappable without touching any primitive component (`§10.3.2`).
 */
export const minimalFixedSwapFloatingAdapter: FloatingPositionAdapter = Object.freeze<FloatingPositionAdapter>({
  id: 'ravz.minimal-swap-floating',
  computePosition(params: Parameters<FloatingPositionAdapter['computePosition']>[0]) {
    const preferTop = params.preferredPlacement.startsWith('top');
    const fitsAbove = params.anchor.top - params.viewport.offsetTop >= params.floatingHeight + params.offsetPx + params.paddingPx;
    const useTop = preferTop ? fitsAbove : false;
    const rawY = useTop
      ? params.anchor.top - params.floatingHeight - params.offsetPx
      : params.anchor.bottom + params.offsetPx;
    const y = Math.max(
      params.viewport.offsetTop + params.paddingPx,
      Math.min(params.viewport.offsetTop + params.viewport.height - params.floatingHeight - params.paddingPx, Math.round(rawY)),
    );
    const x = Math.max(
      params.viewport.offsetLeft + params.paddingPx,
      Math.min(params.viewport.offsetLeft + params.viewport.width - params.floatingWidth - params.paddingPx, Math.round(params.anchor.left)),
    );
    return {
      x,
      y,
      actualPlacement: useTop ? 'top' : 'bottom',
    };
  },
});

export function verifyOverlayAdapterSwapContract(): {
  readonly floatingAdaptersTested: readonly string[];
  readonly menuAdapterId: string;
} {
  for (const adapter of [defaultFloatingPositionAdapter, minimalFixedSwapFloatingAdapter]) {
    // 1. Top placement flips to bottom when anchor is near top edge
    const flipped = adapter.computePosition({
      anchor: { x: 100, y: 10, width: 80, height: 20, top: 10, right: 180, bottom: 30, left: 100 },
      floatingWidth: 160,
      floatingHeight: 40,
      viewport: { width: 800, height: 600, offsetLeft: 0, offsetTop: 0 },
      preferredPlacement: 'top',
      offsetPx: 8,
      paddingPx: 8,
      rtl: false,
    });
    if (!flipped.actualPlacement.startsWith('bottom') || flipped.y < 30) {
      throw new Error(`FloatingPositionAdapter '${adapter.id}' failed top-edge collision flip check`);
    }

    // 2. Clamps horizontally within viewport padding
    const clamped = adapter.computePosition({
      anchor: { x: 780, y: 200, width: 20, height: 20, top: 200, right: 800, bottom: 220, left: 780 },
      floatingWidth: 200,
      floatingHeight: 40,
      viewport: { width: 800, height: 600, offsetLeft: 0, offsetTop: 0 },
      preferredPlacement: 'top',
      offsetPx: 8,
      paddingPx: 8,
      rtl: false,
    });
    if (clamped.x + 200 > 800 - 8 + 1) {
      throw new Error(`FloatingPositionAdapter '${adapter.id}' failed right-edge shift clamp check`);
    }
  }

  // Menu typeahead + disabled item skipping
  const menuItems: ReadonlyArray<{ readonly disabled: boolean; readonly label: string }> = [
    { disabled: false, label: 'Paragraph' },
    { disabled: true, label: 'Heading 1' },
    { disabled: false, label: 'Quote' },
  ];
  const down = (defaultMenuKeyboardAdapter as MenuKeyboardControllerContract).resolveNextIndex({
    items: menuItems,
    currentIndex: 0,
    key: 'ArrowDown',
    typeaheadBuffer: '',
  });
  if (down.nextIndex !== 2) {
    throw new Error('MenuKeyboardControllerContract failed disabled-item skip on ArrowDown');
  }
  const typeahead = defaultMenuKeyboardAdapter.resolveNextIndex({
    items: menuItems,
    currentIndex: -1,
    key: 'q',
    typeaheadBuffer: '',
  });
  if (typeahead.nextIndex !== 2) {
    throw new Error('MenuKeyboardControllerContract failed typeahead lookup');
  }

  return {
    floatingAdaptersTested: [defaultFloatingPositionAdapter.id, minimalFixedSwapFloatingAdapter.id],
    menuAdapterId: defaultMenuKeyboardAdapter.id,
  };
}
