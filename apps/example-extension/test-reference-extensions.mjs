import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

import {
  commands,
  createEditor,
  defineExtension,
  intents,
} from '../../packages/core/src/index.ts';
import {
  acmeAlertExtension,
  acmeBadgeExtension,
  acmeTimestampExtension,
  createAcmeTimestampHandler,
  testFaultPackExtension,
  testFaultPackHandler,
} from './src/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../..');

test('Reference extensions (acme.alert, acme.timestamp, acme.badge) work end-to-end via public @ravz/core API (§16)', async () => {
  const editor = await createEditor({
    extensions: [acmeAlertExtension, acmeTimestampExtension, acmeBadgeExtension],
    extensionHandlers: {
      'acme.timestamp': createAcmeTimestampHandler('2026-12-06', '2026-12-06T14:30:00Z'),
    },
    extensionPlatform: 'ios',
  });

  // 1. Query extensions & toolbar UI items (shortcutHint derived cleanly)
  const extState = editor.queryExtensions();
  assert.deepEqual(extState.resolvedOrder, ['acme.alert', 'acme.badge', 'acme.timestamp']);
  assert.ok(extState.canonicalMarkOrder.includes('acme.badge.highlight'));

  const uiToolbar = editor.queryUiItems();
  assert.deepEqual(
    uiToolbar.items.map((i) => i.id),
    ['acme.alert.toolbar_btn', 'acme.timestamp.toolbar_btn'],
  );
  assert.equal(uiToolbar.items[0].enabled, true);
  assert.equal(uiToolbar.items[0].shortcutHint, 'Mod+Shift+A');

  // 2. Keymap resolution for Mod+Shift+A -> acme.alert.insert
  const kmRes = editor.callBatch([
    {
      kind: 'resolve_keymap',
      payload: {
        platform: 'apple',
        strokes: [{ key: 'a', ctrl: false, meta: true, alt: false, shift: true }],
      },
    },
  ]);
  assert.equal(kmRes.results[0].status, 'ok');
  assert.equal(kmRes.results[0].data.commandId, 'acme.alert.insert');

  // 3. Dispatch T2 host handler `acme.timestamp.insert` -> inserts deterministic ISO date
  const tsOutcome = editor.executeExtensionCommand('acme.timestamp.insert', { format: 'isoDate' });
  assert.equal(tsOutcome.status, 'applied');

  // 4. Dispatch T1 template `acme.alert.insert` -> inserts custom `acme.alert.banner` block
  const alertOutcome = editor.executeExtensionCommand('acme.alert.insert', {
    severity: 'danger',
    text: 'Critical notice',
  });
  assert.equal(alertOutcome.status, 'applied');

  // 5. Dispatch T1 inline atom `acme.badge.insert_pill` -> inserts custom `acme.badge.pill` inline atom
  const badgeOutcome = editor.executeExtensionCommand('acme.badge.insert_pill', { label: 'beta' });
  assert.equal(badgeOutcome.status, 'applied');

  // 6. Export document and verify custom block + inline atom + timestamp text all committed cleanly
  const exported = editor.exportDocument();
  const docObj = JSON.parse(exported.documentJson);
  const blockTypes = docObj.blocks.map((b) => b.type);
  assert.ok(blockTypes.includes('core.paragraph'));
  assert.ok(blockTypes.includes('acme.alert.banner'));
  const alertBlock = docObj.blocks.find((b) => b.type === 'acme.alert.banner');
  assert.equal(alertBlock.properties.severity, 'danger');
  const allText = docObj.blocks
    .flatMap((b) => b.content)
    .map((s) => s.text ?? '')
    .join('');
  assert.ok(allText.includes('2026-12-06'), `Expected timestamp in exported text: ${allText}`);
  assert.ok(allText.includes('Critical notice'), `Expected alert text in exported text: ${allText}`);

  // 7. ReadOnly mode disables toolbar UI items reactively (`when: 'editable'`)
  editor.callBatch([{ kind: 'set_mode', payload: { mode: 'readOnly' } }]);
  const roToolbar = editor.queryUiItems();
  assert.equal(roToolbar.items[0].enabled, false);
  assert.equal(roToolbar.items[1].enabled, false);

  // 8. Persistence round-trip WITHOUT extensions (`preserveUnknownBlocks: true`) -> edit -> reload WITH extensions == lossless!
  const noExtEditor = await createEditor({
    documentJson: exported.documentJson,
    preserveUnknownBlocks: true,
  });
  const noExtDiagCodes = noExtEditor.queryExtensions().diagnostics.map((d) => d.code);
  assert.ok(noExtDiagCodes.includes('EXT-019'), 'Missing extensions must emit EXT-019 warning');
  // Edit paragraph while unknown custom block is preserved inertly
  noExtEditor.dispatchIntent(intents.insertText('Edited-without-ext '));
  const resaved = noExtEditor.exportDocument().documentJson;
  noExtEditor.dispose();

  const reloadedEditor = await createEditor({
    documentJson: resaved,
    extensions: [acmeAlertExtension, acmeTimestampExtension, acmeBadgeExtension],
    extensionHandlers: {
      'acme.timestamp': createAcmeTimestampHandler(),
    },
  });
  const reloadedDoc = JSON.parse(reloadedEditor.exportDocument().documentJson);
  const reloadedAlert = reloadedDoc.blocks.find((b) => b.type === 'acme.alert.banner');
  assert.ok(reloadedAlert, 'acme.alert.banner must survive save->load-without->edit->reload losslessly');
  assert.equal(reloadedAlert.properties.severity, 'danger');

  // 9. Undo works natively for extension commands (zero engine changes!)
  editor.callBatch([{ kind: 'set_mode', payload: { mode: 'editable' } }]);
  const undoRes = editor.dispatch(commands.undo());
  assert.equal(undoRes.status, 'applied');

  reloadedEditor.dispose();
  editor.dispose();
});

