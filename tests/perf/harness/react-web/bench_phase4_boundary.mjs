import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

import {
  CONTRACT_BUILD_HASH,
  PROTOCOL_VERSION,
  commands,
  createEditor,
  intents,
  negotiate,
} from '../../../../packages/core/src/index.ts';
import { instantiateRavzWasm } from '../../../../packages/wasm/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../../..');

function computeStats(samplesMs) {
  const sorted = [...samplesMs].sort((a, b) => a - b);
  const pick = (q) => {
    const idx = Math.min(sorted.length - 1, Math.floor(q * sorted.length));
    return Number(sorted[idx].toFixed(5));
  };
  return {
    samples: sorted.length,
    min_ms: Number(sorted[0].toFixed(5)),
    p50_ms: pick(0.5),
    p95_ms: pick(0.95),
    p99_ms: pick(0.99),
    max_ms: Number(sorted[sorted.length - 1].toFixed(5)),
  };
}

function measureLoop(warmup, iterations, fn) {
  for (let i = 0; i < warmup; i++) fn(i);
  const out = [];
  for (let i = 0; i < iterations; i++) {
    const t0 = performance.now();
    fn(i);
    out.push(performance.now() - t0);
  }
  return computeStats(out);
}

function makeDocJson(blockCount) {
  const blocks = [];
  for (let i = 0; i < blockCount; i++) {
    const id = String(i + 1).padStart(32, '0');
    const p1 = String.fromCharCode(65 + Math.floor(i / 52));
    const p2 = String.fromCharCode(65 + (i % 26) + (i % 52 >= 26 ? 32 : 0));
    blocks.push({
      id,
      type: 'core.paragraph',
      parentId: null,
      position: `F${p1}${p2}`,
      properties: {},
      content: [{ kind: 'text', text: `Benchmark paragraph ${i} with sample rich text.`, marks: [] }],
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

// 1. Measure WASM + @ravz/core workloads W1'..W5' and E1..E4
const tCold0 = performance.now();
const coldCarrier = await instantiateRavzWasm();
await negotiate({ carrier: coldCarrier });
const coldInitMs = Number((performance.now() - tCold0).toFixed(4));

// W1': createEditor + initial epoch 1 snapshot (warm module)
const w1Samples = [];
for (let i = 0; i < 10; i++) {
  const e = await createEditor({ carrier: coldCarrier, seed: String(i + 1) });
  e.dispose();
}
for (let i = 0; i < 200; i++) {
  const t0 = performance.now();
  const e = await createEditor({ carrier: coldCarrier, seed: String(i + 100) });
  w1Samples.push(performance.now() - t0);
  e.dispose();
}
const w1Stats = computeStats(w1Samples);

// W2': 1-character typing batch through @ravz/core (1 crossing per keystroke)
const edW2 = await createEditor({ carrier: coldCarrier, seed: '2000' });
coldCarrier.resetCrossingCount();
const w2Stats = measureLoop(25, 200, () => {
  edW2.dispatchIntent(intents.insertText('a'));
});
const w2CrossingsPerKeystroke = (coldCarrier.crossingCount() - 25) / 200;
edW2.dispose();

// W3': 20-request atomic group batch in 1 crossing
const edW3 = await createEditor({ carrier: coldCarrier, seed: '3000' });
edW3.dispatchIntent(intents.insertText('Hello World Formatting Batch Target'));
const b3Id = String(edW3.store.getSnapshot().renderTree.root[0].id);
const group20 = Array.from({ length: 10 }, (_, idx) => [
  {
    kind: 'set_selection',
    payload: {
      selection: {
        kind: 'range',
        anchor: { blockId: b3Id, offset: { unit: 'utf16', value: idx } },
        focus: { blockId: b3Id, offset: { unit: 'utf16', value: idx + 4 } },
      },
    },
  },
  { kind: 'command', payload: commands.toggleMark('bold') },
]).flat();
coldCarrier.resetCrossingCount();
const w3Stats = measureLoop(20, 200, () => {
  edW3.transaction(group20);
});
const w3CrossingsPerBatch = (coldCarrier.crossingCount() - 20) / 200;
edW3.dispose();

// W4': 1,000-block loadDocument + exportDocument
const doc1k = makeDocJson(1000);
const edW4 = await createEditor({ carrier: coldCarrier, seed: '4000' });
const w4LoadStats = measureLoop(5, 50, () => {
  edW4.loadDocument(doc1k, 'strict');
});
const w4ExportStats = measureLoop(5, 50, () => {
  edW4.exportDocument(true);
});
edW4.dispose();

// W5': Selection-only update with 50 slice-aware subscribers (25 selection + 25 document)
const edW5 = await createEditor({ carrier: coldCarrier, seed: '5000' });
edW5.dispatchIntent(intents.insertText('Selection fanout target paragraph'));
const b5Id = String(edW5.store.getSnapshot().renderTree.root[0].id);
let docEvalDuringSel = 0;
const unsubs = [];
for (let i = 0; i < 25; i++) {
  unsubs.push(edW5.store.subscribeSelector('selection', (s) => s.selection, () => { }));
  unsubs.push(
    edW5.store.subscribeSelector(
      'document',
      (s) => {
        docEvalDuringSel++;
        return s.renderTree;
      },
      () => { },
    ),
  );
}
docEvalDuringSel = 0;
const w5Stats = measureLoop(20, 200, (iter) => {
  edW5.callBatch([
    {
      kind: 'set_selection',
      payload: {
        selection: {
          kind: 'collapsed',
          position: { blockId: b5Id, offset: { unit: 'utf16', value: iter % 15 } },
        },
      },
    },
  ]);
});
for (const u of unsubs) u();
edW5.dispose();

// E1: Minimal no-op query_capabilities crossing cost
const edE1 = await createEditor({ carrier: coldCarrier, seed: '6000' });
const e1Stats = measureLoop(50, 500, () => {
  edE1.callBatch([{ kind: 'query_capabilities' }]);
});
edE1.dispose();

// E2: Synchronous host geometry callback round-trip (move_caret_layout)
let activeEpoch = '1';
let activeBid = '1';
const edE2 = await createEditor({
  carrier: coldCarrier,
  seed: '7000',
  services: {
    onGeometry(q) {
      return { epoch: q.epoch, targetBlockId: q.blockId, targetUtf8Offset: 0 };
    },
  },
});
edE2.dispatchIntent(intents.insertText('Line 1\nLine 2'));
activeEpoch = edE2.store.getSnapshot().epoch;
activeBid = String(edE2.store.getSnapshot().renderTree.root[0].id);
void activeEpoch;
void activeBid;
const e2Stats = measureLoop(20, 200, () => {
  edE2.moveCaretLayout('down');
});
edE2.dispose();

// E3: Raw carrier drain overhead after 50 edits
const crE3 = JSON.parse(
  coldCarrier.create(JSON.stringify({ protocol: PROTOCOL_VERSION, seed: '8000' }), {
    hasGeometry: false,
    hasNotify: false,
    hasEntropy: false,
  }).json,
).handle;
const e3Stats = measureLoop(5, 50, (iter) => {
  for (let k = 0; k < 20; k++) {
    coldCarrier.call(
      crE3,
      JSON.stringify({
        protocol: PROTOCOL_VERSION,
        batchId: `e3-${iter}-${k}`,
        onError: 'stop',
        requests: [{ kind: 'intent', payload: { intentKind: 'insert_text', text: 'x' } }],
      }),
    );
  }
  coldCarrier.drain(crE3);
});
coldCarrier.dispose(crE3);

// E4: 10,000 create + dispose linear memory delta
let memWarm = 0;
for (let i = 1; i <= 10_000; i++) {
  const h = JSON.parse(
    coldCarrier.create(JSON.stringify({ protocol: PROTOCOL_VERSION, seed: String(i) }), {
      hasGeometry: false,
      hasNotify: false,
      hasEntropy: false,
    }).json,
  ).handle;
  coldCarrier.dispose(h);
  if (i === 100) memWarm = coldCarrier.memoryBytes();
}
const memAfter10k = coldCarrier.memoryBytes();

// 2. Measure Native C-ABI (`libravz_uniffi.so`) E1 + W2' + W3' on the same machine for direct parity!
const cppBenchSrc = `
#include "${path.join(ROOT, 'bindings/uniffi/include/ravz_uniffi.h')}"
#include <algorithm>
#include <chrono>
#include <cstring>
#include <iostream>
#include <string>
#include <vector>

static RavzRustBuffer to_b(const std::string& s) {
  RavzRustCallStatus st{};
  return ravz_uniffi_rustbuffer_from_bytes(reinterpret_cast<const uint8_t*>(s.data()), s.size(), &st);
}
static std::string take_b(RavzRustBuffer b) {
  std::string o(reinterpret_cast<const char*>(b.data), b.len);
  RavzRustCallStatus st{};
  ravz_uniffi_rustbuffer_free(b, &st);
  return o;
}
static void print_stats(const char* name, std::vector<double>& v) {
  std::sort(v.begin(), v.end());
  auto pick = [&](double q) { return v[std::min(v.size() - 1, static_cast<size_t>(q * v.size()))]; };
  std::cout << "\\"" << name << "\\":{\\"samples\\":" << v.size()
            << ",\\"min_ms\\":" << v.front()
            << ",\\"p50_ms\\":" << pick(0.50)
            << ",\\"p95_ms\\":" << pick(0.95)
            << ",\\"p99_ms\\":" << pick(0.99)
            << ",\\"max_ms\\":" << v.back() << "}";
}
int main() {
  using clk = std::chrono::steady_clock;
  RavzRustCallStatus st{};
  std::string created = take_b(ravz_uniffi_create(to_b("{\\"protocol\\":\\"1.0\\",\\"seed\\":\\"91\\"}"), nullptr, &st));
  auto pos = created.find("\\"handle\\":\\"") + 10;
  uint64_t h = std::stoull(created.substr(pos, created.find('"', pos) - pos));

  std::vector<double> e1, w2;
  for (int i = 0; i < 550; ++i) {
    std::string b = "{\\"protocol\\":\\"1.0\\",\\"batchId\\":\\"ne1-" + std::to_string(i) + "\\",\\"onError\\":\\"stop\\",\\"requests\\":[{\\"kind\\":\\"query_capabilities\\",\\"payload\\":{}}]}";
    auto t0 = clk::now();
    RavzRustBuffer out = ravz_uniffi_call(h, to_b(b), &st);
    take_b(out);
    double ms = std::chrono::duration<double, std::milli>(clk::now() - t0).count();
    if (i >= 50) e1.push_back(ms);
  }
  for (int i = 0; i < 225; ++i) {
    std::string b = "{\\"protocol\\":\\"1.0\\",\\"batchId\\":\\"nw2-" + std::to_string(i) + "\\",\\"onError\\":\\"stop\\",\\"requests\\":[{\\"kind\\":\\"intent\\",\\"payload\\":{\\"intentKind\\":\\"insert_text\\",\\"text\\":\\"a\\"}}]}";
    auto t0 = clk::now();
    RavzRustBuffer out = ravz_uniffi_call(h, to_b(b), &st);
    take_b(out);
    double ms = std::chrono::duration<double, std::milli>(clk::now() - t0).count();
    if (i >= 25) w2.push_back(ms);
  }
  ravz_uniffi_dispose(h, &st);
  std::cout << "{";
  print_stats("native_cabi_E1_noop_call", e1);
  std::cout << ",";
  print_stats("native_cabi_W2_typing_1char", w2);
  std::cout << "}\\n";
  return 0;
}
`;

const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'ravz-p4-bench-'));
let nativeMetrics = {};
try {
  const srcPath = path.join(tmpDir, 'bench.cpp');
  const binPath = path.join(tmpDir, 'bench');
  fs.writeFileSync(srcPath, cppBenchSrc, 'utf8');
  execFileSync(
    'g++',
    [
      '-std=c++17',
      '-O2',
      srcPath,
      '-L',
      path.join(ROOT, 'dist/native-linux'),
      '-lravz_uniffi',
      `-Wl,-rpath,${path.join(ROOT, 'dist/native-linux')}`,
      '-o',
      binPath,
    ],
    { stdio: 'pipe' },
  );
  nativeMetrics = JSON.parse(execFileSync(binPath, [], { encoding: 'utf8' }));
} finally {
  fs.rmSync(tmpDir, { recursive: true, force: true });
}

const sizeReport = JSON.parse(fs.readFileSync(path.join(ROOT, 'dist/size-report.json'), 'utf8'));
const rustcVersion = execFileSync('rustc', ['--version'], { encoding: 'utf8' }).trim();

const report = {
  recordedAt: new Date().toISOString(),
  status:
    'MEASURED — Linux x86_64 host release baseline for WASM (@ravz/core) and Native C-ABI (libravz_uniffi.so). iOS Simulator/device and Android NDK/device hardware budgets remain UNBASELINED in this environment (§19.3, §21.4).',
  environment: {
    platform: `${process.platform}-${process.arch}`,
    cpu: os.cpus()[0]?.model ?? 'unknown',
    cores: os.cpus().length,
    nodeVersion: process.version,
    rustcVersion,
    contractBuildHash: CONTRACT_BUILD_HASH,
  },
  sizes: sizeReport.summary,
  invariantsVerified: {
    w2CrossingsPerKeystroke,
    w3CrossingsPer20OpGroup: w3CrossingsPerBatch,
    w5DocumentSelectorEvaluationsDuring200SelectionMoves: docEvalDuringSel,
    e4WasmLinearMemoryBytesWarmup: memWarm,
    e4WasmLinearMemoryBytesAfter10kDispose: memAfter10k,
    e4WasmLinearMemoryDeltaBytes: memAfter10k - memWarm,
  },
  workloads: {
    W1_prime_create_editor_warm_wasm: { ...w1Stats, coldModuleCompileAndNegotiateMs: coldInitMs, provisionalBudgetP95Ms: 5.0 },
    W2_prime_typing_1char_wasm_core: { ...w2Stats, provisionalBudgetP95Ms: 2.0 },
    W3_prime_group_20ops_wasm_core: { ...w3Stats, provisionalBudgetP95Ms: 5.0 },
    W4_prime_load_1000_blocks_wasm_core: { ...w4LoadStats, provisionalBudgetP95Ms: 50.0 },
    W4_prime_export_1000_blocks_wasm_core: { ...w4ExportStats, provisionalBudgetP95Ms: 50.0 },
    W5_prime_selection_fanout_50_subs_wasm_core: { ...w5Stats, provisionalBudgetP95Ms: 1.0 },
    E1_noop_query_capabilities_wasm_core: { ...e1Stats, provisionalBudgetP95Ms: 0.5 },
    E2_host_geometry_callback_roundtrip_wasm_core: { ...e2Stats, provisionalBudgetP95Ms: 1.0 },
    E3_burst_20_edits_plus_drain_wasm: { ...e3Stats, provisionalBudgetP95Ms: 10.0 },
    ...nativeMetrics,
  },
};

if (process.argv.includes('--write-baseline')) {
  const outPath = path.join(ROOT, 'tests/perf/baselines/phase4-boundary-baseline.json');
  fs.writeFileSync(outPath, JSON.stringify(report, null, 2) + '\n', 'utf8');
  console.log(`[bench-phase4] Wrote ${outPath}`);
} else {
  console.log(JSON.stringify(report, null, 2));
}
