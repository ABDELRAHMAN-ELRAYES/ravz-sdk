import type { ClipboardController } from '../adapter/ClipboardController';
import type { GeometryRegistry } from '../adapter/GeometryRegistry';
import type { BlockRendererRegistry, InlineRendererRegistry } from '../render/BlockRendererRegistry';
import type { EditorStore } from '../store/EditorStore';
import type { InteractionStore } from '../store/InteractionStore';
import type { KeymapResolver } from './keymap';

export interface InternalEditorAccess {
  readonly store: EditorStore;
  readonly interactions: InteractionStore;
  readonly clipboard: ClipboardController;
  readonly geometry: GeometryRegistry;
  readonly blockRenderers: BlockRendererRegistry;
  readonly inlineRenderers: InlineRendererRegistry;
  readonly extensionKeymap: KeymapResolver;
}

const INTERNAL_ACCESS = Symbol('ravz.web.internalEditorAccess');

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

export function getInternalEditorAccess(editor: object): InternalEditorAccess {
  const acc = (editor as { [INTERNAL_ACCESS]?: InternalEditorAccess })[INTERNAL_ACCESS];
  if (!acc) {
    throw new Error('RavzEditor internal access missing');
  }
  return acc;
}
