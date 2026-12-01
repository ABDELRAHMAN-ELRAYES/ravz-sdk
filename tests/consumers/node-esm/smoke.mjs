import assert from 'node:assert/strict';
import { commands, createEditor, intents, negotiate } from '@ravz/core';

const coreHello = await negotiate();
assert.equal(coreHello.selectedProtocol, '1.0');

const editor = await createEditor({ seed: '101' });
let eventCount = 0;
const unsubscribe = editor.store.subscribe(() => {
  eventCount += 1;
});

const r1 = editor.dispatchIntent(intents.insertText('Consumer Node ESM OK'));
assert.equal(r1.status, 'applied');

const snap = editor.store.getSnapshot();
assert.ok(snap.renderTree && snap.renderTree.root.length >= 1);

const exported = editor.exportDocument(true);
assert.ok(exported.documentJson.includes('Consumer Node ESM OK'));
assert.ok(exported.fingerprint && exported.fingerprint.length > 0);
assert.ok(eventCount >= 1);

unsubscribe();
editor.dispose();

// Calling after dispose throws coded DISPOSED error
assert.throws(
  () => editor.dispatch(commands.undo()),
  (err) => err && err.code === 'DISPOSED',
);

console.log('[consumer:node-esm] OK — installed packed @ravz/core + @ravz/wasm tarballs and verified full lifecycle.');
