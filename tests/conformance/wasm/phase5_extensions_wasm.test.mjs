import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  EXTENSION_API_VERSION,
  RavzError,
  commands,
  createEditor,
  defineExtension,
  isRavzError,
} from '../../../packages/core/src/index.ts';
import {
  assertSafeManifestValue,
  createStandardTestHandlerPackCallbacks,
} from '../../../packages/core/src/extensions.ts';
import { instantiateRavzWasm } from '../../../packages/wasm/src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');

function walkJsonFiles(dir, out = []) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walkJsonFiles(full, out);
    else if (entry.name.endsWith('.json')) out.push(full);
  }
  return out.sort();
}

function canonicalJson(val) {
  if (val === null || typeof val !== 'object') {
    return JSON.stringify(val);
  }
  if (Array.isArray(val)) {
    return `[${val.map((v) => canonicalJson(v)).join(',')}]`;
  }
  const keys = Object.keys(val).sort();
  return `{${keys.map((k) => `${JSON.stringify(k)}:${canonicalJson(val[k])}`).join(',')}}`;
}

function inspectExportedDoc(docJsonStr) {
  const doc = JSON.parse(docJsonStr);
  const blocks = Array.isArray(doc.blocks) ? [...doc.blocks] : [];
  blocks.sort((a, b) => String(a.position ?? '').localeCompare(String(b.position ?? '')));
  const kinds = [];
  let plain = '';
  for (const blk of blocks) {
    if (typeof blk.type === 'string') kinds.push(blk.type);
    if (Array.isArray(blk.content)) {
      for (const seg of blk.content) {
        if (seg && typeof seg.text === 'string') {
          plain += seg.text;
        }
      }
    }
  }
  return { kinds, plain };
}

function queryExtData(carrier, handleId, batchObj, callbacks) {
  carrier.setActiveCallbacks(callbacks);
  const raw = carrier.call(handleId, canonicalJson(batchObj));
  carrier.setActiveCallbacks(undefined);
  assert.equal(raw.ok, true, `carrier.call failed: ${JSON.stringify(raw)}`);
  const parsed = JSON.parse(raw.json);
  return parsed.results?.[0]?.data ?? {};
}

