import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';

import { createEditor } from '../../packages/react/src/public/createEditor.ts';
import { RavzSdkError } from '../../packages/react/src/types/wire.ts';
import { getRavzWasmMemoryBytes, initRavzWasm } from '../../packages/react/src/wasm/WasmBridge.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');
const WASM_PATH = path.join(ROOT, 'packages/react/wasm/ravz_ffi.wasm');
const BASELINE_OUT = path.join(ROOT, 'tests/perf/baselines/phase0-wasm-baseline.json');

function summarize(samplesMs) {
  const sorted = [...samplesMs].sort((a, b) => a - b);
  const n = sorted.length;
  const pick = (pct) => sorted[Math.min(n - 1, Math.floor((n - 1) * pct / 100))];
  const round = (v) => Math.round(v * 1000) / 1000;
  return {
    samples: n,
    min_ms: round(sorted[0]),
    p50_ms: round(pick(50)),
    p95_ms: round(pick(95)),
    p99_ms: round(pick(99)),
    max_ms: round(sorted[n - 1]),
  };
}

function measureOp(warmup, iters, fn) {
  for (let i = 0; i < warmup; i++) fn(i);
  const samples = [];
  for (let i = 0; i < iters; i++) {
    const t0 = performance.now();
    fn(i + warmup);
    samples.push(performance.now() - t0);
  }
  return summarize(samples);
}

// 1. Binary size (raw, gzip, brotli) + zero host imports check
const wasmBytes = fs.readFileSync(WASM_PATH);
const gzipBytes = zlib.gzipSync(wasmBytes, { level: 9 }).length;
const brotliBytes = zlib.brotliCompressSync(wasmBytes, {
  params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 },
}).length;

const tCompile0 = performance.now();
const compiledMod = new WebAssembly.Module(wasmBytes);
const compileMs = performance.now() - tCompile0;
assert.deepEqual(WebAssembly.Module.imports(compiledMod), [], 'WASM must have 0 host imports');

const tInit0 = performance.now();
await initRavzWasm();
const initMs = performance.now() - tInit0;

const tFirst0 = performance.now();
const probe = createEditor({ seed: 1 });
const firstCallMs = performance.now() - tFirst0;
probe.destroy();

// 2. Walking skeleton execution over real WASM boundary + parity check vs Rust-native toy runner
const rustRaw = execFileSync(
  'cargo',
  ['run', '--manifest-path', path.join(ROOT, 'spikes/toy-engine/Cargo.toml'), '--quiet'],
  { encoding: 'utf8' },
);
const rustReport = JSON.parse(rustRaw.trim());
assert.equal(rustReport.passed, 4);
assert.equal(rustReport.failed, 0);

function runWasmSkeleton() {
  const results = [];
  // skeleton-batch-001
  {
    const ed = createEditor({ seed: 11 });
    try {
      const b1 = ed.getRootIds()[0];
      ed.dispatchIntent({ type: 'InsertText', text: 'Hello' });
      ed.dispatchIntent({ type: 'InsertText', text: ' World' });
      ed.setSelection({
        kind: 'textRange',
        anchor: { blockId: b1, offsetUtf16: 0 },
        focus: { blockId: b1, offsetUtf16: 5 },
      });
      ed.dispatchCommand({ type: 'ToggleMark', mark: 'bold' });
      ed.setSelection({ kind: 'collapsed', blockId: b1, offsetUtf16: 6 });
      ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
      const roots = ed.getRootIds();
      assert.equal(roots.length, 2);
      assert.equal(ed.getBlock(roots[0]).plainText, 'Hello ');
      assert.equal(ed.getBlock(roots[1]).plainText, 'World');
      results.push({ id: 'skeleton-batch-001', status: 'pass' });
    } finally {
      ed.destroy();
    }
  }
  // skeleton-error-001 (invalid UTF-16 offset error across boundary)
  {
    const ed = createEditor({ seed: 12 });
    try {
      const b1 = ed.getRootIds()[0];
      ed.dispatchIntent({ type: 'InsertText', text: 'Hi' });
      assert.throws(
        () => ed.setSelection({ kind: 'collapsed', blockId: b1, offsetUtf16: 99 }),
        (err) => err instanceof RavzSdkError,
      );
      results.push({ id: 'skeleton-error-001', status: 'pass' });
    } finally {
      ed.destroy();
    }
  }
  // skeleton-unicode-001 (combining mark, Arabic BiDi, ZWJ emoji, flag, non-BMP musical symbol)
  {
    const ed = createEditor({ seed: 13 });
    try {
      const b1 = ed.getRootIds()[0];
      ed.dispatchIntent({ type: 'InsertText', text: 'e\u0301 مرحبا 👨‍👩‍👧‍👦 🇪🇬 𝄞' });
      ed.setSelection({ kind: 'collapsed', blockId: b1, offsetUtf16: 2 });
      ed.dispatchIntent({ type: 'InsertText', text: '!' });
      assert.equal(ed.getBlock(b1).plainText, 'e\u0301! مرحبا 👨‍👩‍👧‍👦 🇪🇬 𝄞');
      results.push({ id: 'skeleton-unicode-001', status: 'pass' });
    } finally {
      ed.destroy();
    }
  }
  // skeleton-large-001 (63,494-byte payload)
  {
    const ed = createEditor({ seed: 14 });
    try {
      const b1 = ed.getRootIds()[0];
      ed.dispatchIntent({ type: 'InsertText', text: 'START:' + 'ravz-boundary-check-0123456789|'.repeat(2048) });
      const blk = ed.getBlock(b1);
      assert.equal(blk.utf8Len, 63494);
      assert.ok(blk.plainText.startsWith('START:ravz-boundary-check-0123456789|'));
      results.push({ id: 'skeleton-large-001', status: 'pass' });
    } finally {
      ed.destroy();
    }
  }
  return results;
}

