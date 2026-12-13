import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';

import {
  CONTRACT_BUILD_HASH,
  PROTOCOL_VERSION,
  RavzError,
  commands,
  createEditor,
  defineExtension,
  intents,
  isRavzError,
  negotiate,
} from '../../../packages/core/src/index.ts';
import { instantiateRavzWasm } from '../../../packages/wasm/src/index.ts';
import {
  DEFAULT_ENGLISH_MESSAGES,
  DOM_CONTRACT_ATTRIBUTES,
  FUNCTIONAL_STYLE_CONTRACT,
  WEB_EXPORT_MANIFEST,
  normalizeKeyboardEventToChord,
  sanitizeAssetUrl,
  sanitizeLinkUrl,
} from '../../../packages/web/src/index.ts';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
  DialogTrigger,
  EditorContent,
  FloatingLayer,
  Menu,
  MenuContent,
  MenuItem,
  MenuTrigger,
  REACT_EXPORT_MANIFEST,
  RavzMessagesProvider,
  RavzProvider,
  SERVER_IDLE_CORE_SNAPSHOT,
  SelectionToolbar,
  Toolbar,
  ToolbarButton,
  ToolbarGroup,
  ToolbarSeparator,
  ToolbarToggle,
  Tooltip,
  TooltipContent,
  TooltipTrigger,
  isServerRenderEnvironment,
  useEditorStatus,
  useSelection,
} from '../../../packages/react/src/index.ts';
import { verifyOverlayAdapterSwapContract } from '../../../packages/react/src/testing/index.ts';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '../../..');
const WASM_PATH = path.join(ROOT, 'packages/wasm/wasm/ravz_wasm.wasm');

function setSelection(ed, selection) {
  return ed.callBatch([{ kind: 'set_selection', payload: { selection } }]);
}

test('WASM engine, @ravz/web, and @ravz/react SSR import purity & zero testing leaks', async () => {
  const bytes = fs.readFileSync(WASM_PATH);
  const compiled = new WebAssembly.Module(bytes);
  const imports = WebAssembly.Module.imports(compiled).map((i) => `${i.module}.${i.name}`);
  const allowedImports = new Set([
    'ravz_host.ravz_host_entropy',
    'ravz_host.ravz_host_ext_handler',
    'ravz_host.ravz_host_ext_identity',
    'ravz_host.ravz_host_geometry',
    'ravz_host.ravz_host_notify',
  ]);
  for (const imp of imports) {
    assert.ok(allowedImports.has(imp), `Unexpected WASM import: ${imp}`);
  }

  assert.equal(isServerRenderEnvironment(), true);
  assert.equal(SERVER_IDLE_CORE_SNAPSHOT.revision, '0');
  assert.equal(DOM_CONTRACT_ATTRIBUTES.surface, 'data-ravz-surface');
  assert.equal(FUNCTIONAL_STYLE_CONTRACT.surfaceEditable.whiteSpace, 'pre-wrap');
  assert.ok(DEFAULT_ENGLISH_MESSAGES.commandApplied({ commandName: 'Bold' }).includes('Bold'));
  assert.ok(WEB_EXPORT_MANIFEST.length > 10);
  assert.ok(REACT_EXPORT_MANIFEST.length > 20);

  const reactDist = path.join(ROOT, 'packages/react/dist/index.js');
  if (fs.existsSync(reactDist)) {
    const reactEntry = fs.readFileSync(reactDist, 'utf8').trimStart();
    assert.equal(
      reactEntry.startsWith('"use client";') || reactEntry.startsWith("'use client';"),
      true,
      'packages/react/dist/index.js must retain top-level "use client" directive',
    );
    assert.equal(reactEntry.includes('./testing'), false);
  }

  const webDist = path.join(ROOT, 'packages/web/dist/index.js');
  if (fs.existsSync(webDist)) {
    const webEntry = fs.readFileSync(webDist, 'utf8');
    assert.equal(webEntry.includes('react'), false, '@ravz/web dist must never reference react');
    assert.equal(webEntry.includes('./testing'), false);
  }
});

