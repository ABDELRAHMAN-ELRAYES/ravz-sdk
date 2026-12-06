/**
 * Reference Extension 1 (`§16.1`): `acme.alert`
 *
 * Pure declarative (`T1`) custom banner block with schema properties, declarative `NodeView`
 * (`note` accessibility semantics), bidirectional conversion with `core.paragraph`, template
 * command, `Mod+Shift+A` keymap, toolbar UI item with derived `shortcutHint`, and `:::alert `
 * block-prefix input rule. Zero engine modifications required.
 */

import { defineExtension } from '../../../packages/core/src/index';

export const acmeAlertExtension = defineExtension({
  id: 'acme.alert',
  version: '1.0.0',
  ravzApi: '^1.0',
  priority: 10,
  capabilities: ['schema', 'commands', 'keymaps', 'input_rules', 'ui_items', 'node_views'],
  metadata: {
    displayName: 'Acme Alert Banner',
    description: 'Declarative alert banner block with severity levels, shortcut, and input rule.',
  },
  contributes: {
    blocks: [
      {
        kind: 'acme.alert.banner',
        kindVersion: 1,
        textCapability: 'rich',
        properties: [
          {
            name: 'severity',
            type: 'enum',
            allowed: ['info', 'warning', 'danger'],
            default: 'info',
            required: false,
          },
        ],
        allowedInBuiltins: ['core.quote', 'core.callout'],
        convertibleBuiltins: ['core.paragraph'],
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
        params: [
          {
            name: 'severity',
            type: 'enum',
            allowed: ['info', 'warning', 'danger'],
            default: 'info',
            required: false,
          },
          {
            name: 'text',
            type: 'string',
            default: 'Heads up!',
            required: false,
          },
        ],
        when: 'editable',
        template: [
          {
            op: 'insert_block',
            blockType: 'acme.alert.banner',
            initialText: { $param: 'text' },
            properties: { severity: { $param: 'severity' } },
          },
        ],
      },
    ],
    keymaps: [
      {
        id: 'acme.alert.shortcut',
        chord: 'Mod+Shift+A',
        command: 'acme.alert.insert',
        when: 'editable',
      },
    ],
    inputRules: [
      {
        id: 'acme.alert.prefix_rule',
        pattern: { kind: 'block_prefix', prefix: ':::alert ' },
        action: { kind: 'convert_block', blockType: 'acme.alert.banner' },
      },
    ],
    uiItems: [
      {
        id: 'acme.alert.toolbar_btn',
        kind: 'button',
        group: 'insert',
        order: 20,
        label: 'Alert Banner',
        accessibleName: 'Insert alert banner block',
        tooltip: 'Insert an alert banner',
        icon: 'alert-circle',
        command: 'acme.alert.insert',
      },
    ],
  },
});
