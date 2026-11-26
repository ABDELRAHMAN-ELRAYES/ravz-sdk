import { useCallback, useRef, useSyncExternalStore } from 'react';
import type { EditorStore } from './EditorStore';
import type {
  BlockIdString,
  BlockSnapshot,
  CompositionSnapshot,
  ParentKey,
  PropertyValueJson,
  SelectionSnapshot,
  ToolbarSnapshot,
} from '../types/wire';

export function useDocumentMetadata(
  store: EditorStore,
): Readonly<Record<string, PropertyValueJson>> {
  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeMetadata(onStoreChange),
    [store],
  );
  const getSnapshot = useCallback(() => store.getDocumentMetadata(), [store]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useBlock(store: EditorStore, blockId: BlockIdString): BlockSnapshot | undefined {
  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeBlock(blockId, onStoreChange),
    [store, blockId],
  );
  const getSnapshot = useCallback(() => store.getBlock(blockId), [store, blockId]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useChildIds(
  store: EditorStore,
  parentKey: ParentKey,
): readonly BlockIdString[] {
  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeParent(parentKey, onStoreChange),
    [store, parentKey],
  );
  const getSnapshot = useCallback(() => store.getChildIds(parentKey), [store, parentKey]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useRootIds(store: EditorStore): readonly BlockIdString[] {
  return useChildIds(store, 'root');
}

export function useSelection(store: EditorStore): SelectionSnapshot {
  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeSelection(onStoreChange),
    [store],
  );
  const getSnapshot = useCallback(() => store.getSelection(), [store]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useToolbarState(store: EditorStore): ToolbarSnapshot {
  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeToolbar(onStoreChange),
    [store],
  );
  const getSnapshot = useCallback(() => store.getToolbarState(), [store]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useComposition(store: EditorStore): CompositionSnapshot | null {
  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeComposition(onStoreChange),
    [store],
  );
  const getSnapshot = useCallback(() => store.getComposition(), [store]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export interface BlockSelectionView {
  readonly selected: boolean;
  readonly isFocusBlock: boolean;
  readonly localRangeUtf16: readonly [number, number] | null;
}

/**
 * Memoizes per-block selection state so blocks unrelated to selection changes keep `===` slices.
 */
export function useBlockSelection(store: EditorStore, blockId: BlockIdString): BlockSelectionView {
  const cached = useRef<BlockSelectionView>({
    selected: false,
    isFocusBlock: false,
    localRangeUtf16: null,
  });

  const subscribe = useCallback(
    (onStoreChange: () => void) => store.subscribeSelection(onStoreChange),
    [store],
  );
  const getSnapshot = useCallback((): BlockSelectionView => {
    const sel = store.getSelection();
    let next: BlockSelectionView;
    if (sel.kind === 'collapsed' && sel.blockId === blockId) {
      next = {
        selected: true,
        isFocusBlock: true,
        localRangeUtf16: [sel.offsetUtf16, sel.offsetUtf16],
      };
    } else if (sel.kind === 'textRange') {
      if (sel.anchor.blockId === blockId && sel.focus.blockId === blockId) {
        const lo = Math.min(sel.anchor.offsetUtf16, sel.focus.offsetUtf16);
        const hi = Math.max(sel.anchor.offsetUtf16, sel.focus.offsetUtf16);
        next = { selected: true, isFocusBlock: true, localRangeUtf16: [lo, hi] };
      } else if (sel.focus.blockId === blockId) {
        next = {
          selected: true,
          isFocusBlock: true,
          localRangeUtf16: [sel.focus.offsetUtf16, sel.focus.offsetUtf16],
        };
      } else if (sel.anchor.blockId === blockId) {
        next = {
          selected: true,
          isFocusBlock: false,
          localRangeUtf16: [sel.anchor.offsetUtf16, sel.anchor.offsetUtf16],
        };
      } else {
        next = { selected: false, isFocusBlock: false, localRangeUtf16: null };
      }
    } else if (sel.kind === 'block' && sel.blockIds.includes(blockId)) {
      next = { selected: true, isFocusBlock: sel.blockIds[sel.blockIds.length - 1] === blockId, localRangeUtf16: null };
    } else {
      next = { selected: false, isFocusBlock: false, localRangeUtf16: null };
    }

    const prev = cached.current;
    if (
      prev.selected === next.selected &&
      prev.isFocusBlock === next.isFocusBlock &&
      ((prev.localRangeUtf16 === null && next.localRangeUtf16 === null) ||
        (prev.localRangeUtf16 !== null &&
          next.localRangeUtf16 !== null &&
          prev.localRangeUtf16[0] === next.localRangeUtf16[0] &&
          prev.localRangeUtf16[1] === next.localRangeUtf16[1]))
    ) {
      return prev;
    }
    cached.current = next;
    return next;
  }, [store, blockId]);

  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}
