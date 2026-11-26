import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { createEditor } from '../../../packages/react-native/src/public/createEditor.ts';
import { getInternalEditorAccess } from '../../../packages/react-native/src/public/internalAccess.ts';
import { computeMinimalUtf16Diff } from '../../../packages/react-native/src/adapter/InputController.ts';
import { computeWritingDirection } from '../../../packages/react-native/src/adapter/SelectionCoordinator.ts';
import { buildBlockAccessibilityProps } from '../../../packages/react-native/src/adapter/AccessibilityProps.ts';
import { BUILTIN_BLOCK_TYPES, BlockRendererRegistry } from '../../../packages/react-native/src/render/BlockRendererRegistry.ts';
import { tokenizeCodeChunk } from '../../../packages/react-native/src/render/CodeTokenizer.ts';
import { LayoutIndex, computePinnedBlockIds } from '../../../packages/react-native/src/layout-index/LayoutIndex.ts';
import { lightTheme } from '../../../packages/react-native/src/theme/lightTheme.ts';
import { darkTheme } from '../../../packages/react-native/src/theme/darkTheme.ts';
import { scaleThemeForDynamicType } from '../../../packages/react-native/src/theme/tokens.ts';
import { RavzSdkError } from '../../../packages/react-native/src/types/wire.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const require = createRequire(import.meta.url);
const nativeHost = require(path.join(ROOT, 'target/host-napi/ravz_napi.node'));

