import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { RavzEditor, createEditor } from '../../../packages/react-native/src/public/createEditor.ts';
import {
  EXTENSION_ABI_VERSION,
  PUBLIC_API_VERSION,
  defineBlockExtension,
  defineCommand,
  defineInlineExtension,
} from '../../../packages/react-native/src/public/extensions.ts';
import { KeymapResolver } from '../../../packages/react-native/src/public/keymap.ts';
import {
  BlockRendererRegistry,
  InlineRendererRegistry,
} from '../../../packages/react-native/src/render/BlockRendererRegistry.ts';
import { renderWithFaultIsolation } from '../../../packages/react-native/src/render/faultIsolation.ts';
import { createTheme } from '../../../packages/react-native/src/theme/createTheme.ts';
import { lightTheme } from '../../../packages/react-native/src/theme/lightTheme.ts';
import { RavzSdkError } from '../../../packages/react-native/src/types/wire.ts';
import { filterSlashItems } from '../../../packages/react-native/src/ui/slashItems.ts';
import { getInternalEditorAccess } from '../../../packages/react-native/src/public/internalAccess.ts';
import { MobilePerfProfiler } from '../../perf/harness/react-native/mobile_profiler.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const require = createRequire(import.meta.url);
const nativeHost = require(path.join(ROOT, 'target/host-napi/ravz_napi.node'));

test('API-001 & API-002: locked public export surface hides all internal stores, adapters, and bridges', () => {
  assert.equal(PUBLIC_API_VERSION, 1);
  assert.equal(EXTENSION_ABI_VERSION, 1);
  assert.equal(nativeHost.extensionAbiVersion(), 1);
  assert.equal(typeof RavzEditor, 'function');

  const indexSource = fs.readFileSync(
    path.join(ROOT, 'packages/react-native/src/index.ts'),
    'utf8',
  );
  for (const forbidden of [
    'EditorStore',
    'useBlock',
    'useChildIds',
    'useRootIds',
    'useSelection',
    'useBlockSelection',
    'useToolbarState',
    'useComposition',
    'EditorInputAdapter',
    'ClipboardController',
    'GeometryRegistry',
    'NativeBridgeClient',
    'getInternalEditorAccess',
    './bridge',
    './store',
    './adapter',
  ]) {
    assert.equal(
      indexSource.includes(forbidden),
      false,
      `Forbidden internal symbol or module '${forbidden}' leaked from public index.ts`,
    );
  }
  for (const requiredPublic of [
    'createEditor',
    'EditorSurface',
    'DocumentView',
    'defineBlockExtension',
    'defineInlineExtension',
    'defineCommand',
    'createTheme',
    'BlockRendererRegistry',
    'InlineRendererRegistry',
    'KeymapResolver',
    'renderWithFaultIsolation',
    'filterSlashItems',
  ]) {
    assert.ok(
      indexSource.includes(requiredPublic),
      `Missing expected public export '${requiredPublic}' in index.ts`,
    );
  }

  const ed = createEditor({ seed: 1, nativeHost });
  try {
    assert.equal('getStore' in ed, false);
    assert.equal('getAdapter' in ed, false);
    assert.equal('getClipboard' in ed, false);
    assert.equal('getGeometryRegistry' in ed, false);
    assert.equal(typeof ed.getSnapshot, 'function');
    assert.equal(typeof ed.getBlock, 'function');
    assert.equal(typeof ed.getRootIds, 'function');
  } finally {
    ed.destroy();
  }
});