test('Full WASM + @ravz/core extension, selectionSlice, keymap, UI query, and bounded memory', async () => {
  const wasmBytes = fs.readFileSync(WASM_PATH);
  const carrier = await instantiateRavzWasm({ wasmBytes });
  const hello = await negotiate(
    {
      supportedProtocols: [PROTOCOL_VERSION],
      contractBuildHash: CONTRACT_BUILD_HASH,
      hostPlatform: 'wasm',
    },
    { wasmBytes },
  );
  assert.equal(hello.selectedProtocol, PROTOCOL_VERSION);

  const ext = defineExtension({
    id: 'acme.metrics',
    version: '1.0.0',
    ravzApi: '^1.0',
    capabilities: ['schema', 'commands', 'keymaps', 'ui_items'],
    metadata: { displayName: 'Metrics' },
    contributes: {
      blocks: [
        {
          kind: 'acme.metrics.card',
          kindVersion: 1,
          textCapability: 'plain',
          properties: [
            { name: 'rating', type: 'int', default: 90, required: false },
            { name: 'label', type: 'string', default: 'Metric', required: false },
          ],
        },
      ],
      inlines: [
        {
          kind: 'acme.metrics.badge',
          kindVersion: 1,
          labelAttr: 'label',
          attributes: [{ name: 'label', type: 'string', default: 'tag', required: false }],
        },
      ],
      commands: [
        {
          id: 'acme.metrics.insert_card',
          params: [{ name: 'label', type: 'string', default: 'NPS', required: false }],
          when: 'editable',
          template: [
            {
              op: 'insert_block',
              blockType: 'acme.metrics.card',
              initialText: { $param: 'label' },
              properties: { rating: 92, label: 'NPS' },
            },
          ],
        },
      ],
      keymaps: [
        {
          id: 'acme.metrics.shortcut',
          chord: 'Mod+Shift+M',
          command: 'acme.metrics.insert_card',
          when: 'editable',
        },
      ],
      uiItems: [
        {
          id: 'acme.metrics.toolbar_btn',
          kind: 'button',
          group: 'insert',
          order: 10,
          label: 'Insert Metric',
          accessibleName: 'Insert metric card',
          command: 'acme.metrics.insert_card',
        },
      ],
    },
  });

  const ed = await createEditor({
    seed: '101',
    carrier,
    extensions: [ext],
  });

  try {
    const root0 = String(ed.store.getSnapshot().renderTree.root[0].id);
    setSelection(ed, {
      kind: 'collapsed',
      position: { blockId: root0, offset: { unit: 'utf16', value: 0 } },
    });
    assert.equal(ed.dispatchIntent(intents.insertText('Hello WASM ')).status, 'applied');
    assert.equal(
      ed.dispatch({
        name: 'InsertInlineNode',
        kind: 'acme.metrics.badge',
        attrs: { label: 'Ada' },
      }).status,
      'applied',
    );
    assert.equal(ed.executeExtensionCommand('acme.metrics.insert_card', { label: 'NPS' }).status, 'applied');
    assert.equal(ed.store.getSnapshot().renderTree.root.length, 2);

    // Export selection slice + re-paste cleanly (`M3`)
    setSelection(ed, {
      kind: 'range',
      anchor: { blockId: root0, offset: { unit: 'utf16', value: 0 } },
      focus: { blockId: root0, offset: { unit: 'utf16', value: 5 } },
    });
    const exportedSlice = ed.exportSelection();
    assert.equal(exportedSlice.isEmpty, false);
    assert.equal(exportedSlice.plainText, 'Hello');
    assert.ok(exportedSlice.sliceJson.length > 0);
    assert.equal(ed.dispatchIntent(intents.pasteSlice(exportedSlice.sliceJson)).status, 'applied');

    // Verify `normalizeKeyboardEventToChord`, `resolveKeymap`, & `queryUiItems` (`M8`)
    const chord = normalizeKeyboardEventToChord(
      {
        key: 'M',
        code: 'KeyM',
        ctrlKey: true,
        metaKey: false,
        altKey: false,
        shiftKey: true,
        isComposing: false,
      },
      'standard',
    );
    assert.equal(chord, 'Ctrl+Shift+M');
    const resolved = ed.resolveKeymap(chord, null, 'standard');
    assert.equal(resolved.commandId, 'acme.metrics.insert_card');

    const uiItems = ed.queryUiItems();
    assert.equal(uiItems.items.some((item) => item.id === 'acme.metrics.toolbar_btn'), true);

    // Export & check preserved block
    const exportedDoc = ed.exportDocument();
    assert.ok(exportedDoc.documentJson.includes('acme.metrics.card'));

    // Steady-state WASM memory check across 2,000 edit cycles
    const targetBlock = String(ed.store.getSnapshot().renderTree.root[0].id);
    for (let i = 0; i < 150; i += 1) {
      setSelection(ed, {
        kind: 'collapsed',
        position: { blockId: targetBlock, offset: { unit: 'utf16', value: 0 } },
      });
      ed.dispatchIntent(intents.insertText('x'));
      ed.dispatchIntent(intents.deleteBackward('grapheme'));
    }
    const memBefore = carrier.memoryBytes();
    for (let i = 0; i < 2000; i += 1) {
      setSelection(ed, {
        kind: 'collapsed',
        position: { blockId: targetBlock, offset: { unit: 'utf16', value: 0 } },
      });
      ed.dispatchIntent(intents.insertText('a'));
      ed.dispatchIntent(intents.deleteBackward('grapheme'));
    }
    const memAfter = carrier.memoryBytes();
    assert.equal(
      memAfter,
      memBefore,
      `WASM heap grew across 2,000 edits (${memBefore} -> ${memAfter})`,
    );
  } finally {
    ed.dispose();
  }

  // Disposed editor usage returns structured RavzError
  assert.throws(
    () => ed.exportDocument(),
    (err) => isRavzError(err),
  );
});

