/**
 * Reference Test-Only Fault Pack (`§16.4`): `test.fault_pack`
 *
 * Deliberately throws inside its `T2` host handler to prove rolling circuit-breaker quarantine
 * (`EXT-020`) isolates faulty extensions without corrupting the document or disrupting sibling
 * extensions (`acme.alert`, `acme.timestamp`, `acme.badge`).
 */

import {
  defineExtension,
  type ExtensionHandlerPort,
} from '../../../packages/core/src/index';

export const testFaultPackExtension = defineExtension({
  id: 'test.fault_pack',
  version: '1.0.0',
  ravzApi: '^1.0',
  usesExperimental: true,
  capabilities: ['commands', 'handlers'],
  handlers: ['always_throw'],
  metadata: {
    displayName: 'Test Fault Pack',
    description: 'Test-only fault extension for quarantine verification.',
  },
  contributes: {
    commands: [
      {
        id: 'test.fault_pack.explode',
        when: 'editable',
        handler: 'always_throw',
      },
    ],
  },
});

export const testFaultPackHandler: ExtensionHandlerPort = {
  identity: 'test.fault_pack.handler@1.0.0',
  invokeCommand() {
    throw new Error('deliberate test.fault_pack exception');
  },
};
