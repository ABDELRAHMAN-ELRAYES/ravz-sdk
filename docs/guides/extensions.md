# Ravz SDK — Extension Authoring Guide

This guide walks through authoring declarative (`T1`, `stable` candidate) and host-handler (`T2`, `experimental`) extensions using `@ravz/core`. All examples correspond directly to the CI-tested reference extensions in [apps/example-extension/](file:///home/abdelrahman/elrayes/2026/projects/ravz-sdk/apps/example-extension/test-reference-extensions.mjs).

## 1. Declarative (`T1`) Custom Block Extension (`acme.alert`)

Use `defineExtension(...)` to declare a custom block, `NodeView`, template command, platform-neutral `Mod` keymap, linear-time `block_prefix` input rule, and plain-data toolbar UI item:

```ts
import { createEditor, defineExtension } from '@ravz/core';

const acmeAlert = defineExtension({
  id: 'acme.alert',
  version: '1.0.0',
  ravzApi: '^1.0',
  capabilities: ['schema', 'commands', 'keymaps', 'input_rules', 'ui_items', 'node_views'],
  contributes: {
    blocks: [
      {
        kind: 'acme.alert.banner',
        kindVersion: 1,
        textCapability: 'rich',
        convertibleBuiltins: ['core.paragraph'],
        properties: [
          { name: 'severity', type: 'enum', allowed: ['info', 'warning', 'danger'], default: 'info' },
        ],
      },
    ],
    nodeViews: [
      {
        blockKind: 'acme.alert.banner',
        semanticsRole: 'note',
        viewClass: 'text',
        blockRole: 'callout',
        contentMapping: 'richText',
        attrMappings: [{ propertyKey: 'severity', attrKey: 'variant' }],
      },
    ],
    commands: [
      {
        id: 'acme.alert.insert',
        when: 'editable',
        template: [
          { op: 'insert_block', blockType: 'acme.alert.banner', initialText: 'Heads up!', properties: { severity: 'info' } },
        ],
      },
    ],
    keymaps: [
      { id: 'acme.alert.shortcut', chord: 'Mod+Shift+A', command: 'acme.alert.insert', when: 'editable' },
    ],
    uiItems: [
      {
        id: 'acme.alert.toolbar_btn',
        kind: 'button',
        group: 'insert',
        order: 20,
        label: 'Alert Banner',
        accessibleName: 'Insert alert banner block',
        command: 'acme.alert.insert',
      },
    ],
  },
});

const editor = await createEditor({ extensions: [acmeAlert] });
editor.executeExtensionCommand('acme.alert.insert');
const toolbar = editor.queryUiItems();
editor.dispose();
```

## 2. Host-Handler (`T2`, Experimental) Extension (`acme.timestamp`)

Set `usesExperimental: true`, declare the `'handlers'` capability and handler name, and supply an `ExtensionHandlerPort` via `extensionHandlers`:

```ts
const acmeTimestamp = defineExtension({
  id: 'acme.timestamp',
  version: '1.0.0',
  ravzApi: '^1.0',
  usesExperimental: true,
  capabilities: ['commands', 'handlers'],
  handlers: ['insert_iso_date'],
  contributes: {
    commands: [{ id: 'acme.timestamp.insert', when: 'editable', handler: 'insert_iso_date' }],
  },
});

const editor = await createEditor({
  extensions: [acmeTimestamp],
  extensionHandlers: {
    'acme.timestamp': {
      identity: 'acme.timestamp.handler@1.0.0',
      invokeCommand: () => ({
        status: 'propose',
        ops: [{ op: 'insert_text_at_cursor', text: '2026-12-06' }],
      }),
    },
  },
});
```

## 3. Lossless Persistence Without Extensions Installed

When opening a document authored with custom blocks in an editor that does not have those extensions registered, pass `preserveUnknownBlocks: true`. Unknown blocks are preserved opaquely, emit `EXT-019` warnings in `editor.queryExtensions().diagnostics`, and round-trip losslessly when reopened with the extensions installed.