test('EXT-001..005: declarative block/inline/command builders across FFI with Float props, UTF-16 inline parity & undo/redo', () => {
  const metricBlock = defineBlockExtension({
    typeId: 'tally.metric_card',
    textCapability: 'PlainText',
    childConstraint: { mode: 'Disallowed' },
    properties: [
      { name: 'score', kind: 'float', required: true, min: 0, max: 1000 },
      { name: 'trend', kind: 'enum', allowed: ['up', 'down'], default: 'up' },
      { name: 'label', kind: 'string', default: 'KPI' },
    ],
  });
  const mentionInline = defineInlineExtension({
    kind: 'tally.mention',
    attributes: [
      { name: 'userId', kind: 'string', required: true },
      { name: 'handle', kind: 'string', required: true },
    ],
  });
  const insertCardCmd = defineCommand({
    id: 'tally.insert_card',
    action: {
      type: 'InsertBlockAfter',
      blockType: 'tally.metric_card',
      properties: { score: 87.25 },
    },
  });

  const blockReg = new BlockRendererRegistry();
  const inlineReg = new InlineRendererRegistry();
  const ed = createEditor({
    seed: 55,
    nativeHost,
    extensions: {
      blocks: [metricBlock],
      inlines: [mentionInline],
      commands: [insertCardCmd],
    },
    blockRenderers: blockReg,
    inlineRenderers: inlineReg,
  });

  try {
    blockReg.seal();
    assert.throws(
      () => blockReg.registerCustom('tally.extra', () => null),
      (err) => err instanceof RavzSdkError && err.code === 'API-REGISTRY-SEALED',
    );
    inlineReg.seal();
    assert.throws(
      () => inlineReg.register('tally.extra_inline', () => null),
      (err) => err instanceof RavzSdkError && err.code === 'API-REGISTRY-SEALED',
    );

    const pId = ed.getRootIds()[0];
    ed.dispatchCommand({
      type: 'InsertInlineNode',
      kind: 'tally.mention',
      attrs: { userId: 'u-1', handle: '@ada' },
    });
    assert.equal(ed.getBlock(pId).utf16Len, 1);
    assert.equal(ed.getBlock(pId).runs[0].nodeType, 'tally.mention');

    ed.dispatchCommand({ type: 'Custom', name: 'tally.insert_card', args: {} });
    const rootIds = ed.getRootIds();
    assert.equal(rootIds.length, 2);
    const cardId = rootIds[1];
    assert.equal(ed.getBlock(cardId).properties.score, 87.25);
    assert.equal(ed.getBlock(cardId).properties.trend, 'up');

    ed.dispatchCommand({
      type: 'UpdateBlockProperties',
      blockId: cardId,
      patch: { score: 91.5, trend: 'down' },
    });
    assert.equal(ed.getBlock(cardId).properties.score, 91.5);
    assert.equal(ed.getBlock(cardId).properties.trend, 'down');

    ed.undo();
    assert.equal(ed.getBlock(cardId).properties.score, 87.25);
    assert.equal(ed.getBlock(cardId).properties.trend, 'up');
    ed.redo();
    assert.equal(ed.getBlock(cardId).properties.score, 91.5);

    assert.throws(
      () =>
        ed.dispatchCommand({
          type: 'UpdateBlockProperties',
          blockId: cardId,
          patch: { score: -5.0 },
        }),
      (err) => err instanceof RavzSdkError && err.code === 'SCH-INVALID-PROPERTY',
    );
    assert.equal(ed.getBlock(cardId).properties.score, 91.5);
  } finally {
    ed.destroy();
  }
});

test('EXT-REG-*: reserved prefix, duplicate registration, and UnknownBlockPolicy preserve vs strictSchema', () => {
  assert.throws(
    () =>
      defineBlockExtension({
        typeId: 'core.hijack',
        textCapability: 'PlainText',
      }),
    (err) => err instanceof RavzSdkError && err.code === 'EXT-REG-RESERVED-PREFIX',
  );

  assert.throws(
    () =>
      createEditor({
        nativeHost,
        extensions: {
          blocks: [
            defineBlockExtension({ typeId: 'acme.card', textCapability: 'PlainText' }),
            defineBlockExtension({ typeId: 'acme.card', textCapability: 'PlainText' }),
          ],
        },
      }),
    (err) => err instanceof RavzSdkError && err.code === 'EXT-REG-DUPLICATE',
  );

  const foreignDocJson = JSON.stringify({
    schemaVersion: 1,
    documentId: '00000000000000000000000000000777',
    metadata: {},
    deletedBlockIds: [],
    blocks: [
      {
        id: '00000000000000000000000000000801',
        type: 'vendor.unknown_callout',
        parentId: null,
        position: 'V',
        properties: { badge: 'Beta', ratio: 1.5 },
        content: [{ kind: 'text', text: 'Preserved custom block', marks: [] }],
      },
    ],
  });

  const preserveEd = createEditor({
    nativeHost,
    initialDocumentJson: foreignDocJson,
  });
  try {
    const id = preserveEd.getRootIds()[0];
    assert.equal(preserveEd.getBlock(id).blockType, 'vendor.unknown_callout');
    assert.ok(preserveEd.exportSerialized().includes('vendor.unknown_callout'));
  } finally {
    preserveEd.destroy();
  }

  assert.throws(
    () =>
      createEditor({
        nativeHost,
        strictSchema: true,
        initialDocumentJson: foreignDocJson,
      }),
    (err) => err instanceof RavzSdkError && err.code === 'SCH-UNKNOWN-BLOCK-TYPE',
  );
});

