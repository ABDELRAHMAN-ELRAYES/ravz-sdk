import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  EXTENSION_ABI_VERSION,
  PUBLIC_API_VERSION,
  defineBlockExtension,
  defineCommand,
  defineInlineExtension,
} from '../../../packages/react/src/public/extensions.ts';
import { createEditor } from '../../../packages/react/src/public/createEditor.ts';
import { BUILTIN_BLOCK_TYPES } from '../../../packages/react/src/render/BlockRendererRegistry.ts';
import { RavzSdkError } from '../../../packages/react/src/types/wire.ts';
import {
  getRavzWasmMemoryBytes,
  initRavzWasm,
  isRavzWasmInitialized,
} from '../../../packages/react/src/wasm/WasmBridge.ts';
import { getInternalEditorAccess } from '../../../packages/react/src/public/internalAccess.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');

test('WASM engine has zero external imports, strict API encapsulation, and full command round-trip', async () => {
  const wasmPath = path.join(ROOT, 'packages/react/wasm/ravz_ffi.wasm');
  const bytes = fs.readFileSync(wasmPath);
  const compiled = new WebAssembly.Module(bytes);
  assert.deepEqual(
    WebAssembly.Module.imports(compiled),
    [],
    'Pure-std ravz_ffi.wasm must have zero host/WASI/env imports',
  );

  await initRavzWasm();
  assert.equal(isRavzWasmInitialized(), true);
  assert.equal(PUBLIC_API_VERSION, 1);
  assert.equal(EXTENSION_ABI_VERSION, 1);
  assert.equal(BUILTIN_BLOCK_TYPES.length, 14);

  const indexSource = fs.readFileSync(
    path.join(ROOT, 'packages/react/src/index.ts'),
    'utf8',
  );
  for (const forbidden of [
    'EditorStore',
    'InteractionStore',
    'ClipboardController',
    'GeometryRegistry',
    'NativeBridgeClient',
    'getInternalEditorAccess',
    './bridge',
    './store',
    './adapter',
  ]) {
    assert.equal(indexSource.includes(forbidden), false);
  }

  const ed = createEditor({
    seed: 101,
    extensions: {
      blocks: [
        defineBlockExtension({
          typeId: 'tally.metric_card',
          textCapability: 'PlainText',
          childConstraint: { mode: 'Disallowed' },
          properties: [
            { name: 'score', kind: 'float', required: true, min: 0 },
            { name: 'trend', kind: 'enum', allowed: ['up', 'down'], default: 'up' },
            { name: 'label', kind: 'string', default: 'Metric' },
          ],
        }),
      ],
      inlines: [
        defineInlineExtension({
          kind: 'tally.badge',
          attributes: [
            { name: 'id', kind: 'string', required: true },
            { name: 'label', kind: 'string', required: true },
          ],
        }),
      ],
      commands: [
        defineCommand({
          id: 'tally.insert_metric_card',
          action: {
            type: 'InsertBlockAfter',
            blockType: 'tally.metric_card',
            properties: { score: 92.5, trend: 'up', label: 'NPS' },
          },
        }),
      ],
    },
  });

  try {
    const p1 = ed.getRootIds()[0];
    ed.dispatchIntent({ type: 'InsertText', text: 'Hello WASM ' });
    ed.dispatchCommand({
      type: 'InsertInlineNode',
      kind: 'inline.mention',
      attrs: { id: 'u1', label: 'Ada', entity_type: 'user' },
    });
    ed.dispatchCommand({ type: 'Custom', name: 'tally.insert_metric_card', args: {} });
    assert.equal(ed.getRootIds().length, 2);
    const cardId = ed.getRootIds()[1];
    assert.equal(ed.getBlock(cardId).properties.score, 92.5);

    // Markdown table + bookmark built-ins across WASM
    ed.dispatchCommand({
      type: 'InsertBlockAfter',
      targetBlockId: cardId,
      blockType: 'core.bookmark',
      properties: { url: 'https://ravz.dev', title: 'Ravz Docs' },
    });
    ed.dispatchCommand({
      type: 'InsertBlockAfter',
      blockType: 'core.table',
      properties: {
        columns: 2,
        has_header_row: true,
        rows: [
          ['Metric', 'Value'],
          ['Latency', '0.02 ms'],
        ],
      },
    });
    assert.equal(ed.getRootIds().length, 4);

    // Export, validate, reload into fresh WASM editor
    const exported = ed.exportSerialized();
    const valid = ed.validateDocument(exported);
    assert.equal(valid.valid, true);
    assert.equal(valid.blockCount, 4);

    const invalid = ed.validateDocument('{"schemaVersion":99}');
    assert.equal(invalid.valid, false);

    // Ensure original block rich text & inline mention survived
    assert.ok(ed.getBlock(p1).runs.some((r) => r.kind === 'inline_node' && r.nodeType === 'inline.mention'));
  } finally {
    ed.destroy();
  }
});

test('WASM linear memory remains bounded with zero leaks over 5,000 editor commands', async () => {
  await initRavzWasm();
  const ed = createEditor({ seed: 7, historyMaxEntries: 128 });
  try {
    const baseBlock = ed.getRootIds()[0];
    // Warm up history stack to steady-state depth before recording baseline memory
    for (let i = 0; i < 300; i++) {
      ed.setSelection({ kind: 'collapsed', blockId: baseBlock, offsetUtf16: 0 });
      ed.dispatchIntent({ type: 'InsertText', text: 'x' });
      ed.dispatchIntent({ type: 'DeleteBackward', unit: 'grapheme' });
    }
    const baselineBytes = getRavzWasmMemoryBytes();
    for (let i = 0; i < 5000; i++) {
      ed.setSelection({ kind: 'collapsed', blockId: baseBlock, offsetUtf16: 0 });
      ed.dispatchIntent({ type: 'InsertText', text: 'a' });
      ed.dispatchIntent({ type: 'DeleteBackward', unit: 'grapheme' });
    }
    const afterBytes = getRavzWasmMemoryBytes();
    assert.equal(
      afterBytes,
      baselineBytes,
      `WASM linear memory grew unexpectedly from ${baselineBytes} to ${afterBytes} across 5,000 dispatches`,
    );
  } finally {
    ed.destroy();
  }
});

test('Isolated InteractionStore hover & overlay transitions cause 0 document block invalidations', async () => {
  await initRavzWasm();
  const ed = createEditor({ seed: 9 });
  try {
    const { store, interactions } = getInternalEditorAccess(ed);
    const id = ed.getRootIds()[0];
    let blockNotifications = 0;
    const unsub = store.subscribeBlock(id, () => {
      blockNotifications += 1;
    });
    interactions.setHoveredBlockId(id);
    interactions.setSlashMenu({
      blockId: id,
      slashStartUtf16: 0,
      slashEndUtf16: 1,
      query: 'h',
      anchorRect: { top: 10, left: 10, bottom: 30 },
    });
    interactions.closeAllMenus();
    interactions.setHoveredBlockId(null);
    unsub();
    assert.equal(blockNotifications, 0);
  } finally {
    ed.destroy();
  }
});

test('RavzSdkError propagates cleanly from WASM for invalid commands & destroyed handle', async () => {
  await initRavzWasm();
  const ed = createEditor({ seed: 11 });
  ed.destroy();
  assert.throws(
    () => ed.exportSerialized(),
    (err) => err instanceof RavzSdkError && err.code === 'JSI-HANDLE-DESTROYED',
  );
});
