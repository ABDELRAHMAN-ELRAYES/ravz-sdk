/**
 * Reference Extension 2 (`§16.2`): `acme.timestamp`
 *
 * Host-handler (`T2`, `usesExperimental: true`) command proposing a deterministic ISO date
 * insertion at the cursor, gated by `editable`, with a plain-data toolbar UI item.
 */

import {
  defineExtension,
  type ExtensionHandlerPort,
} from '../../../packages/core/src/index';

export const acmeTimestampExtension = defineExtension({
  id: 'acme.timestamp',
  version: '1.0.0',
  ravzApi: '^1.0',
  usesExperimental: true,
  capabilities: ['commands', 'handlers', 'ui_items'],
  handlers: ['insert_iso_date'],
  metadata: {
    displayName: 'Acme Timestamp',
    description: 'Inserts a deterministic ISO-8601 date string via a T2 host handler.',
  },
  contributes: {
    commands: [
      {
        id: 'acme.timestamp.insert',
        params: [
          {
            name: 'format',
            type: 'enum',
            allowed: ['isoDate', 'isoDateTime'],
            default: 'isoDate',
            required: false,
          },
        ],
        when: 'editable',
        handler: 'insert_iso_date',
      },
    ],
    uiItems: [
      {
        id: 'acme.timestamp.toolbar_btn',
        kind: 'button',
        group: 'insert',
        order: 30,
        label: 'Insert Date',
        accessibleName: 'Insert current ISO date',
        tooltip: 'Insert ISO timestamp at cursor',
        icon: 'calendar',
        command: 'acme.timestamp.insert',
      },
    ],
  },
});

export function createAcmeTimestampHandler(
  fixedIsoDate = '2026-12-06',
  fixedIsoDateTime = '2026-12-06T12:00:00Z',
): ExtensionHandlerPort {
  return {
    identity: 'acme.timestamp.handler@1.0.0',
    invokeCommand(handlerName, ctx) {
      if (handlerName !== 'insert_iso_date') {
        return { status: 'not_applicable' };
      }
      const fmt = ctx.args.format === 'isoDateTime' ? fixedIsoDateTime : fixedIsoDate;
      return {
        status: 'propose',
        ops: [{ op: 'insert_text_at_cursor', text: fmt }],
        elapsedUs: 15,
      };
    },
  };
}
