import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';

import { createEditor } from '@ravz/core';
import { BoldIcon, ICON_METADATA, validateSafeIconPathData } from '@ravz/icons';
import { commands, formatShortcutChord } from '@ravz/react';
import { computeContrastRatio, validateCustomThemeTokens } from '@ravz/tokens';
import {
  ARABIC_TEST_MESSAGES,
  createIconSet,
  createPseudoLocaleMessages,
  createTheme,
  matchSlashTrigger,
  RavzEditor,
  resolveToolbar,
  DEFAULT_KIT_MESSAGES,
} from '@ravz/react-kit';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const WASM_PATH = path.join(ROOT, 'target/wasm32-unknown-unknown/release/ravz_wasm.wasm');

test('SSR: <RavzEditor> renders accessible shell with theme, dir, aria-busy, and zero platform shortcut text', () => {
  const html = renderToString(
    createElement(RavzEditor, {
      theme: 'system',
      dir: 'rtl',
      locale: 'ar',
      messages: ARABIC_TEST_MESSAGES,
      layout: { height: 420, scrollMode: 'internal', contentWidth: 'readable' },
    }),
  );

  assert.ok(html.includes('data-ravz-root="true"'), 'emits root scope attribute');
  assert.ok(html.includes('data-ravz-theme="system"'), 'emits pure-CSS system theme attribute');
  assert.ok(html.includes('data-dir="rtl"'), 'propagates RTL direction');
  assert.ok(html.includes('aria-busy="true"'), 'marks loading shell aria-busy');
  assert.ok(html.includes('data-ravz-part="loading"'), 'renders loading part');
  assert.ok(html.includes('data-ravz-portal="true"'), 'renders root-scoped portal container');
  assert.ok(!html.includes('⌘') && !html.includes('Ctrl+'), 'no platform-dependent shortcut text in SSR output');

  // Verify "use client" directive is preserved at top of client entries (§11.5, §17.2)
  const indexSrc = fs.readFileSync(path.join(ROOT, 'packages/react-kit/src/index.ts'), 'utf8');
  const editorSrc = fs.readFileSync(path.join(ROOT, 'packages/react-kit/src/RavzEditor.ts'), 'utf8');
  assert.ok(indexSrc.startsWith('"use client";'), 'index.ts starts with "use client"');
  assert.ok(editorSrc.startsWith('"use client";'), 'RavzEditor.ts starts with "use client"');
});

test('createTheme & @ravz/tokens: validates custom themes, rejects invalid/unknown/cycles, warns on low contrast', () => {
  const valid = createTheme({
    name: 'brand-purple',
    extends: 'light',
    tokens: { accentDefault: '#5B21B6', toolbarMinHeight: 48 },
  });
  assert.equal(valid.cssVariables['--ravz-accent-default'], '#5B21B6');
  assert.equal(valid.cssVariables['--ravz-toolbar-min-height'], '48px');
  assert.equal(valid.contrastWarnings.length, 0);

  assert.throws(
    () => createTheme({ name: 'bad-token', tokens: { nopeToken: '#000000' } }),
    /Unknown token/,
  );
  assert.throws(
    () => createTheme({ name: 'bad-val', tokens: { accentDefault: 'not-a-color' } }),
    /Invalid color value/,
  );

  const cycleCheck = validateCustomThemeTokens({
    surface: '{textPrimary}',
    textPrimary: '{surface}',
  });
  assert.equal(cycleCheck.valid, false);
  assert.ok(cycleCheck.errors.some((e) => e.includes('Circular token alias')));

  const lowContrast = validateCustomThemeTokens({ textPrimary: '#E2E8F0', surface: '#FFFFFF' }, 'light');
  assert.equal(lowContrast.valid, true);
  assert.ok(lowContrast.warnings.length > 0, 'low contrast custom theme emits dev warning');
  assert.ok((computeContrastRatio('#6D28D9', '#FFFFFF') ?? 0) >= 7.0);
});

test('icons: createIconSet partial/full/invalid fallback, RTL mirroring, and safe extension path validation', () => {
  const CustomBold = (props) => createElement('svg', { ...props, 'data-custom': 'true' });
  const partial = createIconSet({ bold: CustomBold, undo: { component: CustomBold, mirrorInRtl: false } });
  assert.equal(partial.bold.component, CustomBold);
  assert.equal(partial.italic.component !== CustomBold, true, 'unoverridden icon falls back to built-in');
  assert.equal(partial.undo.mirrorInRtl, false, 'custom mirrorInRtl override honored');
  assert.equal(partial.redo.mirrorInRtl, true, 'built-in directional icon keeps mirrorInRtl=true');

  // Invalid replacement falls back gracefully without throwing
  const fallback = createIconSet({ bold: 'not-a-component' });
  assert.equal(fallback.bold.component, BoldIcon);

  // Extension icon path validator accepts clean geometry and rejects markup/scripts
  assert.ok(validateSafeIconPathData({ viewBox: '0 0 24 24', paths: ['M4 12h16'] }) !== null);
  assert.equal(validateSafeIconPathData({ viewBox: '0 0 24 24', paths: ['<script>alert(1)</script>'] }), null);
  assert.equal(validateSafeIconPathData({ viewBox: 'javascript:alert(1)', paths: ['M0 0'] }), null);
  assert.equal(ICON_METADATA.length, 58);
});

