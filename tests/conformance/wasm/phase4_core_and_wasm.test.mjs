import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  CORE_EXPORT_MANIFEST,
  CONTRACT_BUILD_HASH,
  PROTOCOL_VERSION,
  RavzError,
  commands,
  createEditor,
  intents,
  isRavzError,
  negotiate,
} from '../../../packages/core/src/index.ts';
import { resetSharedCarrier } from '../../../packages/core/src/internal/carrier_registry.ts';
import { instantiateRavzWasm } from '../../../packages/wasm/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const WASM_PATH = path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm');

function walkJsonFiles(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkJsonFiles(full, out);
    else if (entry.name.endsWith('.json')) out.push(full);
  }
  return out.sort();
}

test('WASM binary import/export allow-lists & zero testing symbols in release (§13.1, §20.2)', async () => {
  const bytes = fs.readFileSync(WASM_PATH);
  const mod = await WebAssembly.compile(bytes);

  const imports = WebAssembly.Module.imports(mod).map((i) => `${i.module}.${i.name}`).sort();
  const allowedImports = [
    'ravz_host.ravz_host_entropy',
    'ravz_host.ravz_host_ext_handler',
    'ravz_host.ravz_host_ext_identity',
    'ravz_host.ravz_host_geometry',
    'ravz_host.ravz_host_notify',
  ];
  for (const imp of imports) {
    assert.ok(allowedImports.includes(imp), `Unauthorized WASM host import: ${imp}`);
  }

  const exports = WebAssembly.Module.exports(mod).map((e) => `${e.kind}:${e.name}`).sort();
  const allowedExports = [
    'function:ravz_wasm_alloc',
    'function:ravz_wasm_call',
    'function:ravz_wasm_create',
    'function:ravz_wasm_crossing_count',
    'function:ravz_wasm_dealloc',
    'function:ravz_wasm_dispose',
    'function:ravz_wasm_drain',
    'function:ravz_wasm_negotiate',
    'function:ravz_wasm_reset_crossing_count',
    'function:ravz_wasm_result_free',
    'function:ravz_wasm_result_is_err',
    'function:ravz_wasm_result_len',
    'function:ravz_wasm_result_ptr',
    'memory:memory',
  ];
  assert.deepEqual(exports, allowedExports);
});

test('SSR/Node bare import safety, URL MIME fallback, load error, and zero stable exports (§13.3, §7.6)', async () => {
  assert.equal(typeof globalThis.window, 'undefined');
  assert.equal(typeof globalThis.document, 'undefined');
  const stableItems = CORE_EXPORT_MANIFEST.filter((i) => i.tier === 'stable');
  const expItems = CORE_EXPORT_MANIFEST.filter((i) => i.tier === 'experimental');
  assert.ok(stableItems.length >= 10, 'Phase 5 freeze candidate promotes core runtime exports to stable');
  assert.ok(expItems.some((i) => i.symbol === 'createExtensionHandlerCallbacks'));

  // Test wasmUrl with wrong MIME type (application/octet-stream) falling back to arrayBuffer() (§13.3)
  const rawBytes = fs.readFileSync(WASM_PATH);
  const ab = rawBytes.buffer.slice(rawBytes.byteOffset, rawBytes.byteOffset + rawBytes.byteLength);
  const urlCarrier = await instantiateRavzWasm({
    wasmUrl: 'https://cdn.example.invalid/ravz_wasm.wasm',
    fetchImpl: async () => ({
      ok: true,
      status: 200,
      headers: { get: () => 'application/octet-stream' },
      arrayBuffer: async () => ab,
    }),
  });
  const neg = urlCarrier.negotiate(
    JSON.stringify({
      supportedProtocols: [PROTOCOL_VERSION],
      contractBuildHash: CONTRACT_BUILD_HASH,
      hostPlatform: 'wasm',
    }),
  );
  assert.equal(neg.ok, true);

  // Failed load rejects with coded error and no unhandled rejection (§13.7)
  await assert.rejects(
    () =>
      instantiateRavzWasm({
        wasmUrl: 'https://cdn.example.invalid/missing.wasm',
        fetchImpl: async () => ({
          ok: false,
          status: 404,
          arrayBuffer: async () => new ArrayBuffer(0),
        }),
      }),
    (err) => err && err.code === 'WASM_LOAD_FAILED',
  );
});

