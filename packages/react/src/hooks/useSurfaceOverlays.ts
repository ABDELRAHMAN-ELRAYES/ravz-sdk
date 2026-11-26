import { useCallback, useRef, useSyncExternalStore } from 'react';
import type { InteractionStore } from '../store/InteractionStore';
import type { BlockIdString } from '../types/wire';

export function useDragPreview(interactions: InteractionStore) {
  const subscribe = useCallback(
    (fn: () => void) => interactions.subscribeDragPreview(fn),
    [interactions],
  );
  const getSnapshot = useCallback(() => interactions.getDragPreview(), [interactions]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useOverlaysSnapshot(interactions: InteractionStore) {
  const cached = useRef({
    slash: interactions.getSlashMenu(),
    mention: interactions.getMentionMenu(),
    blockMenu: interactions.getBlockMenu(),
  });
  const subscribe = useCallback(
    (fn: () => void) => interactions.subscribeOverlays(fn),
    [interactions],
  );
  const getSnapshot = useCallback(() => {
    const slash = interactions.getSlashMenu();
    const mention = interactions.getMentionMenu();
    const blockMenu = interactions.getBlockMenu();
    const prev = cached.current;
    if (prev.slash === slash && prev.mention === mention && prev.blockMenu === blockMenu) {
      return prev;
    }
    const next = { slash, mention, blockMenu };
    cached.current = next;
    return next;
  }, [interactions]);
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}

export function useIsBlockHovered(interactions: InteractionStore, blockId: BlockIdString): boolean {
  const subscribe = useCallback(
    (onStoreChange: () => void) => interactions.subscribeBlockHover(blockId, onStoreChange),
    [blockId, interactions],
  );
  const getSnapshot = useCallback(
    () => interactions.getHoveredBlockId() === blockId,
    [blockId, interactions],
  );
  return useSyncExternalStore(subscribe, getSnapshot, getSnapshot);
}
