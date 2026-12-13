/**
 * Framework-Free Vanilla DOM Playground Entry (`apps/playground-web/src/vanilla.ts`, §3.2 Rule 1, §13.4).
 *
 * Uses ONLY `@ravz/core` and `@ravz/web`. Runs in browsers with ZERO React in `node_modules` or `importmap`.
 */

import { commands, createEditor, type CoreWasmLoadOptions, type RavzCoreEditor } from '@ravz/core';
import { createSurface, type Surface } from '@ravz/web';

export interface VanillaPlaygroundHandle {
  readonly editor: RavzCoreEditor;
  readonly surface: Surface;
  dispose(): void;
}

export async function mountVanillaPlayground(
  rootContainer: HTMLElement,
  wasm?: CoreWasmLoadOptions,
): Promise<VanillaPlaygroundHandle> {
  const doc = rootContainer.ownerDocument;
  const controlsBar = doc.createElement('div');
  controlsBar.setAttribute('role', 'group');
  controlsBar.setAttribute('aria-label', 'Vanilla editor controls');

  const boldBtn = doc.createElement('button');
  boldBtn.type = 'button';
  boldBtn.textContent = 'Bold';
  boldBtn.setAttribute('data-testid', 'vanilla-bold-btn');

  const statusSpan = doc.createElement('span');
  statusSpan.setAttribute('data-testid', 'vanilla-revision');

  const surfaceHost = doc.createElement('div');
  surfaceHost.setAttribute('data-testid', 'vanilla-surface-host');

  controlsBar.append(boldBtn, statusSpan);
  rootContainer.append(controlsBar, surfaceHost);

  const editor = await createEditor({
    offsetUnit: 'utf16',
    ...(wasm ? { wasm } : {}),
  });

  const surface = createSurface(surfaceHost, {
    editor,
    accessibleName: 'Vanilla @ravz/web editor',
    placeholder: 'Type in vanilla @ravz/web...',
  });

  const syncRev = (): void => {
    statusSpan.textContent = `rev:${editor.store.getSnapshot().revision}`;
  };
  syncRev();
  const unsub = editor.store.subscribe(syncRev);

  boldBtn.addEventListener('mousedown', (ev) => ev.preventDefault());
  boldBtn.addEventListener('click', () => {
    editor.dispatch(commands.toggleMark('bold'));
    surface.focus({ preventScroll: true });
  });

  return {
    editor,
    surface,
    dispose() {
      unsub();
      surface.dispose();
      editor.dispose();
      rootContainer.textContent = '';
    },
  };
}