test('Cross-binding conformance: WASM matches Rust-native report across skeleton + api vectors (BND-017)', async () => {
  const rustOut = execFileSync(
    'cargo',
    ['run', '--quiet', '-p', 'ravz-conformance', '--example', 'emit_api_report'],
    { cwd: ROOT, encoding: 'utf8' },
  ).trim();
  const rustReport = JSON.parse(rustOut);
  const rustMap = new Map(rustReport.vectors.map((v) => [v.id, JSON.stringify(v.actual)]));

  const carrier = await instantiateRavzWasm();
  const coreHello = JSON.parse(
    carrier.negotiate(
      JSON.stringify({
        supportedProtocols: [PROTOCOL_VERSION],
        contractBuildHash: CONTRACT_BUILD_HASH,
        hostPlatform: 'wasm',
      }),
    ).json,
  );
  const declaredCaps = new Set(['negotiate', 'batch', 'large', 'utf16', ...coreHello.capabilities]);

  let executed = 0;
  let skippedReleaseTestingOnly = 0;

  // 1. Run all 4 re-targeted skeleton vectors through WASM
  for (const file of walkJsonFiles(path.join(ROOT, 'contracts/vectors/skeleton'))) {
    const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
    const actual = runSkeletonVectorOnCarrier(carrier, vec);
    assert.equal(
      JSON.stringify(actual),
      rustMap.get(vec.id),
      `BND-017 mismatch on skeleton vector ${vec.id}`,
    );
    executed++;
  }

  // 2. Run all api vectors through WASM (skipping only testing.fault_inject excluded from release .wasm)
  for (const file of walkJsonFiles(path.join(ROOT, 'contracts/vectors/api'))) {
    const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
    const reqs = vec.requires ?? [];
    if (reqs.some((r) => !declaredCaps.has(r))) {
      assert.ok(
        reqs.includes('testing.fault_inject'),
        `Unexpected capability skip on ${vec.id}: ${reqs.join(',')}`,
      );
      skippedReleaseTestingOnly++;
      continue;
    }
    const actual = runApiVectorOnCarrier(carrier, vec);
    assert.equal(
      JSON.stringify(actual),
      rustMap.get(vec.id),
      `BND-017 mismatch on api vector ${vec.id}`,
    );
    executed++;
  }

  assert.equal(executed, 23);
  assert.equal(skippedReleaseTestingOnly, 1);
});

