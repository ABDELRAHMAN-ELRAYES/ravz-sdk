import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

import { createEditor } from '../../../../packages/react-native/src/public/createEditor.ts';
import { getInternalEditorAccess } from '../../../../packages/react-native/src/public/internalAccess.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../../..');
const require = createRequire(import.meta.url);
const nativeHost = require(path.join(ROOT, 'target/host-napi/ravz_napi.node'));

function makeDocJson(count) {
  const blocks = [];
  for (let i = 1; i <= count; i++) {
    blocks.push({
      id: i.toString(16).padStart(32, '0'),
      type: i % 5 === 1 ? 'core.heading' : 'core.paragraph',
      parentId: null,
      position: `m${i.toString(36).padStart(4, '0')}`,
      properties: i % 5 === 1 ? { level: 2 } : {},
      content: [{ kind: 'text', text: `Bench block ${i} — مرحبا`, marks: [] }],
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

function runScale(scale, iters = 150) {
  const ed = createEditor({
    seed: 999,
    initialDocumentJson: makeDocJson(scale),
    nativeHost,
  });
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

    // Measure SplitBlockAtSelection + Undo + Redo on store (verifying ADR-P07 parentPatches parity at scale >= 500)
    const tSplit = performance.now();
    const csSplit = ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
    const splitMs = performance.now() - tSplit;
    assert.equal(store.getRootIds().length, scale + 1, `split root count parity at ${scale}`);
    assert.equal(csSplit.insertedBlocks.length, 1);

    const tUndo = performance.now();
    ed.undo();
    const undoMs = performance.now() - tUndo;
    assert.equal(store.getRootIds().length, scale, `undo root count parity at ${scale}`);

    const tRedo = performance.now();
    ed.redo();
    const redoMs = performance.now() - tRedo;
    assert.equal(store.getRootIds().length, scale + 1, `redo root count parity at ${scale}`);

    for (const u of unsubs) u();
    samplesMs.sort((a, b) => a - b);

    return {
      scale,
      p50Ms: percentile(samplesMs, 0.50),
      p95Ms: percentile(samplesMs, 0.95),
      p99Ms: percentile(samplesMs, 0.99),
      splitMs,
      undoMs,
      redoMs,
    };
  } finally {
    ed.destroy();
  }
}

console.log('| Blocks | InsertText p50 (ms) | p95 (ms) | p99 (ms) | Split (ms) | Undo (ms) | Redo (ms) |');
console.log('| ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
for (const scale of [100, 1000, 10000, 50000]) {
  const res = runScale(scale, scale >= 50000 ? 60 : 150);
  console.log(
    `| ${res.scale} | ${res.p50Ms.toFixed(4)} | ${res.p95Ms.toFixed(4)} | ${res.p99Ms.toFixed(4)} | ${res.splitMs.toFixed(4)} | ${res.undoMs.toFixed(4)} | ${res.redoMs.toFixed(4)} |`,
  );
  const structuralBudgetMs = scale <= 10000 ? 10.0 : 25.0;
  if (
    res.p95Ms >= 10.0 ||
    res.splitMs >= structuralBudgetMs ||
    res.undoMs >= structuralBudgetMs ||
    res.redoMs >= structuralBudgetMs
  ) {
    throw new Error(
      `PERF-001 host JS+FFI+Store budget exceeded at scale=${scale}: p95=${res.p95Ms}, split=${res.splitMs}, undo=${res.undoMs}, redo=${res.redoMs}`,
    );
  }
}
