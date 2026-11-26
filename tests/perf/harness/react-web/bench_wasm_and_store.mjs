import assert from 'node:assert/strict';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

import { createEditor } from '../../../../packages/react/src/public/createEditor.ts';
import { getInternalEditorAccess } from '../../../../packages/react/src/public/internalAccess.ts';
import { initRavzWasm, getRavzWasmMemoryBytes } from '../../../../packages/react/src/wasm/WasmBridge.ts';

function makeDocJson(count) {
  const blocks = [];
  for (let i = 1; i <= count; i++) {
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

await initRavzWasm();

function runScale(scale, iters = 150) {
  const tOpen0 = performance.now();
  const ed = createEditor({
    seed: 999,
    initialDocumentJson: makeDocJson(scale),
  });
  const openMs = performance.now() - tOpen0;

  try {
    const store = getInternalEditorAccess(ed).store;
    const roots = store.getRootIds();
    const targetId = roots[Math.floor(roots.length / 2)];
    let unaffectedHits = 0;
    const unsubs = roots.map((id) =>
      store.subscribeBlock(id, () => {
        if (id !== targetId) unaffectedHits += 1;
      }),
    );

    ed.setSelection({ kind: 'collapsed', blockId: targetId, offsetUtf16: 0 });
    const samplesMs = [];
    for (let i = 0; i < iters; i++) {
      const t0 = performance.now();
      ed.dispatchIntent({ type: 'InsertText', text: 'k' });
      samplesMs.push(performance.now() - t0);
    }
    assert.equal(unaffectedHits, 0, `PERF-003 failed at scale=${scale}: ${unaffectedHits} unaffected hits`);

    const tSplit = performance.now();
    ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
    const splitMs = performance.now() - tSplit;
    assert.equal(store.getRootIds().length, scale + 1);

    const tUndo = performance.now();
    ed.undo();
    const undoMs = performance.now() - tUndo;

    const tRedo = performance.now();
    ed.redo();
    const redoMs = performance.now() - tRedo;

    const tExport = performance.now();
    ed.exportSerialized();
    const exportMs = performance.now() - tExport;

    for (const u of unsubs) u();
    samplesMs.sort((a, b) => a - b);

    return {
      scale,
      openMs,
      p50Ms: percentile(samplesMs, 0.50),
      p95Ms: percentile(samplesMs, 0.95),
      splitMs,
      undoMs,
      redoMs,
      exportMs,
      wasmBytes: getRavzWasmMemoryBytes(),
    };
  } finally {
    ed.destroy();
  }
}

console.log('| Blocks | Load (ms) | InsertText p50 (ms) | p95 (ms) | Split (ms) | Undo (ms) | Redo (ms) | Export (ms) | WASM Heap (MiB) |');
console.log('| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
for (const scale of [100, 1000, 5000, 10000]) {
  const res = runScale(scale, scale >= 5000 ? 80 : 150);
  console.log(
    `| ${res.scale} | ${res.openMs.toFixed(2)} | ${res.p50Ms.toFixed(4)} | ${res.p95Ms.toFixed(4)} | ${res.splitMs.toFixed(4)} | ${res.undoMs.toFixed(4)} | ${res.redoMs.toFixed(4)} | ${res.exportMs.toFixed(2)} | ${(res.wasmBytes / (1024 * 1024)).toFixed(2)} |`,
  );
  if (res.p95Ms >= 10.0) {
    throw new Error(`WASM InsertText p95 budget exceeded at scale=${scale}: ${res.p95Ms} ms`);
  }
}
