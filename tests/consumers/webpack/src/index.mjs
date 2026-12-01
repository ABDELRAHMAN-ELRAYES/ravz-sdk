import { createEditor, intents } from '@ravz/core';

export async function runWebpackConsumer(wasmBytes) {
  const editor = await createEditor({ wasm: { wasmBytes }, seed: '404' });
  editor.dispatchIntent(intents.insertText('Webpack consumer ready'));
  const doc = editor.exportDocument().documentJson;
  editor.dispose();
  return doc;
}
