/**
 * Reference Extension 3 (`§16.3`): `acme.badge`
 *
 * Declarative (`T1`) custom inline atom (`acme.badge.pill`) + custom mark (`acme.badge.highlight`)
 * + `==text==` inline-delimited input rule + template command for badge insertion.
 */

import { defineExtension } from '../../../packages/core/src/index';

export const acmeBadgeExtension = defineExtension({
  id: 'acme.badge',
  version: '1.0.0',
  ravzApi: '^1.0',
  capabilities: ['schema', 'commands', 'input_rules'],
  metadata: {
    displayName: 'Acme Badge & Highlight',
    description: 'Adds a custom inline badge pill atom and a custom highlight mark.',
  },
  contributes: {
    inlines: [
      {
        kind: 'acme.badge.pill',
        kindVersion: 1,
        labelAttr: 'label',
        attributes: [
          { name: 'label', type: 'string', default: 'tag', required: false },
          {
            name: 'tone',
            type: 'enum',
            allowed: ['neutral', 'accent', 'warning'],
            default: 'accent',
            required: false,
          },
        ],
      },
    ],
    marks: [
      {
        kind: 'acme.badge.highlight',
        inclusive: true,
        highlightFallbackColor: '#fef08a',
      },
    ],
    commands: [
      {
        id: 'acme.badge.insert_pill',
        params: [
          { name: 'label', type: 'string', default: 'v1', required: false },
        ],
        when: 'editable',
        template: [
          {
            op: 'insert_inline_atom',
            kind: 'acme.badge.pill',
            attrs: { label: { $param: 'label' }, tone: 'accent' },
          },
        ],
      },
    ],
    inputRules: [
      {
        id: 'acme.badge.pill_rule',
        pattern: { kind: 'inline_delimited', open: '[!', close: ']' },
        action: {
          kind: 'replace_with_inline_atom',
          atomKind: 'acme.badge.pill',
          captureAttr: 'label',
          staticAttrs: { tone: 'accent' },
        },
      },
      {
        id: 'acme.badge.highlight_delim',
        pattern: { kind: 'inline_delimited', open: '==', close: '==' },
        action: { kind: 'replace_with_highlight', color: '#fef08a' },
      },
    ],
  },
});
