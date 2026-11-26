import type { BlockIdString, BlockSnapshot, DeltaPayload, ParentKey } from '../types/wire';

export const EMPTY_CHILD_IDS: readonly BlockIdString[] = Object.freeze([]);

export function freezeShallowBlock(block: BlockSnapshot): BlockSnapshot {
  return Object.freeze(block);
}

/**
 * Applies full parent child array replacements and positional splice patches
 * onto `childrenByParent`, returning the set of dirty parent keys.
 */
export function applyParentChildrenDelta(
  childrenByParent: Map<ParentKey, readonly BlockIdString[]>,
  delta: DeltaPayload,
): Set<ParentKey> {
  const dirtyParents = new Set<ParentKey>();
  for (const [parentKey, nextIds] of Object.entries(delta.parentChildren)) {
    childrenByParent.set(parentKey, Object.freeze([...nextIds]));
    dirtyParents.add(parentKey);
  }
  if (delta.parentPatches) {
    for (const [parentKey, patch] of Object.entries(delta.parentPatches)) {
      const prev = childrenByParent.get(parentKey) ?? EMPTY_CHILD_IDS;
      const removeSet = new Set<BlockIdString>(patch.remove);
      for (const item of patch.insert) {
        removeSet.add(item.id);
      }
      const next: BlockIdString[] = prev.filter((id) => !removeSet.has(id));
      const sortedInserts = [...patch.insert].sort((a, b) => a.index - b.index);
      for (const item of sortedInserts) {
        const idx = Math.max(0, Math.min(item.index, next.length));
        next.splice(idx, 0, item.id);
      }
      childrenByParent.set(parentKey, Object.freeze(next));
      dirtyParents.add(parentKey);
    }
  }
  return dirtyParents;
}