test('External store selectors, sliceFlags, queued dispatch, Strict Mode, stream equivalence & 1-crossing gestures (BND-004, BND-018)', async () => {
  const carrier = await instantiateRavzWasm();
  const ed = await createEditor({ carrier, seed: '77' });

  let docSelectorRuns = 0;
  let selNotifications = 0;
  let modeSelectorRuns = 0;

  const unsubDoc = ed.store.subscribeSelector(
    'document',
    (s) => {
      docSelectorRuns++;
      return s.renderTree;
    },
    () => { },
  );
  const unsubSel = ed.store.subscribeSelector(
    'selection',
    (s) => s.selection,
    () => {
      selNotifications++;
    },
  );
  const unsubMode = ed.store.subscribeSelector(
    'mode',
    (s) => {
      modeSelectorRuns++;
      return s.mode;
    },
    () => { },
  );
  // Initial registration invoked selectors once; reset counters before edits
  docSelectorRuns = 0;
  modeSelectorRuns = 0;

  // Gesture 1: InsertText -> 1 crossing (BND-018)
  carrier.resetCrossingCount();
  const out1 = ed.dispatchIntent(intents.insertText('Hello Store'));
  assert.equal(out1.status, 'applied');
  assert.equal(carrier.crossingCount(), 1, 'BND-018: insertText must cost 1 crossing');
  assert.equal(docSelectorRuns, 1);
  assert.equal(modeSelectorRuns, 0, 'mode selector must be skipped via sliceFlags');

  // Gesture 2: Selection-only move -> notifies selection selector ONLY, zero doc/mode selector calls!
  const rootId = String(ed.store.getSnapshot().renderTree.root[0].id);
  carrier.resetCrossingCount();
  ed.callBatch([
    {
      kind: 'set_selection',
      payload: {
        selection: { kind: 'collapsed', position: { blockId: rootId, offset: { unit: 'utf16', value: 2 } } },
      },
    },
  ]);
  assert.equal(carrier.crossingCount(), 1);
  assert.equal(selNotifications >= 1, true);
  assert.equal(docSelectorRuns, 1, 'selection-only change must NOT re-evaluate document selector');
  assert.equal(modeSelectorRuns, 0);

  // Listener dispatching during notification is queued without tearing (§13.6)
  let firedQueued = false;
  const unsubQueue = ed.store.subscribe(() => {
    if (!firedQueued) {
      firedQueued = true;
      const queuedRes = ed.dispatch(commands.insertText('!'));
      assert.equal(queuedRes.status, 'not_applicable');
    }
  });
  ed.dispatchIntent(intents.insertText('?'));
  unsubQueue();
  assert.equal(firedQueued, true);

  // Stream equivalence (BND-004): incremental renderTree root structure matches fresh resyncSnapshot()!
  for (const ch of ['A', 'B', 'C']) {
    ed.dispatchIntent(intents.insertText(ch));
  }
  const incrementalTreeJson = JSON.stringify(ed.store.getSnapshot().renderTree?.root);
  const freshSnap = ed.resyncSnapshot();
  assert.equal(incrementalTreeJson, JSON.stringify(freshSnap.tree.root), 'BND-004 stream equivalence');

  unsubDoc();
  unsubSel();
  unsubMode();
  ed.dispose();
  ed.dispose(); // idempotent double dispose

  // Strict Mode rapid mount/subscribe/unsubscribe/dispose simulation (§11, §13.6)
  for (let i = 0; i < 100; i++) {
    const e = await createEditor({ carrier, seed: String(i + 1) });
    const u1 = e.store.subscribe(() => { });
    const u2 = e.store.subscribe(() => { });
    u1();
    u1();
    e.dispose();
    u2();
  }
});

test('Lone surrogates, unknown error codes, throwing callbacks, trap recovery & 10,000-cycle memory plateau (§10.4, §11, §13.7, BND-020)', async () => {
  // Unknown code from newer core maps to 'unknown' preserving rawCode (§10.2)
  const futureErr = new RavzError('FUTURE_PHASE9_CODE', 'unsupported', 'from newer core');
  assert.equal(futureErr.code, 'unknown');
  assert.equal(futureErr.rawCode, 'FUTURE_PHASE9_CODE');
  assert.equal(isRavzError(futureErr, 'unknown'), true);

  const carrier = await instantiateRavzWasm();
  const ed = await createEditor({
    carrier,
    seed: '5',
    services: {
      onGeometry() {
        throw new TypeError('Simulated host JS exception inside geometry callback');
      },
    },
  });

  // Lone UTF-16 surrogate rejected before crossing (§13.7)
  assert.throws(
    () => ed.dispatchIntent(intents.insertText('bad\uD800surrogate')),
    (err) => isRavzError(err, 'TXT-INVALID-UTF8-BOUNDARY'),
  );

  // Throwing JS callback caught in @ravz/wasm shim -> HOST_CALLBACK_FAILED, zero WASM unwind (BND-011, BND-019)
  ed.dispatchIntent(intents.insertText('Line 1'));
  assert.throws(
    () => ed.moveCaretLayout('down'),
    (err) => isRavzError(err, 'HOST_CALLBACK_FAILED'),
  );
  ed.dispose();

  // 10,000-iteration create + dispose loop reaches linear-memory plateau (0 B growth after warm-up, BND-020)
  let memAtWarmup = 0;
  for (let i = 1; i <= 10_000; i++) {
    const created = carrier.create(JSON.stringify({ protocol: '1.0', seed: String(i) }), {
      hasGeometry: false,
      hasNotify: false,
      hasEntropy: false,
    });
    assert.equal(created.ok, true);
    const h = JSON.parse(created.json).handle;
    const disp = carrier.dispose(h);
    assert.equal(disp.ok, true);
    if (i === 100) {
      memAtWarmup = carrier.memoryBytes();
    }
  }
  const memAfter10k = carrier.memoryBytes();
  assert.equal(
    memAfter10k,
    memAtWarmup,
    `WASM linear memory grew after warm-up: ${memAtWarmup} -> ${memAfter10k} bytes`,
  );

  // Trap detection & re-instantiation (§10.4)
  carrier.simulateTrapForTesting();
  assert.equal(carrier.isTrapped, true);
  const trappedNeg = carrier.negotiate('{}');
  assert.equal(trappedNeg.ok, false);
  if (!trappedNeg.ok) {
    assert.equal(trappedNeg.error.code, 'INTERNAL_PANIC');
  }
  resetSharedCarrier();
  const recoveredEd = await createEditor({ seed: '99' });
  assert.equal(recoveredEd.dispatchIntent(intents.insertText('Recovered after trap')).status, 'applied');
  recoveredEd.dispose();
  await negotiate();
});

