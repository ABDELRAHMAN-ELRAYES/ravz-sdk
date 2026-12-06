/**
 * Compile-time TypeScript verification for `defineExtension` & `CustomCommandPayloadMap`
 * declaration-merging (`Phase 5 §15.2`).
 */

import {
  defineExtension,
  type CommandPayload,
  type RavzCoreEditor,
} from '../../../packages/core/src/index';

declare module '../../../packages/core/src/generated/protocol' {
  interface CustomCommandPayloadMap {
    'acme.alert.insert': {
      readonly name: 'Custom';
      readonly customName: 'acme.alert.insert';
      readonly args: { readonly severity: 'info' | 'warning' | 'danger' };
    };
  }
}

export const alertExt = defineExtension({
  id: 'acme.alert',
  version: '1.0.0',
  capabilities: ['schema', 'commands'],
  contributes: {
    commands: [
      {
        id: 'acme.alert.insert',
        template: [{ step: 'insertText', text: 'Alert!' }],
      },
    ],
  },
});

export function verifyTypedCustomCommand(editor: RavzCoreEditor): void {
  const validCmd: CommandPayload = {
    name: 'Custom',
    customName: 'acme.alert.insert',
    args: { severity: 'warning' },
  };
  editor.dispatch(validCmd);
  editor.executeExtensionCommand('acme.alert.insert', { severity: 'info' });

  // @ts-expect-error — invalid CommandPayload discriminant must fail compile
  editor.dispatch({ name: 'NonExistentCommand', bogus: 123 });
}
