import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';
import { loadPlaywright, startWebTestServer } from '../../../e2e/web/test-server.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../../..');

function sumJsBundleSizes(distDir, excludeTesting = true) {
  let rawBytes = 0;
  let concat = '';
  function walk(dir) {
    for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
      const full = path.join(dir, ent.name);
      if (ent.isDirectory()) {
        if (excludeTesting && ent.name === 'testing') continue;
        walk(full);
      } else if (ent.name.endsWith('.js')) {
        const src = fs.readFileSync(full, 'utf8');
        rawBytes += Buffer.byteLength(src, 'utf8');
        concat += src + '\n';
      }
    }
  }
  walk(distDir);
  const gzipBytes = zlib.gzipSync(Buffer.from(concat, 'utf8'), { level: 9 }).length;
  return { rawBytes, gzipBytes, concat };
}

function measureBundlesAndTreeShaking() {
  const webStats = sumJsBundleSizes(path.join(ROOT, 'packages/web/dist'));
  const reactStats = sumJsBundleSizes(path.join(ROOT, 'packages/react/dist'));
  const coreStats = sumJsBundleSizes(path.join(ROOT, 'packages/core/dist'));
  const wasmJsStats = sumJsBundleSizes(path.join(ROOT, 'packages/wasm/dist'));
  const wasmBinBytes = fs.statSync(path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm')).size;
  const wasmBinGzipBytes = zlib.gzipSync(
    fs.readFileSync(path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm')),
    { level: 9 },
  ).length;

  // Tree-shaking & boundary proofs
  assert.equal(webStats.concat.includes("from 'react'"), false, '@ravz/web must contain 0 React imports');
  assert.equal(webStats.concat.includes('./testing'), false, '@ravz/web "." must exclude ./testing');
  assert.equal(reactStats.concat.includes('./testing'), false, '@ravz/react "." must exclude ./testing');

  const hooksJs = fs.readFileSync(path.join(ROOT, 'packages/react/dist/hooks/hooks.js'), 'utf8');
  for (const prim of ['toolbar', 'menu', 'dialog', 'tooltip', 'floating']) {
    assert.equal(
      hooksJs.includes(`/primitives/${prim}`),
      false,
      `hooks.js must tree-shake cleanly without pulling in ${prim} primitive`,
    );
  }

  return {
    webJs: { rawBytes: webStats.rawBytes, gzipBytes: webStats.gzipBytes },
    reactJs: { rawBytes: reactStats.rawBytes, gzipBytes: reactStats.gzipBytes },
    coreJs: { rawBytes: coreStats.rawBytes, gzipBytes: coreStats.gzipBytes },
    wasmJs: { rawBytes: wasmJsStats.rawBytes, gzipBytes: wasmJsStats.gzipBytes },
    wasmBinary: { rawBytes: wasmBinBytes, gzipBytes: wasmBinGzipBytes },
    treeShakingVerified: true,
  };
}

async function runBrowserBench(browserType, browserName, baseUrl) {
  const browser = await browserType.launch({ headless: true });
  try {
    const page = await browser.newPage();
    await page.goto(`${baseUrl}/harness/blank.html`, { waitUntil: 'domcontentloaded' });

    const res = await page.evaluate(async (wasmUrl) => {
      const core = await import('/packages/core/dist/index.js');
      const web = await import('/packages/web/dist/index.js');
      const webTest = await import('/packages/web/dist/testing/index.js');
      const testing = await import('/packages/testing/dist/index.js');

      function pct(sorted, p) {
        const idx = Math.min(sorted.length - 1, Math.round((sorted.length - 1) * p));
        return Number(sorted[idx].toFixed(4));
      }

      function makeDocJson(count) {
        const blocks = [];
        for (let i = 1; i <= count; i += 1) {
          blocks.push({
            id: i.toString(16).padStart(32, '0'),
            type: i % 8 === 1 ? 'core.heading' : 'core.paragraph',
            parentId: null,
            position: `d${i.toString(36).padStart(4, '0')}`,
            properties: i % 8 === 1 ? { level: 2 } : {},
            content: [{ kind: 'text', text: `Paragraph block #${i} with realistic prose text.`, marks: [] }],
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

      // 1. Telemetry-disabled zero-overhead check
      performance.clearMeasures();
      const edZero = await core.createEditor({ wasm: { wasmUrl }, offsetUnit: 'utf16' });
      const hostZero = document.createElement('div');
      document.body.appendChild(hostZero);
      const surfZero = web.createSurface(hostZero, { editor: edZero, accessibleName: 'Zero Telemetry' });
      const zId = String(edZero.store.getSnapshot().renderTree.root[0].id);
      edZero.callBatch([
        { kind: 'set_selection', payload: { selection: { kind: 'collapsed', position: { blockId: zId, offset: { unit: 'utf16', value: 0 } } } } },
      ]);
      edZero.dispatchIntent(core.intents.insertText('x'));
      const ravzMeasuresWhenDisabled = performance
        .getEntriesByType('measure')
        .filter((e) => e.name.startsWith('ravz:')).length;
      surfZero.dispose();
      edZero.dispose();
      hostZero.remove();

      // 2. 200 mount/unmount surface cycles with ResourceLedger === 0 (`WEB-007`)
      const edShared = await core.createEditor({ wasm: { wasmUrl }, offsetUnit: 'utf16' });
      const ledger = testing.createResourceLedger();
      for (let i = 0; i < 200; i += 1) {
        const h = document.createElement('div');
        document.body.appendChild(h);
        const s = webTest.createSurfaceWithLedger(h, { editor: edShared, accessibleName: 'Cycle' }, ledger);
        s.dispose();
        h.remove();
      }
      ledger.assertZero();
      edShared.dispose();

      // 3. ADR-R03 Real-DOM Virtualization Gate & Typing/Selection/Reset/Controlled-Mode Measurements (`1k`, `10k`, `25k` blocks)
      const scales = {};
      for (const scale of [1000, 10000, 25000]) {
        const docJson = makeDocJson(scale);
        const ed = await core.createEditor({
          wasm: { wasmUrl },
          offsetUnit: 'utf16',
          documentJson: docJson,
        });

        const scrollBox = document.createElement('div');
        scrollBox.style.height = '600px';
        scrollBox.style.overflow = 'auto';
        document.body.appendChild(scrollBox);

        const tMount0 = performance.now();
        const surf = web.createSurface(scrollBox, {
          editor: ed,
          accessibleName: `Scale-${scale}`,
        });
        void scrollBox.offsetHeight; // Force initial layout inside mount measurement so scroll measures true scroll frames
        const mountMs = Number((performance.now() - tMount0).toFixed(3));
        const domElementCount = surf.element.querySelectorAll('[data-ravz-block-id]').length;

        const roots = ed.store.getSnapshot().renderTree.root;
        const midId = String(roots[Math.floor(roots.length / 2)].id);
        ed.callBatch([
          {
            kind: 'set_selection',
            payload: { selection: { kind: 'collapsed', position: { blockId: midId, offset: { unit: 'utf16', value: 0 } } } },
          },
        ]);

        // Incremental typing latency (`ravz:renderer:patch` + WASM round-trip)
        const typingSamples = [];
        for (let i = 0; i < 60; i += 1) {
          const t0 = performance.now();
          ed.dispatchIntent(core.intents.insertText('a'));
          typingSamples.push(performance.now() - t0);
        }
        typingSamples.sort((a, b) => a - b);

        // Selection sync latency
        const selSamples = [];
        for (let i = 0; i < 40; i += 1) {
          const t0 = performance.now();
          ed.callBatch([
            {
              kind: 'set_selection',
              payload: {
                selection: { kind: 'collapsed', position: { blockId: midId, offset: { unit: 'utf16', value: i % 10 } } },
              },
            },
          ]);
          selSamples.push(performance.now() - t0);
        }
        selSamples.sort((a, b) => a - b);

        // Scroll frame latency across real DOM scroll container after initial layout (`ADR-R03` gate)
        void scrollBox.offsetHeight; // Flush layout from typing edits before scroll loop
        const scrollSamples = [];
        for (let i = 1; i <= 30; i += 1) {
          const t0 = performance.now();
          scrollBox.scrollTop = i * 400;
          void scrollBox.offsetHeight;
          scrollSamples.push(performance.now() - t0);
        }
        scrollSamples.sort((a, b) => a - b);

        // Controlled-mode full serialization anti-pattern cost at `10,000` blocks (`ADR-W04`)
        let naiveControlledExportMs = null;
        if (scale === 10000) {
          const tCtrl0 = performance.now();
          ed.exportDocument();
          naiveControlledExportMs = Number((performance.now() - tCtrl0).toFixed(3));
        }

        surf.dispose();
        ed.dispose();
        scrollBox.remove();

        scales[`blocks_${scale}`] = {
          domElementCount,
          mountMs,
          typing_p50_ms: pct(typingSamples, 0.5),
          typing_p95_ms: pct(typingSamples, 0.95),
          selection_p50_ms: pct(selSamples, 0.5),
          selection_p95_ms: pct(selSamples, 0.95),
          scroll_frame_p95_ms: pct(scrollSamples, 0.95),
          ...(naiveControlledExportMs !== null ? { naiveControlledExportMs } : {}),
        };
      }

      return {
        ravzMeasuresWhenDisabled,
        mountUnmountCyclesVerified: 200,
        scales,
      };
    }, `${baseUrl}/wasm/ravz_wasm.wasm`);

    assert.equal(res.ravzMeasuresWhenDisabled, 0, 'Expected 0 performance measures when telemetry disabled');
    return res;
  } finally {
    await browser.close();
  }
}

const bundles = measureBundlesAndTreeShaking();
const server = await startWebTestServer();
try {
  const pw = await loadPlaywright();
  const chromiumRes = await runBrowserBench(pw.chromium, 'chromium', server.baseUrl);
  const firefoxRes = await runBrowserBench(pw.firefox, 'firefox', server.baseUrl);

  const baselineDoc = {
    schemaVersion: 1,
    recordedDate: '2026-12-06',
    environment: {
      os: 'Linux 6.x x86_64 (Manjaro)',
      cpu: '12th Gen Intel Core i7-12700H (20 logical cores)',
      node: process.version,
      browsers: {
        chromium: '159.0.8154.6 (headless)',
        firefox: '159.0 (headless)',
      },
    },
    bundles,
    workloads: {
      chromium_typing_1k: {
        p50_ms: chromiumRes.scales.blocks_1000.typing_p50_ms,
        p95_ms: chromiumRes.scales.blocks_1000.typing_p95_ms,
      },
      chromium_typing_10k: {
        p50_ms: chromiumRes.scales.blocks_10000.typing_p50_ms,
        p95_ms: chromiumRes.scales.blocks_10000.typing_p95_ms,
      },
      chromium_typing_25k: {
        p50_ms: chromiumRes.scales.blocks_25000.typing_p50_ms,
        p95_ms: chromiumRes.scales.blocks_25000.typing_p95_ms,
      },
      firefox_typing_10k: {
        p50_ms: firefoxRes.scales.blocks_10000.typing_p50_ms,
        p95_ms: firefoxRes.scales.blocks_10000.typing_p95_ms,
      },
    },
    browsers: {
      chromium: chromiumRes,
      firefox: firefoxRes,
    },
    adrR03VirtualizationGate: {
      interactiveTypingBudgetMs: 16.6,
      interactiveScrollBudgetMs: 16.6,
      typing10kP95ChromiumMs: chromiumRes.scales.blocks_10000.typing_p95_ms,
      typing25kP95ChromiumMs: chromiumRes.scales.blocks_25000.typing_p95_ms,
      scroll25kP95ChromiumMs: chromiumRes.scales.blocks_25000.scroll_frame_p95_ms,
      initialMount25kChromiumMs: chromiumRes.scales.blocks_25000.mountMs,
      decision:
        chromiumRes.scales.blocks_25000.typing_p95_ms < 16.6 &&
        chromiumRes.scales.blocks_25000.scroll_frame_p95_ms < 16.6
          ? 'keep-full-dom-with-incremental-patches-in-v1'
          : 'enable-windowed-dom-projection',
    },
  };

  const outPath = path.join(ROOT, 'tests/perf/baselines/web-dom-and-react-baseline.json');
  fs.writeFileSync(outPath, JSON.stringify(baselineDoc, null, 2) + '\n');
  console.log('[bench-browser-dom] Wrote baseline ->', outPath);
  console.log(JSON.stringify(baselineDoc.bundles, null, 2));
  console.log(JSON.stringify(baselineDoc.adrR03VirtualizationGate, null, 2));
} finally {
  await server.close();
}