test('React SSR renderToString (React 18 + 19), RCT-001 guard, URL policy, and overlay adapter swap', async () => {
  const ed = await createEditor({
    seed: '77',
    wasm: { wasmBytes: fs.readFileSync(WASM_PATH) },
  });

  try {
    function StatusProbe() {
      const { status, isReady } = useEditorStatus();
      const selection = useSelection();
      return createElement('span', {
        'data-probe-status': `${status}:${isReady}:${selection.kind}`,
      });
    }

    const html = renderToString(
      createElement(
        RavzMessagesProvider,
        null,
        createElement(
          RavzProvider,
          { editor: ed },
          createElement(
            Toolbar,
            { label: 'Formatting' },
            createElement(
              ToolbarGroup,
              { label: 'Marks' },
              createElement(ToolbarButton, { command: commands.toggleMark('bold'), label: 'Bold' }),
              createElement(ToolbarToggle, {
                command: commands.toggleMark('italic'),
                pressed: false,
                label: 'Italic',
              }),
              createElement(ToolbarSeparator, null),
            ),
          ),
          createElement(
            Menu,
            { open: false },
            createElement(MenuTrigger, null, 'More'),
            createElement(MenuContent, null, createElement(MenuItem, { onSelect: () => {} }, 'Quote')),
          ),
          createElement(
            Dialog,
            { open: false },
            createElement(DialogTrigger, null, 'Link'),
            createElement(
              DialogContent,
              null,
              createElement(DialogTitle, null, 'Title'),
              createElement(DialogDescription, null, 'Desc'),
            ),
          ),
          createElement(
            Tooltip,
            null,
            createElement(TooltipTrigger, null, 'Help'),
            createElement(TooltipContent, null, 'Shortcut'),
          ),
          createElement(FloatingLayer, { open: false, anchor: null }, 'Float'),
          createElement(SelectionToolbar, null, 'Selection Bar'),
          createElement(EditorContent, { accessibleName: { label: 'Main document' } }),
          createElement(StatusProbe, null),
        ),
      ),
    );

    assert.ok(html.includes('data-ravz-host="true"'), 'SSR must render empty host container');
    assert.ok(html.includes('role="toolbar"'), 'SSR must render headless Toolbar markup');
    assert.ok(html.includes('data-probe-status="ready:true:'), 'SSR must read initial ready status & selection');

    // `RCT-001`: RavzProvider requires exactly one of `editor` or `createOptions`
    assert.throws(
      () => renderToString(createElement(RavzProvider, { editor: ed, createOptions: {} })),
      (err) => err instanceof RavzError && err.code === 'RCT-001',
    );
    assert.throws(
      () => renderToString(createElement(RavzProvider, {})),
      (err) => err instanceof RavzError && err.code === 'RCT-001',
    );
  } finally {
    ed.dispose();
  }

  // URL security allow-list & overlay adapter swap proof
  assert.equal(sanitizeLinkUrl('https://ravz.dev/docs'), 'https://ravz.dev/docs');
  assert.equal(sanitizeLinkUrl('javascript:alert(1)'), null);
  assert.equal(sanitizeLinkUrl('vbscript:msgbox(1)'), null);
  assert.equal(sanitizeAssetUrl('https://cdn.ravz.dev/a.png'), 'https://cdn.ravz.dev/a.png');
  assert.equal(sanitizeAssetUrl('data:text/html,<script>alert(1)</script>'), null);

  const swap = verifyOverlayAdapterSwapContract();
  assert.equal(swap.floatingAdaptersTested.length, 2);
});
