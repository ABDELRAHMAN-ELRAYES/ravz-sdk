/**
 * `@ravz/core` public entrypoint (`Phase 4 §13.4` & `Phase 5 §12–§13` Freeze Candidate).
 *
 * Every exported value and type is tiered (`stable` or `experimental`) in `contracts/api/tiers.json`
 * and guarded by `tools/api-snapshot/verify-snapshots.mjs`.
 */
export { commands, intents } from './commands.js';
export { createEditor, negotiate, RavzCoreEditor, } from './editor.js';
export { assertNoLoneSurrogates, isRavzError, RavzError } from './errors.js';
export { createExtensionHandlerCallbacks, defineExtension, } from './extensions.js';
export { CONTRACT_BUILD_HASH, EXTENSION_API_VERSION, PROTOCOL_VERSION, SDK_VERSION, } from './generated/protocol.js';
export const CORE_EXPORT_MANIFEST = Object.freeze([
    { symbol: 'PROTOCOL_VERSION', tier: 'stable' },
    { symbol: 'EXTENSION_API_VERSION', tier: 'stable' },
    { symbol: 'SDK_VERSION', tier: 'stable' },
    { symbol: 'CONTRACT_BUILD_HASH', tier: 'stable' },
    { symbol: 'CORE_EXPORT_MANIFEST', tier: 'stable' },
    { symbol: 'negotiate', tier: 'stable' },
    { symbol: 'createEditor', tier: 'stable' },
    { symbol: 'RavzCoreEditor', tier: 'stable' },
    { symbol: 'commands', tier: 'stable' },
    { symbol: 'intents', tier: 'stable' },
    { symbol: 'RavzError', tier: 'stable' },
    { symbol: 'isRavzError', tier: 'stable' },
    { symbol: 'assertNoLoneSurrogates', tier: 'stable' },
    { symbol: 'defineExtension', tier: 'stable' },
    { symbol: 'createExtensionHandlerCallbacks', tier: 'experimental' },
]);
