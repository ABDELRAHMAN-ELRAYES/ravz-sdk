/**
 * `@ravz/core` public entrypoint (`Phase 4 §13.4`, `§7.6` tiered exports — zero `stable` items).
 */
export { commands, intents } from './commands.js';
export { createEditor, negotiate, RavzCoreEditor, } from './editor.js';
export { assertNoLoneSurrogates, isRavzError, RavzError } from './errors.js';
export { CONTRACT_BUILD_HASH, PROTOCOL_VERSION, SDK_VERSION, } from './generated/protocol.js';
export const CORE_EXPORT_MANIFEST = Object.freeze([
    { symbol: 'PROTOCOL_VERSION', tier: 'experimental' },
    { symbol: 'SDK_VERSION', tier: 'experimental' },
    { symbol: 'CONTRACT_BUILD_HASH', tier: 'experimental' },
    { symbol: 'negotiate', tier: 'experimental' },
    { symbol: 'createEditor', tier: 'experimental' },
    { symbol: 'RavzCoreEditor', tier: 'experimental' },
    { symbol: 'commands', tier: 'experimental' },
    { symbol: 'intents', tier: 'experimental' },
    { symbol: 'RavzError', tier: 'experimental' },
    { symbol: 'isRavzError', tier: 'experimental' },
    { symbol: 'assertNoLoneSurrogates', tier: 'experimental' },
]);
