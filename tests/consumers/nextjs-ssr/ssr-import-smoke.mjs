// Simulates a Next.js App Router Server Component / Route Handler environment (`§13.3`, `§17.3`):
// Poison `window`, `document`, and `HTMLElement` via throwing getters BEFORE importing `@ravz/core`
// to prove zero browser/DOM globals are touched during SSR import OR server-side render-tree projection.

import assert from 'node:assert/strict';

for (const forbiddenGlobal of ['window', 'document', 'HTMLElement', 'MutationObserver']) {
  Object.defineProperty(globalThis, forbiddenGlobal, {
    configurable: true,
    get() {
      throw new Error(`SSR_VIOLATION: @ravz/core accessed browser global '${forbiddenGlobal}'`);
    },
  });
}

const { createEditor, intents } = await import('@ravz/core');

const editor = await createEditor({ seed: '202' });
editor.dispatchIntent(intents.insertText('Server-rendered heading'));
const renderTree = editor.store.getSnapshot().renderTree;
assert.ok(renderTree && Array.isArray(renderTree.root) && renderTree.root.length === 1);
editor.dispose();

console.log('[consumer:nextjs-ssr] OK — zero DOM global touches during SSR import and server render-tree projection.');