const wasmSkeletonResults = runWasmSkeleton();
assert.equal(wasmSkeletonResults.length, 4);

// 3. Workloads W1 (single char in 100 blocks), W3 (1,000-block snapshot), W4 (1-char patch in 1,000 blocks), W5 (~1MB payload)
function makeDocJson(n) {
  const blocks = [];
  for (let i = 1; i <= n; i++) {
    blocks.push({
      id: i.toString(16).padStart(32, '0'),
      type: 'core.paragraph',
      parentId: null,
      position: `z${i.toString(36).padStart(4, '0')}`,
      properties: {},
      content: [{ kind: 'text', text: `Block ${i} sample content`, marks: [] }],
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

const ed100 = createEditor({ seed: 100, initialDocumentJson: makeDocJson(100) });
const mid100 = ed100.getRootIds()[50];
ed100.setSelection({ kind: 'collapsed', blockId: mid100, offsetUtf16: 0 });
const w1 = measureOp(20, 200, () => {
  ed100.dispatchIntent({ type: 'InsertText', text: 'a' });
});
ed100.destroy();

const doc1000 = makeDocJson(1000);
const ed1000 = createEditor({ seed: 1000, initialDocumentJson: doc1000 });
const mid1000 = ed1000.getRootIds()[500];
ed1000.setSelection({ kind: 'collapsed', blockId: mid1000, offsetUtf16: 0 });
const w3Snapshot1000 = measureOp(5, 30, () => {
  ed1000.getSnapshot();
});
const w4Patch1000 = measureOp(20, 200, () => {
  ed1000.dispatchIntent({ type: 'InsertText', text: 'b' });
});
ed1000.destroy();

const oneMbAscii = 'a'.repeat(512 * 1024);
const w5 = measureOp(2, 10, () => {
  const e = createEditor({ seed: 500 });
  e.dispatchIntent({ type: 'InsertText', text: oneMbAscii });
  const exp = e.exportSerialized();
  assert.ok(exp.length >= oneMbAscii.length);
  e.destroy();
});

// 4. Memory soak across 200 create/dispose cycles
const memBefore = getRavzWasmMemoryBytes();
for (let i = 0; i < 200; i++) {
  const e = createEditor({ seed: 900 + i });
  e.dispatchIntent({ type: 'InsertText', text: 'cycle-check' });
  e.destroy();
}
const memAfter = getRavzWasmMemoryBytes();

const baseline = {
  recordedAt: new Date().toISOString(),
  environment: {
    platform: `${os.platform()}-${os.arch()}`,
    cpu: os.cpus()[0]?.model ?? 'unknown',
    nodeVersion: process.version,
    rustcVersion: execFileSync('rustc', ['--version'], { encoding: 'utf8' }).trim(),
    gitCommit: execFileSync('git', ['rev-parse', '--short', 'HEAD'], { encoding: 'utf8' }).trim(),
    buildProfile: 'release (opt-level=3, lto=true, codegen-units=1, pure-std wasm32-unknown-unknown)',
  },
  sizeBytes: {
    raw: wasmBytes.length,
    gzip: gzipBytes,
    brotli: brotliBytes,
    hostImports: 0,
  },
  coldStartMs: {
    compile: Math.round(compileMs * 1000) / 1000,
    init: Math.round(initMs * 1000) / 1000,
    firstEditorCreate: Math.round(firstCallMs * 1000) / 1000,
  },
  workloads: {
    W1_singleChar_100blocks: w1,
    W3_snapshot_1000blocks: w3Snapshot1000,
    W4_singleCharPatch_1000blocks: w4Patch1000,
    W5_512KiB_insertAndExport: w5,
  },
  wasmLinearMemoryBytes: {
    before200Cycles: memBefore,
    after200Cycles: memAfter,
  },
  skeletonParity: {
    rustNativePassed: rustReport.passed,
    wasmPassed: wasmSkeletonResults.length,
  },
};

fs.writeFileSync(BASELINE_OUT, JSON.stringify(baseline, null, 2) + '\n', 'utf8');
console.log('[spike-s1-wasm] OK — recorded baseline to tests/perf/baselines/phase0-wasm-baseline.json');
console.log(JSON.stringify(baseline, null, 2));