test('RND-CUSTOM-RENDER-FAILED, createTheme, KeymapResolver & filterSlashItems', () => {
  const captured = [];
  const bad = renderWithFaultIsolation(
    'b-1',
    'tally.metric_card',
    () => {
      throw new Error('boom inside card');
    },
    (id, err) => captured.push({ id, code: err.code }),
  );
  assert.equal(bad.ok, false);
  assert.equal(bad.error.code, 'RND-CUSTOM-RENDER-FAILED');
  assert.deepEqual(captured, [{ id: 'b-1', code: 'RND-CUSTOM-RENDER-FAILED' }]);

  const sibling = renderWithFaultIsolation('b-2', 'core.paragraph', () => 'ok-sibling');
  assert.equal(sibling.ok, true);
  assert.equal(sibling.value, 'ok-sibling');

  const customTheme = createTheme(lightTheme, {
    colors: { accent: '#0F766E' },
    radii: { md: 10 },
  });
  assert.equal(customTheme.colors.accent, '#0F766E');
  assert.throws(
    () => createTheme(lightTheme, { colors: { accent: '   ' } }),
    (err) => err instanceof RavzSdkError && err.code === 'THM-INVALID-TOKEN',
  );
  assert.throws(
    () => createTheme(lightTheme, { typography: { bodySize: 0 } }),
    (err) => err instanceof RavzSdkError && err.code === 'THM-INVALID-TOKEN',
  );

  const resolver = new KeymapResolver({
    builtinDefaults: [{ key: 'm', mod: true, command: { type: 'ToggleMark', mark: 'bold' } }],
    extensionBindings: [{ key: 'm', mod: true, command: { type: 'Custom', name: 'ext.a', args: {} } }],
    userOverrides: [{ key: 'm', mod: true, command: { type: 'Custom', name: 'user.b', args: {} } }],
  });
  assert.deepEqual(resolver.resolve({ key: 'M', metaKey: true }), {
    type: 'Custom',
    name: 'user.b',
    args: {},
  });

  const slash = filterSlashItems(
    [
      {
        id: 'tally-metric',
        label: 'Tally Metric Card',
        keywords: 'kpi',
        command: { type: 'Custom', name: 'tally.insert_card', args: {} },
      },
    ],
    'kpi',
  );
  assert.equal(slash.length, 1);
});

test('ADR-P07 & PERF-002..004: 400-block parentPatches store parity, FFI-ABI-MISMATCH, and MobilePerfProfiler', () => {
  assert.throws(
    () => createEditor({ nativeHost: { ...nativeHost, abiVersion: () => 999 } }),
    (err) => err instanceof RavzSdkError && err.code === 'FFI-ABI-MISMATCH',
  );

  const ed = createEditor({ seed: 77, nativeHost });
  try {
    for (let i = 0; i < 320; i++) {
      ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
    }
    const store = getInternalEditorAccess(ed).store;
    assert.equal(ed.getRootIds().length, 321);

    // Split mid-document -> triggers parentPatches in FFI & EditorStore
    const midId = ed.getRootIds()[160];
    ed.setSelection({ kind: 'collapsed', blockId: midId, offsetUtf16: 0 });
    const cs = ed.dispatchCommand({ type: 'SplitBlockAtSelection' });
    assert.equal(store.getRootIds().length, 322);
    assert.equal(store.getRootIds()[161], cs.insertedBlocks[0]);

    ed.undo();
    assert.equal(store.getRootIds().length, 321);
    assert.equal(store.getRootIds()[160], midId);

    ed.redo();
    assert.equal(store.getRootIds().length, 322);
    assert.equal(store.getRootIds()[161], cs.insertedBlocks[0]);
  } finally {
    ed.destroy();
  }

  const profiler = new MobilePerfProfiler();
  profiler.recordKeystroke({ dispatchAtMs: 100, visibleAtMs: 112, affectedBlockCount: 1 });
  profiler.recordKeystroke({ dispatchAtMs: 200, visibleAtMs: 218, affectedBlockCount: 1 });
  profiler.recordFrame(16.0);
  profiler.recordFrame(16.2);
  const report = profiler.summarize({
    deviceModel: 'Host Unit Probe',
    osVersion: 'Linux',
    platform: 'android',
    blockScale: 1000,
  });
  assert.equal(report.perf002Pass, true);
  assert.equal(report.perf003Pass, true);
  assert.equal(report.perf004Pass, true);
});