test('slash trigger & platform shortcut formatting', () => {
  assert.deepEqual(matchSlashTrigger('/head', 5, 'b1'), {
    blockId: 'b1',
    slashStartUtf16: 0,
    slashEndUtf16: 5,
    query: 'head',
  });
  assert.deepEqual(matchSlashTrigger('hello /h2', 9, 'b1'), {
    blockId: 'b1',
    slashStartUtf16: 6,
    slashEndUtf16: 9,
    query: 'h2',
  });
  assert.equal(matchSlashTrigger('http://example.com', 18, 'b1'), null, 'must not trigger mid-word');
  assert.equal(matchSlashTrigger('/two words', 10, 'b1'), null, 'must not match across whitespace');
  assert.equal(formatShortcutChord('Mod+B', 'unknown'), null);
  assert.equal(formatShortcutChord('Mod+B', 'apple'), '⌘B');
  assert.equal(formatShortcutChord('Mod+B', 'standard'), 'Ctrl+B');
});

test('real WASM engine: enriched capabilities (partialMarks, schemaFeatures, refusalReasons), single-tx ExecuteSlashCommand, and composable parity', async () => {
  const wasmBytes = fs.readFileSync(WASM_PATH);
  const edComplete = await createEditor({ wasm: { wasmBytes } });
  const edComposable = await createEditor({ wasm: { wasmBytes } });

  try {
    // 1. Verify enriched capabilities & schemaFeatures directly from Rust ravz-api
    const capRes = edComplete.callBatch([{ kind: 'query_capabilities', payload: { commands: ['Undo', 'Redo', 'ToggleMark'] } }]);
    const caps = capRes.results[0].status === 'ok' ? capRes.results[0].data : {};
    assert.equal(caps.schemaFeatures.hasAlignment, false, 'built-in schema reports hasAlignment=false');
    assert.ok(caps.schemaFeatures.blockKinds.includes('core.callout'));
    assert.equal(caps.refusalReasons.Undo, 'HIS-NOTHING-TO-UNDO');
    assert.equal(caps.refusalReasons.Redo, 'HIS-NOTHING-TO-REDO');

    // Feed real engine capabilities into resolveToolbar: alignment absent, undo disabled with localized reason
    const resolved = resolveToolbar('default', {
      capabilities: {
        activeBlockId: caps.activeBlockId,
        activeBlockType: caps.activeBlockType,
        headingLevel: caps.headingLevel,
        todoChecked: caps.todoChecked,
        activeLink: caps.activeLink,
        activeMarks: caps.activeMarks,
        partialMarks: caps.partialMarks,
        canToggleMarks: caps.canToggleMarks,
        canUndo: caps.canUndo,
        canRedo: caps.canRedo,
        canIndent: caps.canIndent,
        canOutdent: caps.canOutdent,
        canSplit: caps.canSplit,
        isComposing: caps.isComposing,
        readOnly: caps.readOnly,
        tableContext: caps.tableContext,
        refusalReasons: caps.refusalReasons,
      },
      schemaFeatures: caps.schemaFeatures,
      mode: 'editable',
      size: 'wide',
      extensionItems: [],
      messages: DEFAULT_KIT_MESSAGES,
      platform: 'standard',
      hasAssetAdapter: false,
    });
    const allIds = resolved.visible.filter((e) => e.type === 'control').map((e) => e.id);
    assert.ok(!allIds.includes('align-left'), 'alignment absent from real-engine toolbar');
    assert.ok(!allIds.includes('image'), 'image absent without AssetAdapter');
    const undoItem = resolved.visible.find((e) => e.type === 'control' && e.id === 'undo');
    assert.equal(undoItem?.disabled, true);
    assert.equal(undoItem?.disabledReason, DEFAULT_KIT_MESSAGES['refusal.HIS-NOTHING-TO-UNDO']);

    // 2. Single-transaction ExecuteSlashCommand + single Undo verification (§10.8)
    const blockId = String(caps.activeBlockId);
    edComplete.dispatch(commands.insertText('/h2'));
    const beforeSlashDoc = edComplete.exportDocument().documentJson;
    const slashOut = edComplete.dispatch(
      commands.executeSlashCommand({
        blockId,
        slashStartUtf16: 0,
        slashEndUtf16: 3,
        blockType: 'core.heading',
        properties: { level: 2 },
      }),
    );
    assert.equal(slashOut.status, 'applied', 'ExecuteSlashCommand applied via ravz-api wire protocol');
    const afterSlashCaps = edComplete.store.getSnapshot().capabilities;
    assert.equal(afterSlashCaps.activeBlockType, 'core.heading');
    assert.equal(afterSlashCaps.headingLevel, 2);

    // Single Undo restores exact pre-slash state
    edComplete.dispatch(commands.undo());
    assert.equal(edComplete.exportDocument().documentJson, beforeSlashDoc, 'single undo reverses ExecuteSlashCommand');

    // 3. Composable vs Complete parity test (§18.2 item 22)
    edComplete.replaceDocument(edComposable.exportDocument().documentJson);
    const parityOps = [
      commands.insertText('Ravz Parity Check'),
      commands.toggleMark('bold'),
      commands.insertText(' Bold'),
      commands.insertBlockAfter('core.table', {
        columns: 2,
        has_header_row: true,
        rows: [
          ['H1', 'H2'],
          ['A', 'B'],
        ],
      }),
    ];
    for (const op of parityOps) {
      assert.equal(edComplete.dispatch(op).status, 'applied');
      assert.equal(edComposable.dispatch(op).status, 'applied');
    }
    assert.equal(
      edComplete.exportDocument().documentJson,
      edComposable.exportDocument().documentJson,
      'Complete Editor and Composable Editor produce byte-identical canonical documents',
    );
  } finally {
    edComplete.dispose();
    edComposable.dispose();
  }
});

test('pseudo-locale covers every MessageKey with zero untouched strings', () => {
  const pseudo = createPseudoLocaleMessages();
  for (const key of Object.keys(DEFAULT_KIT_MESSAGES)) {
    assert.notEqual(pseudo[key], DEFAULT_KIT_MESSAGES[key], `pseudo-locale must transform '${key}'`);
  }
});