function evaluateExtVectorOnWasm(carrier, vec) {
  const id = vec.id;
  const input = vec.input;
  const usePack = Boolean(input.useTestHandlerPack);
  const callbacks = usePack ? createStandardTestHandlerPackCallbacks() : undefined;
  const flags = {
    hasGeometry: false,
    hasNotify: false,
    hasEntropy: false,
    hasExtensionHandlers: usePack,
  };

  const createRawStr = canonicalJson(input.create);
  if (typeof vec.expected_error === 'string') {
    carrier.setActiveCallbacks(callbacks);
    const res = carrier.create(createRawStr, flags);
    carrier.setActiveCallbacks(undefined);
    assert.equal(res.ok, false, `${id}: expected create error ${vec.expected_error}`);
    assert.equal(res.error.code, vec.expected_error, `${id}: expected_error mismatch`);
    return { error: res.error.code };
  }

  carrier.setActiveCallbacks(callbacks);
  const createdRes = carrier.create(createRawStr, flags);
  carrier.setActiveCallbacks(undefined);
  assert.equal(createdRes.ok, true, `${id}: create failed: ${JSON.stringify(createdRes)}`);
  const handleId = String(JSON.parse(createdRes.json).handle);

  const stepStatuses = [];
  let resolvedOrder = [];
  let canonicalMarkOrder = [];
  let statusesSummary = [];
  let diagCodes = [];
  let uiItemIds = [];
  let uiShortcutHints = [];
  const keymapMatches = [];
  let exportedBlockKinds = [];
  const exportedPlainTexts = [];
  let reversedMatchesForward;
  let withoutDiagCodes = [];
  let reloadedBlockKinds = [];

  for (const step of input.steps ?? []) {
    if (step.op === 'call') {
      carrier.setActiveCallbacks(callbacks);
      const raw = carrier.call(handleId, canonicalJson(step.batch));
      carrier.setActiveCallbacks(undefined);
      assert.equal(raw.ok, true, `${id}: call failed`);
      const resVal = JSON.parse(raw.json);
      const results = resVal.results ?? [];
      const reqs = step.batch.requests ?? [];
      const batchTags = [];

      for (let i = 0; i < results.length; i++) {
        const reqKind = reqs[i]?.kind ?? '';
        const rio = results[i];
        if (rio.status === 'ok') {
          batchTags.push('ok');
          const data = rio.data ?? {};
          if (reqKind === 'query_extensions') {
            resolvedOrder = [...(data.resolvedOrder ?? [])];
            canonicalMarkOrder = [...(data.canonicalMarkOrder ?? [])];
            diagCodes = (data.diagnostics ?? []).map((d) => d.code);
            statusesSummary = (data.statuses ?? []).map((s) => ({
              id: s.id,
              quarantined: s.quarantined,
              state: s.state,
            }));
          } else if (reqKind === 'query_ui_items') {
            const items = data.items ?? [];
            uiItemIds = items.map((it) => it.id);
            uiShortcutHints = items
              .map((it) => it.shortcutHint)
              .filter((h) => typeof h === 'string');
          } else if (reqKind === 'resolve_keymap') {
            keymapMatches.push(typeof data.commandId === 'string' ? data.commandId : 'null');
          } else if (reqKind === 'export_document') {
            if (typeof data.documentJson === 'string') {
              const inspected = inspectExportedDoc(data.documentJson);
              exportedBlockKinds = inspected.kinds;
              exportedPlainTexts.push(inspected.plain);
            }
          }
        } else if (rio.status === 'rejected' || rio.status === 'error') {
          batchTags.push(`${rio.status}:${rio.error?.code ?? 'UNKNOWN'}`);
        } else {
          batchTags.push(String(rio.status));
        }
      }
      stepStatuses.push(batchTags);
    } else if (step.op === 'check_reverse_registration_order') {
      const revCreate = {
        ...input.create,
        extensions: [...(input.create.extensions ?? [])].reverse(),
      };
      carrier.setActiveCallbacks(callbacks);
      const revCreated = carrier.create(canonicalJson(revCreate), flags);
      carrier.setActiveCallbacks(undefined);
      assert.equal(revCreated.ok, true);
      const revHandle = String(JSON.parse(revCreated.json).handle);

      const qBatch = {
        batchId: 'q-ord',
        onError: 'stop',
        protocol: '1.0',
        requests: [{ kind: 'query_extensions', payload: {} }],
      };
      const fwdQ = queryExtData(carrier, handleId, qBatch, callbacks);
      const revQ = queryExtData(carrier, revHandle, qBatch, callbacks);
      reversedMatchesForward =
        canonicalJson(fwdQ.resolvedOrder) === canonicalJson(revQ.resolvedOrder) &&
        fwdQ.schemaFingerprint === revQ.schemaFingerprint &&
        canonicalJson(fwdQ.canonicalMarkOrder) === canonicalJson(revQ.canonicalMarkOrder);
      carrier.dispose(revHandle);
    } else if (step.op === 'roundtrip_without_extensions') {
      const exp1 = queryExtData(
        carrier,
        handleId,
        {
          batchId: 'rt-exp1',
          onError: 'stop',
          protocol: '1.0',
          requests: [{ kind: 'export_document', payload: { includeFingerprint: false } }],
        },
        callbacks,
      );
      const savedJson = exp1.documentJson;

      const noExtCreated = carrier.create(
        canonicalJson({
          protocol: '1.0',
          documentJson: savedJson,
          preserveUnknownBlocks: true,
        }),
        { hasGeometry: false, hasNotify: false, hasEntropy: false, hasExtensionHandlers: false },
      );
      assert.equal(noExtCreated.ok, true);
      const noHandle = String(JSON.parse(noExtCreated.json).handle);

      const qNo = queryExtData(
        carrier,
        noHandle,
        {
          batchId: 'rt-q',
          onError: 'stop',
          protocol: '1.0',
          requests: [{ kind: 'query_extensions', payload: {} }],
        },
        undefined,
      );
      const rawCodes = (qNo.diagnostics ?? []).map((d) => d.code);
      withoutDiagCodes = [...new Set(rawCodes)];

      const exp2 = queryExtData(
        carrier,
        noHandle,
        {
          batchId: 'rt-exp2',
          onError: 'stop',
          protocol: '1.0',
          requests: [{ kind: 'export_document', payload: { includeFingerprint: false } }],
        },
        undefined,
      );
      carrier.dispose(noHandle);

      const reloadCfg = { ...input.create, documentJson: exp2.documentJson };
      carrier.setActiveCallbacks(callbacks);
      const relCreated = carrier.create(canonicalJson(reloadCfg), flags);
      carrier.setActiveCallbacks(undefined);
      assert.equal(relCreated.ok, true);
      const relHandle = String(JSON.parse(relCreated.json).handle);
      const exp3 = queryExtData(
        carrier,
        relHandle,
        {
          batchId: 'rt-exp3',
          onError: 'stop',
          protocol: '1.0',
          requests: [{ kind: 'export_document', payload: { includeFingerprint: false } }],
        },
        callbacks,
      );
      reloadedBlockKinds = inspectExportedDoc(exp3.documentJson).kinds;
      carrier.dispose(relHandle);
    } else {
      throw new Error(`${id}: unknown step op ${step.op}`);
    }
  }

  carrier.dispose(handleId);

  const actual = {
    canonicalMarkOrder,
    diagnosticCodes: diagCodes,
    exportedBlockKinds,
    exportedPlainTexts,
    keymapMatches,
    resolvedOrder,
    statuses: statusesSummary,
    stepStatuses,
    uiItemIds,
    uiShortcutHints,
    ...(reversedMatchesForward !== undefined ? { reversedMatchesForward } : {}),
    ...(withoutDiagCodes.length > 0 ? { withoutDiagnosticCodes: withoutDiagCodes } : {}),
    ...(reloadedBlockKinds.length > 0 ? { reloadedBlockKinds } : {}),
  };
  return actual;
}