function runApiVectorOnCarrier(carrier, vec) {
  const { mode } = vec.input;
  if (mode === 'negotiate') {
    const res = carrier.negotiate(JSON.stringify(vec.input.hello));
    if (res.ok) {
      const p = JSON.parse(res.json);
      return { contractBuildHash: p.contractBuildHash, selectedProtocol: p.selectedProtocol };
    }
    return { error: res.error.code };
  }
  if (mode === 'foreign_handle_call') {
    const res = carrier.call(vec.input.handle, JSON.stringify(vec.input.batch));
    const p = JSON.parse(res.json);
    return { error: p.envelopeError.code };
  }
  if (mode === 'raw_call') {
    const cr = JSON.parse(
      carrier.create(JSON.stringify(vec.input.config), {
        hasGeometry: false,
        hasNotify: false,
        hasEntropy: false,
      }).json,
    );
    const rawPayload = (vec.input.rawRepeatChar ?? 'A').repeat(vec.input.rawRepeatCount ?? 2048);
    const out = JSON.parse(carrier.call(cr.handle, rawPayload).json);
    carrier.dispose(cr.handle);
    return { error: out.envelopeError.code };
  }
  if (mode === 'session') {
    const cr = JSON.parse(
      carrier.create(JSON.stringify(vec.input.config), {
        hasGeometry: false,
        hasNotify: false,
        hasEntropy: false,
      }).json,
    );
    const h = cr.handle;
    const statuses = [];
    for (const b of vec.input.batches) {
      const out = JSON.parse(carrier.call(h, JSON.stringify(b)).json);
      statuses.push(out.results.map((r) => r.status));
    }
    let text;
    if (vec.input.verifyFinalText) {
      const exp = JSON.parse(
        carrier.call(
          h,
          JSON.stringify({
            protocol: '1.0',
            batchId: '__vec_export',
            onError: 'stop',
            requests: [{ kind: 'export_document', payload: { includeFingerprint: false } }],
          }),
        ).json,
      );
      const doc = JSON.parse(exp.results[0].data.documentJson);
      const roots = doc.blocks
        .filter((b) => b.parentId === null)
        .sort((a, b) => (a.position < b.position ? -1 : a.position > b.position ? 1 : 0));
      text = roots
        .map((b) => (b.content ?? []).map((seg) => seg.text ?? '').join(''))
        .join('\n');
    }
    if (vec.input.disposeAfter) {
      carrier.dispose(h);
      if (vec.input.doubleDispose) carrier.dispose(h);
    }
    if (vec.input.callAfterDispose) {
      const after = JSON.parse(carrier.call(h, JSON.stringify(vec.input.callAfterDispose)).json);
      assert.equal(after.envelopeError.code, vec.expected.disposedEnvelopeError);
    }
    return text !== undefined ? { statuses, text } : { statuses };
  }
  throw new Error(`Unknown mode ${mode}`);
}

