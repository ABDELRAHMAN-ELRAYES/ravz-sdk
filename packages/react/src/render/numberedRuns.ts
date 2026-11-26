import type { EditorStore } from '../store/EditorStore';
import type { BlockIdString } from '../types/wire';

export function computeNumberedRunIndices(
  store: EditorStore,
  ids: readonly BlockIdString[],
): Map<BlockIdString, number> {
  const map = new Map<BlockIdString, number>();
  let counter = 0;
  for (const id of ids) {
    const blk = store.getBlock(id);
    if (blk?.blockType === 'core.numbered_list_item') {
      if (counter === 0) {
        const startProp = blk.properties.start;
        counter = typeof startProp === 'number' && startProp >= 1 ? Math.floor(startProp) : 1;
      } else {
        counter += 1;
      }
      map.set(id, counter);
    } else {
      counter = 0;
    }
  }
  return map;
}