test('Canonical mark ordering across multiple extensions is order-independent (§9.1, §16.3)', async () => {
  const secondMarkExt = defineExtension({
    id: 'acme.review',
    version: '1.0.0',
    capabilities: ['schema'],
    contributes: {
      marks: [{ kind: 'acme.review.comment', inclusive: false }],
    },
  });

  const edA = await createEditor({ extensions: [acmeBadgeExtension, secondMarkExt] });
  const edB = await createEditor({ extensions: [secondMarkExt, acmeBadgeExtension] });
  assert.deepEqual(
    edA.queryExtensions().canonicalMarkOrder,
    edB.queryExtensions().canonicalMarkOrder,
  );
  assert.equal(
    edA.queryExtensions().schemaFingerprint,
    edB.queryExtensions().schemaFingerprint,
  );
  edA.dispose();
  edB.dispose();
});

test('test.fault_pack quarantine isolates throwing T2 handler without harming sibling extensions (§10, §16.4)', async () => {
  const editor = await createEditor({
    extensions: [acmeAlertExtension, testFaultPackExtension],
    extensionHandlers: {
      'test.fault_pack': testFaultPackHandler,
    },
  });

  // Trigger 3 consecutive faults -> rolling circuit breaker quarantines `test.fault_pack` (`EXT-020`)
  for (let i = 0; i < 3; i++) {
    const out = editor.executeExtensionCommand('test.fault_pack.explode');
    assert.equal(out.status, 'rejected');
  }

  const statuses = editor.queryExtensions().statuses;
  const fp = statuses.find((s) => s.id === 'test.fault_pack');
  const al = statuses.find((s) => s.id === 'acme.alert');
  assert.equal(fp.quarantined, true);
  assert.equal(fp.state, 'faulted');
  assert.equal(al.quarantined, false);
  assert.equal(al.state, 'active');

  // Sibling extension `acme.alert` and core typing continue working without interruption!
  const alertOk = editor.executeExtensionCommand('acme.alert.insert', {
    severity: 'info',
    text: 'Still healthy',
  });
  assert.equal(alertOk.status, 'applied');
  editor.dispose();
});

test('Mechanical Zero-Engine-Modification Proof: crates/ravz-editor, ravz-render, and ravz-doc core are untouched (§16)', () => {
  const statusOut = execFileSync(
    'git',
    ['status', '--porcelain', '--', 'crates/ravz-editor', 'crates/ravz-render', 'crates/ravz-doc'],
    { cwd: ROOT, encoding: 'utf8' },
  ).trim();
  const nonGeneratedLines = statusOut
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean)
    .filter((l) => !l.endsWith('crates/ravz-doc/src/base/codes_generated.rs'));
  assert.deepEqual(
    nonGeneratedLines,
    [],
    `Engine crates must have ZERO source modifications in Phase 5: ${nonGeneratedLines.join(', ')}`,
  );
});
