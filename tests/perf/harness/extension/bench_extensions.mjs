import fs from 'node:fs';
import path from 'node:path';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

import {
  createEditor,
  defineExtension,
  intents,
} from '../../../../packages/core/src/index.ts';
import { instantiateRavzWasm } from '../../../../packages/wasm/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../../..');

function makeSyntheticExtensions(count) {
  const exts = [];
  for (let i = 0; i < count; i++) {
    const id = `bench.ext${String(i).padStart(3, '0')}`;
    exts.push(
      defineExtension({
        id,
        version: '1.0.0',
        ravzApi: '^1.0',
        capabilities: ['schema', 'commands', 'keymaps', 'input_rules', 'ui_items'],
        contributes: {
          blocks: [
            {
              kind: `${id}.box`,
              kindVersion: 1,
              textCapability: 'rich',
              convertibleBuiltins: ['core.paragraph'],
            },
          ],
          commands: [
            {
              id: `${id}.insert`,
              template: [{ op: 'insert_text', text: 'B' }],
            },
          ],
          keymaps: [
            {
              id: `${id}.km`,
              chord: `Mod+Alt+${String.fromCharCode(65 + (i % 26))}`,
              command: `${id}.insert`,
            },
          ],
          inputRules: [
            {
              id: `${id}.ir`,
              pattern: { kind: 'block_prefix', prefix: `::b${i} ` },
              action: { kind: 'convert_block', blockType: `${id}.box` },
            },
          ],
          uiItems: [
            {
              id: `${id}.btn`,
              kind: 'button',
              command: `${id}.insert`,
              label: `Ext ${i}`,
              accessibleName: `Insert ${i}`,
              group: 'insert',
              order: i,
            },
          ],
        },
      }),
    );
  }
  return exts;
}

function medianUs(samplesUs) {
  const s = [...samplesUs].sort((a, b) => a - b);
  return Number(s[Math.floor(s.length / 2)].toFixed(2));
}

function p95Us(samplesUs) {
  const s = [...samplesUs].sort((a, b) => a - b);
  return Number(s[Math.min(s.length - 1, Math.floor(s.length * 0.95))].toFixed(2));
}