test('Cross-binding conformance: WASM matches Rust-native report byte-for-byte across all 25 ext vectors (§15.3, §17)', async () => {
  assert.equal(EXTENSION_API_VERSION, '1.0.0');

  const rustOut = execFileSync(
    'cargo',
    ['run', '--quiet', '-p', 'ravz-conformance', '--example', 'emit_ext_report'],
    { cwd: ROOT, encoding: 'utf8' },
  ).trim();
  const rustReport = JSON.parse(rustOut);
  assert.equal(rustReport.count, 25);
  const rustMap = new Map(rustReport.vectors.map((v) => [v.id, canonicalJson(v.actual)]));

  const carrier = await instantiateRavzWasm();
  const files = walkJsonFiles(path.join(ROOT, 'contracts/vectors/extension'));
  assert.equal(files.length, 25);

  for (const file of files) {
    const vec = JSON.parse(fs.readFileSync(file, 'utf8'));
    const actual = evaluateExtVectorOnWasm(carrier, vec);
    assert.equal(
      canonicalJson(actual),
      rustMap.get(vec.id),
      `Cross-binding ext vector mismatch on ${vec.id}`,
    );
  }
});

test('Prototype-pollution guard & JS manifest sanitization (§15.2, §19.2)', () => {
  const polluted = JSON.parse(
    '{"id":"acme.pollute","version":"1.0.0","__proto__":{"isAdmin":true}}',
  );
  assert.throws(
    () => assertSafeManifestValue(polluted),
    (err) => isRavzError(err) && err.code === 'EXT-001' && err.errorClass === 'security',
  );
  assert.equal(({}).isAdmin, undefined, 'Object.prototype must never be polluted');

  for (const badKey of ['constructor', 'prototype']) {
    const obj = { id: 'acme.bad', version: '1.0.0' };
    Object.defineProperty(obj, badKey, { value: {}, enumerable: true });
    assert.throws(
      () => defineExtension(obj),
      (err) => isRavzError(err) && err.code === 'EXT-001',
    );
  }

  assert.throws(
    () => defineExtension({ id: 'acme.float', version: '1.0.0', priority: 1.5 }),
    (err) => isRavzError(err) && err.code === 'EXT-001',
  );
  assert.throws(
    () =>
      defineExtension({
        id: 'acme.nul',
        version: '1.0.0',
        metadata: { displayName: 'bad\u0000name' },
      }),
    (err) => isRavzError(err) && err.code === 'EXT-001',
  );
});