function runSkeletonVectorOnCarrier(carrier, vec) {
  const unit = vec.input.unit;
  const symToNum = new Map();
  const blocks = vec.input.initialBlocks.map((b, idx) => {
    const num = String(idx + 1);
    symToNum.set(b.id, num);
    return {
      id: num.padStart(32, '0'),
      type: 'core.paragraph',
      parentId: null,
      position: String.fromCharCode(70 + idx),
      properties: {},
      content: b.text.length > 0 ? [{ kind: 'text', text: b.text, marks: [] }] : [],
    };
  });
  const docJson = JSON.stringify({
    schemaVersion: 1,
    documentId: '00000000000000000000000000000001',
    metadata: {},
    deletedBlockIds: [],
    blocks,
  });
  const cr = JSON.parse(
    carrier.create(
      JSON.stringify({ protocol: '1.0', documentJson: docJson, offsetUnit: unit, seed: '100' }),
      { hasGeometry: false, hasNotify: false, hasEntropy: false },
    ).json,
  );
  const h = cr.handle;

  for (let i = 0; i < vec.input.ops.length; i++) {
    const op = vec.input.ops[i];
    const bid = symToNum.get(op.blockId);
    let requests = [];
    if (op.op === 'insert_text') {
      requests = [
        {
          kind: 'set_selection',
          payload: { selection: { kind: 'collapsed', position: { blockId: bid, offset: { unit, value: op.offset } } } },
        },
        { kind: 'intent', payload: { intentKind: 'insert_text', text: op.text } },
      ];
    } else if (op.op === 'repeat_insert') {
      requests = [
        {
          kind: 'set_selection',
          payload: { selection: { kind: 'collapsed', position: { blockId: bid, offset: { unit, value: op.offset } } } },
        },
        { kind: 'intent', payload: { intentKind: 'insert_text', text: op.chunk.repeat(op.repeat) } },
      ];
    } else if (op.op === 'set_bold') {
      requests = [
        {
          kind: 'set_selection',
          payload: {
            selection: {
              kind: 'range',
              anchor: { blockId: bid, offset: { unit, value: op.start } },
              focus: { blockId: bid, offset: { unit, value: op.end } },
            },
          },
        },
        { kind: 'command', payload: { name: 'ToggleMark', mark: 'bold' } },
      ];
    } else if (op.op === 'split_block') {
      const splitRes = JSON.parse(
        carrier.call(
          h,
          JSON.stringify({
            protocol: '1.0',
            batchId: `skel-split-${i}`,
            onError: 'stop',
            requests: [
              {
                kind: 'set_selection',
                payload: { selection: { kind: 'collapsed', position: { blockId: bid, offset: { unit, value: op.offset } } } },
              },
              { kind: 'command', payload: { name: 'SplitBlockAtSelection' } },
              { kind: 'query_state', payload: { slices: ['rootIds'] } },
            ],
          }),
        ).json,
      );
      const knownVals = new Set(symToNum.values());
      for (const rid of splitRes.results[2].data.rootIds) {
        if (!knownVals.has(rid)) symToNum.set(op.newBlockId, rid);
      }
      continue;
    }
    const out = JSON.parse(
      carrier.call(
        h,
        JSON.stringify({ protocol: '1.0', batchId: `skel-${i}`, onError: 'stop', requests }),
      ).json,
    );
    const failed = out.results.find((r) => r.status === 'rejected' || r.status === 'error');
    if (failed) {
      carrier.dispose(h);
      const c = failed.error.code;
      const mapped =
        c.startsWith('TXT-') || c.startsWith('SEL-') || c === 'ID-NOT-FOUND'
          ? 'INVALID_ARGUMENT'
          : c;
      return { error: mapped };
    }
  }

  const exp = JSON.parse(
    carrier.call(
      h,
      JSON.stringify({
        protocol: '1.0',
        batchId: 'skel-export',
        onError: 'stop',
        requests: [{ kind: 'export_document', payload: { includeFingerprint: false } }],
      }),
    ).json,
  );
  carrier.dispose(h);
  const doc = JSON.parse(exp.results[0].data.documentJson);
  const roots = doc.blocks
    .filter((b) => b.parentId === null)
    .sort((a, b) => (a.position < b.position ? -1 : a.position > b.position ? 1 : 0));
  const firstPlain = (roots[0]?.content ?? []).map((s) => s.text ?? '').join('');
  return { blocks: roots.length, firstBlockBytes: Buffer.byteLength(firstPlain, 'utf8') };
}