async function runBench() {
  const carrier = await instantiateRavzWasm();
  const counts = [0, 1, 10, 64];
  const byCount = {};

  for (const n of counts) {
    const exts = makeSyntheticExtensions(n);
    const createSamples = [];
    const iters = n >= 64 ? 5 : 20;
    let ed = null;
    for (let i = 0; i < iters; i++) {
      const t0 = performance.now();
      const cur = await createEditor({
        carrier,
        extensions: exts,
        conflictPolicy: 'lenient',
        enableInputRules: true,
      });
      createSamples.push((performance.now() - t0) * 1000);
      if (ed) ed.dispose();
      ed = cur;
    }

    // Keystroke latency (50 insert_text intents)
    const keySamples = [];
    for (let i = 0; i < 50; i++) {
      const t0 = performance.now();
      ed.dispatchIntent(intents.insertText('a'));
      keySamples.push((performance.now() - t0) * 1000);
    }

    // Keymap lookup latency (50 resolve_keymap queries)
    const kmSamples = [];
    for (let i = 0; i < 50; i++) {
      const t0 = performance.now();
      ed.callBatch([
        {
          kind: 'resolve_keymap',
          payload: {
            platform: 'apple',
            strokes: [{ key: 'a', ctrl: false, meta: true, alt: true, shift: false }],
          },
        },
      ]);
      kmSamples.push((performance.now() - t0) * 1000);
    }

    // Reconfigure-by-recreation (`exportDocument` -> `createEditor` -> `dispose`)
    const reconfSamples = [];
    for (let i = 0; i < 5; i++) {
      const t0 = performance.now();
      const exported = ed.exportDocument().documentJson;
      const next = await createEditor({
        carrier,
        documentJson: exported,
        extensions: exts,
        conflictPolicy: 'lenient',
      });
      ed.dispose();
      ed = next;
      reconfSamples.push((performance.now() - t0) * 1000);
    }

    ed.dispose();
    byCount[String(n)] = {
      createMedianUs: medianUs(createSamples),
      createP95Us: p95Us(createSamples),
      keystrokeMedianUs: medianUs(keySamples),
      keystrokeP95Us: p95Us(keySamples),
      keymapLookupMedianUs: medianUs(kmSamples),
      reconfigureMedianUs: medianUs(reconfSamples),
    };
  }

  // T1 declarative vs T2 host-handler command latency
  const t1t2Ext = defineExtension({
    id: 'bench.t1t2',
    version: '1.0.0',
    ravzApi: '^1.0',
    usesExperimental: true,
    capabilities: ['commands', 'handlers'],
    handlers: ['noop_insert'],
    contributes: {
      commands: [
        { id: 'bench.t1t2.t1', template: [{ op: 'insert_text', text: '1' }] },
        { id: 'bench.t1t2.t2', handler: 'noop_insert' },
      ],
    },
  });
  const cmdEd = await createEditor({
    carrier,
    extensions: [t1t2Ext],
    extensionHandlers: {
      'bench.t1t2': {
        identity: 'bench.t1t2@1.0.0',
        invokeCommand: () => ({
          status: 'propose',
          ops: [{ op: 'insert_text_at_cursor', text: '2' }],
          elapsedUs: 5,
        }),
      },
    },
  });
  const t1Samples = [];
  const t2Samples = [];
  for (let i = 0; i < 50; i++) {
    let t0 = performance.now();
    cmdEd.executeExtensionCommand('bench.t1t2.t1');
    t1Samples.push((performance.now() - t0) * 1000);
    t0 = performance.now();
    cmdEd.executeExtensionCommand('bench.t1t2.t2');
    t2Samples.push((performance.now() - t0) * 1000);
  }
  cmdEd.dispose();

  // Linear-time adversarial input-rule scaling (100B, 1,000B, 10,000B non-matching text)
  const linExt = defineExtension({
    id: 'bench.lin',
    version: '1.0.0',
    ravzApi: '^1.0',
    capabilities: ['input_rules'],
    contributes: {
      inputRules: [
        {
          id: 'bench.lin.r1',
          pattern: { kind: 'linear', expr: 'a+b+c!' },
          action: { kind: 'replace_with_highlight', color: '#fef08a' },
        },
      ],
    },
  });
  const linScaling = {};
  for (const len of [100, 1000, 10000]) {
    const linEd = await createEditor({ carrier, extensions: [linExt], enableInputRules: true });
    const payload = 'a'.repeat(len - 1) + 'b';
    const t0 = performance.now();
    linEd.dispatchIntent(intents.insertText(payload));
    linScaling[`${len}B_us`] = Number(((performance.now() - t0) * 1000).toFixed(2));
    linEd.dispose();
  }

  const wasmBytes = fs.statSync(path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm')).size;

  const report = {
    schemaVersion: 1,
    phase: 'phase-05-extension-system',
    platform: `${process.platform}-${process.arch}`,
    nodeVersion: process.version,
    wasmBinaryBytes: wasmBytes,
    byExtensionCount: byCount,
    commandLatency: {
      t1DeclarativeMedianUs: medianUs(t1Samples),
      t2HostHandlerMedianUs: medianUs(t2Samples),
    },
    adversarialLinearInputRuleScaling: linScaling,
  };

  if (process.argv.includes('--write-baseline')) {
    const outPath = path.join(ROOT, 'tests/perf/baselines/phase5-extension-baseline.json');
    fs.mkdirSync(path.dirname(outPath), { recursive: true });
    fs.writeFileSync(outPath, JSON.stringify(report, null, 2) + '\n', 'utf8');
    console.log(`[bench-ext] Wrote baseline to ${path.relative(ROOT, outPath)}`);
  }
  console.log(
    `[bench-ext] OK — 0-ext keystroke=${byCount['0'].keystrokeMedianUs}us, 10-ext=${byCount['10'].keystrokeMedianUs}us, 64-ext(max)=${byCount['64'].keystrokeMedianUs}us, T1=${report.commandLatency.t1DeclarativeMedianUs}us, T2=${report.commandLatency.t2HostHandlerMedianUs}us, linear-10KB=${linScaling['10000B_us']}us, wasm=${wasmBytes}B`,
  );
}

runBench();