test('Live JS T2 handler re-entrancy attempt returns EXT-016 without deadlocking or faulting editor (§10.2)', async () => {
  const carrier = await instantiateRavzWasm();
  let editorRef = null;
  let reentrySawReentrantCode = false;

  const services = createStandardTestHandlerPackCallbacks({
    attemptReentrantDispatch: () => {
      try {
        editorRef.dispatch(commands.insertText('illegal-reentry'));
      } catch (err) {
        if (isRavzError(err) && err.code === 'REENTRANT_CALL') {
          reentrySawReentrantCode = true;
        }
        throw err;
      }
    },
  });

  const ext = defineExtension({
    id: 'acme.reentry',
    version: '1.0.0',
    usesExperimental: true,
    capabilities: ['commands', 'handlers'],
    handlers: ['reentrant_dispatch'],
    contributes: {
      commands: [
        {
          id: 'acme.reentry.run',
          handler: 'reentrant_dispatch',
        },
      ],
    },
  });

  editorRef = await createEditor({ carrier, extensions: [ext], services });
  const outcome = editorRef.executeExtensionCommand('acme.reentry.run');
  assert.equal(reentrySawReentrantCode, true, 'inner reentrant call must observe REENTRANT_CALL');
  assert.equal(outcome.status, 'rejected');
  assert.equal(outcome.error.code, 'EXT-016');

  // Editor remains completely healthy after extension re-entrancy rejection!
  const okAfter = editorRef.dispatch(commands.insertText('Healthy'));
  assert.equal(okAfter.status, 'applied');
  editorRef.dispose();
});

test('10,000-cycle extension handler register/activate/invoke/dispose loop leaks 0 WASM linear-memory bytes (§15.3, §18.2)', async () => {
  const carrier = await instantiateRavzWasm();
  const ext = defineExtension({
    id: 'acme.echo',
    version: '1.0.0',
    usesExperimental: true,
    capabilities: ['commands', 'handlers'],
    handlers: ['echo_insert'],
    contributes: {
      commands: [
        {
          id: 'acme.echo.run',
          params: [{ name: 'text', type: 'string', required: false }],
          handler: 'echo_insert',
        },
      ],
    },
  });

  // Warm up allocator pools over 100 cycles
  for (let i = 0; i < 100; i++) {
    const ed = await createEditor({
      carrier,
      extensions: [ext],
      extensionHandlers: {
        'acme.echo': {
          identity: `echo-port-${i}`,
          invokeCommand: (_name, ctx) => ({
            status: 'propose',
            ops: [{ op: 'insert_text_at_cursor', text: String(ctx.args.text ?? 'hi') }],
          }),
        },
      },
    });
    const out = ed.executeExtensionCommand('acme.echo.run', { text: 'leakcheck' });
    assert.equal(out.status, 'applied');
    ed.dispose();
  }

  const baselineBytes = carrier.memoryBytes();
  for (let i = 0; i < 10_000; i++) {
    const ed = await createEditor({
      carrier,
      extensions: [ext],
      extensionHandlers: {
        'acme.echo': {
          identity: 'echo-port-steady',
          invokeCommand: () => ({
            status: 'propose',
            ops: [{ op: 'insert_text_at_cursor', text: 'x' }],
          }),
        },
      },
    });
    const out = ed.executeExtensionCommand('acme.echo.run');
    assert.equal(out.status, 'applied');
    ed.dispose();
  }
  const afterBytes = carrier.memoryBytes();
  assert.equal(
    afterBytes,
    baselineBytes,
    `Expected 0 B linear-memory growth over 10,000 extension handler cycles, got +${afterBytes - baselineBytes} B`,
  );
});
