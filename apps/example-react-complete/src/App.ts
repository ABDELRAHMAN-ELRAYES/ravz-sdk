/**
 * Pure End-User Block Document `<RavzEditor />` Page (`apps/example-react-complete`).
 * Uses ONLY `@ravz/react-kit` public exports and `@ravz/react-kit/styles.css`.
 */

import { createElement, useMemo, type ReactElement } from 'react';
import {
  preloadRavz,
  RavzEditor,
  type AssetAdapter,
  type PickedImageAsset,
} from '@ravz/react-kit';

void preloadRavz({ wasmUrl: '/ravz_wasm.wasm' });

export function CompleteEditorDemo(): ReactElement {
  const assets = useMemo<AssetAdapter>(
    () => ({
      pick: () =>
        new Promise<PickedImageAsset | null>((resolve) => {
          const input = document.createElement('input');
          input.type = 'file';
          input.accept = 'image/*';
          input.onchange = () => {
            const file = input.files?.[0];
            if (!file) {
              resolve(null);
              return;
            }
            const reader = new FileReader();
            reader.onload = () => {
              const uri = typeof reader.result === 'string' ? reader.result : '';
              resolve(uri ? { assetId: `local-${Date.now()}`, uri, alt: file.name } : null);
            };
            reader.onerror = () => resolve(null);
            reader.readAsDataURL(file);
          };
          input.click();
        }),
    }),
    [],
  );

  return createElement(RavzEditor, {
    wasm: { wasmUrl: '/ravz_wasm.wasm' },
    assets,
    autoFocus: 'start',
    placeholder: "Type '/' for commands",
    layout: {
      height: '100vh',
      scrollMode: 'internal',
      contentWidth: 'readable',
      canvas: 'flow',
      portal: 'root',
    },
  });
}
