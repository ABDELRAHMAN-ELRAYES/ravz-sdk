import { createEditor, intents } from '@ravz/core';

export async function runBrowserConsumer(wasmUrl) {
  const editor = await createEditor({ wasm: { wasmUrl }, seed: '303' });
  editor.dispatchIntent(intents.insertText('Vite consumer ready'));
  const exported = editor.exportDocument();
  editor.dispose();
  return exported.documentJson;
}
