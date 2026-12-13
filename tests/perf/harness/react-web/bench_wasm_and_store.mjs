import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

import { commands, createEditor, intents } from '../../../../packages/core/src/index.ts';
import { instantiateRavzWasm } from '../../../../packages/wasm/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../../..');
const WASM_BYTES = fs.readFileSync(path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm'));

function makeDocJson(count) {
  const blocks = [];
  for (let i = 1; i <= count; i += 1) {
    blocks.push({
      id: i.toString(16).padStart(32, '0'),
      type: i % 5 === 1 ? 'core.heading' : 'core.paragraph',
      parentId: null,
      position: `w${i.toString(36).padStart(4, '0')}`,
      properties: i % 5 === 1 ? { level: 2 } : {},
      content: [{ kind: 'text', text: `WASM bench block ${i} — مرحبا`, marks: [] }],
    });
  }
  return JSON.stringify({
    schemaVersion: 1,
    documentId: '00000000000000000000000000000001',
    metadata: {},
    deletedBlockIds: [],
    blocks,
  });
}

function percentile(sorted, p) {
  const idx = Math.min(sorted.length - 1, Math.round((sorted.length - 1) * p));
  return sorted[idx];
}

const sharedCarrier = await instantiateRavzWasm({ wasmBytes: WASM_BYTES });

async function runScale(scale, iters = 150) {
  const docJson = makeDocJson(scale);
  const tOpen0 = performance.now();
  const ed = await createEditor({
    seed: '999',
    offsetUnit: 'utf16',
    documentJson: docJson,
    carrier: sharedCarrier,
  });
  const openMs = performance.now() - tOpen0;

  try {
    const roots = ed.store.getSnapshot().renderTree.root;
    const targetId = String(roots[Math.floor(roots.length / 2)].id);
    let unaffectedModeHits = 0;
    const unsubMode = ed.store.subscribeSelector(
      'mode',
      (s) => s.mode,
      () => {
        unaffectedModeHits += 1;
      },
    );

    ed.callBatch([
      {
        kind: 'set_selection',
        payload: {
          selection: {
            kind: 'collapsed',
            position: { blockId: targetId, offset: { unit: 'utf16', value: 0 } },
          },
        },
      },
    ]);

    sharedCarrier.resetCrossingCount();
    const samplesMs = [];
    for (let i = 0; i < iters; i += 1) {
      const t0 = performance.now();
      ed.dispatchIntent(intents.insertText('k'));
      samplesMs.push(performance.now() - t0);
    }
    const crossingsPerKeystroke = sharedCarrier.crossingCount() / iters;
    assert.equal(crossingsPerKeystroke, 1, `Expected exactly 1 WASM crossing per keystroke, got ${crossingsPerKeystroke}`);
    assert.equal(unaffectedModeHits, 0, `PERF-003 failed at scale=${scale}: ${unaffectedModeHits} unaffected selector hits`);

    const tSplit = performance.now();
    ed.dispatch(commands.splitBlock());
    const splitMs = performance.now() - tSplit;
    assert.equal(ed.store.getSnapshot().renderTree.root.length, scale + 1);

    const tUndo = performance.now();
    ed.dispatch(commands.undo());
    const undoMs = performance.now() - tUndo;

    const tRedo = performance.now();
    ed.dispatch(commands.redo());
    const redoMs = performance.now() - tRedo;

    const tExport = performance.now();
    ed.exportDocument();
    const exportMs = performance.now() - tExport;

    unsubMode();
    samplesMs.sort((a, b) => a - b);

    return {
      scale,
      openMs,
      p50Ms: percentile(samplesMs, 0.5),
      p95Ms: percentile(samplesMs, 0.95),
      splitMs,
      undoMs,
      redoMs,
      exportMs,
      wasmBytes: sharedCarrier.memoryBytes(),
    };
  } finally {
    ed.dispose();
  }
}

console.log('| Blocks | Load (ms) | InsertText p50 (ms) | p95 (ms) | Split (ms) | Undo (ms) | Redo (ms) | Export (ms) | WASM Heap (MiB) |');
console.log('| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
for (const scale of [100, 1000, 5000, 10000]) {
  const res = await runScale(scale, scale >= 5000 ? 80 : 150);
  console.log(
    `| ${res.scale} | ${res.openMs.toFixed(2)} | ${res.p50Ms.toFixed(4)} | ${res.p95Ms.toFixed(4)} | ${res.splitMs.toFixed(4)} | ${res.undoMs.toFixed(4)} | ${res.redoMs.toFixed(4)} | ${res.exportMs.toFixed(2)} | ${(res.wasmBytes / (1024 * 1024)).toFixed(2)} |`,
  );
  if (res.p95Ms >= 10.0) {
    throw new Error(`WASM InsertText p95 budget exceeded at scale=${scale}: ${res.p95Ms} ms`);
  }
}