function build1000BlockDocJson() {
  const blocks = [];
  for (let i = 1; i <= 1000; i++) {
    blocks.push({
      id: i.toString(16).padStart(32, '0'),
      type: 'core.paragraph',
      parentId: null,
      position: `a${i.toString(36).padStart(4, '0')}`,
      properties: {},
      content: [{ kind: 'text', text: `Block number ${i}`, marks: [] }],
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

test('RND-001: 1,000-block localized edit causes 0 re-renders/notifications on 999 untouched blocks', () => {
  const ed = createEditor({
    seed: 10,
    initialDocumentJson: build1000BlockDocJson(),
    nativeHost,
  });

  try {
    const store = getInternalEditorAccess(ed).store;
    const rootIds = store.getRootIds();
    assert.equal(rootIds.length, 1000);

    const notificationCounts = new Map();
    const prevSnapshots = new Map();
    const unsubs = [];

    for (const id of rootIds) {
      notificationCounts.set(id, 0);
      prevSnapshots.set(id, store.getBlock(id));
      unsubs.push(
        store.subscribeBlock(id, () => {
          notificationCounts.set(id, notificationCounts.get(id) + 1);
        }),
      );
    }

    const targetId = rootIds[499]; // Block #500
    ed.setSelection({ kind: 'collapsed', blockId: targetId, offsetUtf16: 0 });
    ed.dispatchIntent({ type: 'InsertText', text: 'EDITED: ' });
    ed.setSelection({
      kind: 'textRange',
      anchor: { blockId: targetId, offsetUtf16: 0 },
      focus: { blockId: targetId, offsetUtf16: 6 },
    });
    ed.dispatchCommand({ type: 'ToggleMark', mark: 'bold' });

    assert.equal(notificationCounts.get(targetId), 2, 'target block #500 received 2 updates');
    assert.notEqual(store.getBlock(targetId), prevSnapshots.get(targetId));

    let unaffectedNotifications = 0;
    for (let i = 0; i < rootIds.length; i++) {
      if (i === 499) continue;
      const id = rootIds[i];
      unaffectedNotifications += notificationCounts.get(id);
      assert.strictEqual(
        store.getBlock(id),
        prevSnapshots.get(id),
        `Block #${i + 1} lost strict === snapshot identity`,
      );
    }
    assert.equal(unaffectedNotifications, 0, '0 unaffected blocks notified across 1,000 blocks');

    for (const u of unsubs) u();
  } finally {
    ed.destroy();
  }
});

test('INP-002 & INP-003: active IME composition lock and loop-guarded UTF-16 selection sync', () => {
  const ed = createEditor({ seed: 22, nativeHost });
  try {
    const { store, adapter } = getInternalEditorAccess(ed);
    const blockId = store.getRootIds()[0];
    const handlers = adapter.handlersForBlock(blockId);

    handlers.onChangeText('مرحبا 👨‍👩‍👧‍👦');
    assert.equal(store.getBlock(blockId).plainText, 'مرحبا 👨‍👩‍👧‍👦');
    assert.equal(computeWritingDirection(store.getBlock(blockId).plainText), 'rtl');

    const revBeforeComp = store.getRevision();
    const undoBeforeComp = store.getToolbarState().undoLen;

    // Begin IME composition -> view value locked against JS overwrite
    handlers.onCompositionStart(store.getBlock(blockId).utf16Len);
    assert.equal(adapter.isComposingBlock(blockId), true);
    assert.equal(adapter.getLockedValueOrNull(blockId), null);

    handlers.onCompositionUpdate('n', 1);
    handlers.onCompositionUpdate('nihao', 5);
    assert.equal(store.getRevision(), revBeforeComp, 'UpdateComposition does not mutate revision');
    assert.equal(store.getToolbarState().undoLen, undoBeforeComp, 'UpdateComposition adds 0 undo entries');

    // Selection echo during programmatic apply or composition is suppressed without looping back
    const suppressedBefore = adapter.getSuppressedSelectionEchoCount();
    const dispatchedWhileLocked = handlers.onChangeText('ignored-overwrite');
    assert.equal(dispatchedWhileLocked, undefined);

    handlers.onCompositionEnd('你好');
    assert.equal(adapter.isComposingBlock(blockId), false);
    assert.equal(adapter.getLockedValueOrNull(blockId), 'مرحبا 👨‍👩‍👧‍👦你好');
    assert.equal(store.getToolbarState().undoLen, undoBeforeComp + 1);

    // Loop-guarded selection sync: engine update sets pending selection -> immediate echo swallowed
    adapter.applySelectionFromEngine(blockId, 0, 2);
    const forwardedEcho = adapter.handleNativeSelectionChange(blockId, 0, 2);
    adapter.finishEngineSelectionApply();
    assert.equal(forwardedEcho, false);
    assert.equal(adapter.getSuppressedSelectionEchoCount(), suppressedBefore + 1);

    // Genuine new user tap forwards cleanly
    const forwardedUserTap = adapter.handleNativeSelectionChange(blockId, 2, 2);
    assert.equal(forwardedUserTap, true);
    assert.equal(store.getSelection().offsetUtf16, 2);

    // Surrogate-pair safe diffing never splits astral Emoji
    const emojiDiff = computeMinimalUtf16Diff('Hi 👋', 'Hi 🚀');
    assert.equal(emojiDiff.startUtf16, 3);
    assert.equal(emojiDiff.insertText, '🚀');
  } finally {
    ed.destroy();
  }
});

test('LAY-001 & LAY-002: opt-in LayoutIndex pins active/composing/selection blocks and anchors scroll', () => {
  const index = new LayoutIndex(50);
  const ids = Array.from({ length: 100 }, (_, i) => `b-${i}`);
  index.syncBlockOrder(ids);
  assert.equal(index.getTotalHeight(), 5000);

  // Viewport scrolled at 3000..3500, while anchor block #10 and focus block #95 are outside viewport
  const pinned = computePinnedBlockIds({
    selection: {
      kind: 'textRange',
      anchor: { blockId: 'b-10', offsetUtf8: 0, offsetUtf16: 0 },
      focus: { blockId: 'b-95', offsetUtf8: 0, offsetUtf16: 0 },
      direction: 'forward',
    },
    composition: {
      blockId: 'b-2',
      rangeStartUtf8: 0,
      rangeStartUtf16: 0,
      composingText: 'あ',
      selectionUtf16: 1,
      active: true,
    },
    draggedBlockId: 'b-88',
  });
  assert.deepEqual(new Set(pinned), new Set(['b-10', 'b-95', 'b-2', 'b-88']));

  const win = index.computeWindow({
    scrollOffset: 3000,
    viewportHeight: 500,
    overscanPx: 100,
    selection: {
      kind: 'textRange',
      anchor: { blockId: 'b-10', offsetUtf8: 0, offsetUtf16: 0 },
      focus: { blockId: 'b-95', offsetUtf8: 0, offsetUtf16: 0 },
      direction: 'forward',
    },
    composition: null,
  });
  assert.ok(win.renderedBlockIds.includes('b-10'), 'LAY-001 keeps off-screen anchor pinned');
  assert.ok(win.renderedBlockIds.includes('b-95'), 'LAY-001 keeps off-screen focus pinned');

  // LAY-002: Block b-12 (above anchor b-60 at scrollOffset=3000) grows from 50 -> 140 (+90px)
  const anchor = index.findTopVisibleAnchor(3000);
  assert.equal(anchor, 'b-60');
  const { scrollOffsetDelta } = index.applyMeasuredHeightWithAnchor('b-12', 140, anchor);
  assert.equal(scrollOffsetDelta, 90, 'LAY-002 compensates exact +90px growth above viewport anchor');
});

test('A11Y-001, Theme Schema Parity, CodeTokenizer, Clipboard Slice & Renderer Registry', () => {
  // Theme parity against contracts/tokens/theme-tokens.schema.json
  const schema = JSON.parse(
    fs.readFileSync(
      path.join(ROOT, 'contracts/tokens/theme-tokens.schema.json'),
      'utf8',
    ),
  );
  for (const theme of [lightTheme, darkTheme, scaleThemeForDynamicType(lightTheme, 1.5)]) {
    for (const topKey of schema.required) {
      assert.ok(topKey in theme, `missing theme top key ${topKey}`);
    }
    for (const colorKey of schema.properties.colors.required) {
      assert.equal(typeof theme.colors[colorKey], 'string', `missing color ${colorKey}`);
    }
    for (const typoKey of schema.properties.typography.required) {
      assert.ok(typoKey in theme.typography, `missing typography ${typoKey}`);
    }
  }
  assert.equal(BUILTIN_BLOCK_TYPES.length, 14);
  const reg = new BlockRendererRegistry();
  reg.setFallback(() => null);
  assert.ok(reg.resolve('unknown.custom_widget') !== null);

  // CodeTokenizer yields incrementally across chunks
  const src = Array.from({ length: 65 }, (_, i) => `let x_${i} = ${i}; // item`).join('\n');
  const chunk1 = tokenizeCodeChunk(src, 0, 40);
  assert.equal(chunk1.done, false);
  assert.equal(chunk1.lines.length, 40);
  const chunk2 = tokenizeCodeChunk(src, chunk1.nextLine, 40);
  assert.equal(chunk2.done, true);
  assert.equal(chunk2.lines.length, 25);

  // Accessibility props & rich clipboard copy/cut/paste round-trip
  const ed = createEditor({ seed: 33, nativeHost });
  try {
    const announcementLog = [];
    ed.setAccessibilityAnnouncer((m) => announcementLog.push(m));
    const b1 = ed.getRootIds()[0];
    ed.dispatchIntent({ type: 'InsertText', text: 'Copy Me' });
    ed.dispatchCommand({ type: 'ChangeBlockType', blockId: b1, newType: 'core.todo_item' });
    ed.dispatchCommand({ type: 'ToggleTodo', blockId: b1 });
    const todoA11y = buildBlockAccessibilityProps(ed.getBlock(b1), false);
    assert.equal(todoA11y.accessibilityRole, 'checkbox');
    assert.equal(todoA11y.accessibilityState.checked, true);

    ed.setSelection({
      kind: 'textRange',
      anchor: { blockId: b1, offsetUtf16: 0 },
      focus: { blockId: b1, offsetUtf16: 4 },
    });
    const copied = getInternalEditorAccess(ed).clipboard.copySelection();
    assert.equal(copied.plainText, 'Copy');
    assert.ok(copied.ravzSliceJson.includes('Copy'));

    ed.setSelection({ kind: 'collapsed', blockId: b1, offsetUtf16: 7 });
    getInternalEditorAccess(ed).clipboard.paste(copied);
    assert.equal(ed.getBlock(b1).plainText, 'Copy MeCopy');

    // Destroyed handle throws JSI-HANDLE-DESTROYED safely
    ed.destroy();
    assert.throws(
      () => ed.exportSerialized(),
      (err) => err instanceof RavzSdkError && err.code === 'JSI-HANDLE-DESTROYED',
    );
  } finally {
    ed.destroy();
  }
});
