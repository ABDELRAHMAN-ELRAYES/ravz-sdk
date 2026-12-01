/**
 * Compile-time TypeScript verification (`§13.5`, `§16.4`, `§21.1`):
 * Valid commands compile cleanly; invalid command names or wrong argument types MUST fail to
 * compile (enforced via `@ts-expect-error`, which fails `tsc` if the error ever disappears).
 */

import { commands, intents, type CommandPayload } from '../../../packages/core/src/index';

export const validBold: CommandPayload = commands.toggleMark('bold');
export const validInsert: CommandPayload = commands.insertText('Hello');
export const validIntent = intents.replaceRange(
  '1',
  { unit: 'utf16', value: 0 },
  { unit: 'utf16', value: 5 },
  'Hi',
);

// @ts-expect-error Invalid mark name must fail at compile time
export const invalidMark = commands.toggleMark('blink');

// @ts-expect-error Non-existent command payload variant must fail at compile time
export const invalidCmd: CommandPayload = { name: 'DropDatabase' };

// @ts-expect-error BlockId must be string, never number (BND-014)
export const invalidBlockIdNum = commands.indentBlock(12345);
