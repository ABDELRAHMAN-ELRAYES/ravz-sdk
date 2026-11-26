import type { ClipboardController } from '../adapter/ClipboardController';
import type { GeometryRegistry } from '../adapter/GeometryRegistry';
import type { EditorInputAdapter } from '../adapter/InputController';
import type { KeymapResolver } from './keymap';
import type { BlockRendererRegistry, InlineRendererRegistry } from '../render/BlockRendererRegistry';
import type { EditorStore } from '../store/EditorStore';

/**
 * Private internal-only runtime handles attached to each `RavzEditor` instance.
 * Never re-exported from `packages/react-native/src/index.ts` (`API-001`).
 */
export interface InternalEditorAccess {
  readonly store: EditorStore;
  readonly adapter: EditorInputAdapter;
  readonly clipboard: ClipboardController;
  readonly geometry: GeometryRegistry;
  readonly blockRenderers: BlockRendererRegistry;
  readonly inlineRenderers: InlineRendererRegistry;
  readonly extensionKeymap: KeymapResolver | null;
}

const INTERNAL_ACCESS = Symbol('ravz.internalEditorAccess');

export function attachInternalEditorAccess(
  target: object,
  access: InternalEditorAccess,
): void {
  Object.defineProperty(target, INTERNAL_ACCESS, {
    value: access,
    enumerable: false,
    configurable: false,
    writable: false,
  });
}

/** Retrieves internal store/adapter/registry plumbing for SDK UI surfaces (`EditorSurface`) and tests. */
export function getInternalEditorAccess(editor: object): InternalEditorAccess {
  const acc = (editor as { [INTERNAL_ACCESS]?: InternalEditorAccess })[INTERNAL_ACCESS];
  if (!acc) {
    throw new Error('RavzEditor internal access missing');
  }
  return acc;
}
