/**
 * `@ravz/core` public entrypoint (`Phase 4 §13.4` & `Phase 5 §12–§13` Freeze Candidate).
 *
 * Every exported value and type is tiered (`stable` or `experimental`) in `contracts/api/tiers.json`
 * and guarded by `tools/api-snapshot/verify-snapshots.mjs`.
 */

export { commands, intents } from './commands';
export {
  createEditor,
  negotiate,
  preloadWasm,
  RavzCoreEditor,
  type CommandDispatchOutcome,
  type CoreLeakDiagnosticsHooks,
  type CoreWasmLoadOptions,
  type CreateCoreEditorOptions,
} from './editor';
export { assertNoLoneSurrogates, isRavzError, RavzError } from './errors';
export {
  createExtensionHandlerCallbacks,
  defineExtension,
  type CoreHostCallbacks,
  type ExtensionCommandContext,
  type ExtensionCommandHandlerOutcome,
  type ExtensionCommitEvent,
  type ExtensionDecorationItem,
  type ExtensionDecorationsRequest,
  type ExtensionDefinition,
  type ExtensionDependencySpec,
  type ExtensionHandlerPort,
  type ExtensionManifestSpec,
  type ExtensionMetadataSpec,
  type ExtensionProposedOp,
} from './extensions';
export type {
  CoreSnapshot,
  RenderBlockMirror,
  RenderTreeMirror,
  SliceKey,
} from './events';
export {
  CONTRACT_BUILD_HASH,
  EXTENSION_API_VERSION,
  PROTOCOL_VERSION,
  SDK_VERSION,
  type BatchEnvelope,
  type BatchFailurePolicy,
  type BatchResultWire,
  type BoundaryErrorWire,
  type BoundaryEventKind,
  type BoundaryEventWire,
  type BoundaryLimits,
  type BuiltinCommandPayload,
  type CommandPayload,
  type CoreHello,
  type CreateConfig,
  type CustomCommandPayloadMap,
  type DeleteUnitWire,
  type EditorMode,
  type ErrorClass,
  type ErrorCode,
  type ExtensionConflictPolicy,
  type ExtensionDiagnosticWire,
  type ExtensionKeymapPlatform,
  type ExtensionQueryResultWire,
  type ExtensionStateWire,
  type ExtensionStatusWire,
  type HostHello,
  type HostPlatform,
  type IntentPayload,
  type KeymapResolveResultWire,
  type LoadMode,
  type MarkKindWire,
  type ProtocolRequest,
  type RegisteredErrorCode,
  type RequestResultWire,
  type ResolvedUiItemWire,
  type SliceFlags,
  type StateSlicesWire,
  type ThemeMode,
  type UiItemsQueryResultWire,
  type WireOffset,
  type WirePosition,
  type WireSelection,
  type WireUnit,
} from './generated/protocol';
export type {
  CommitLogEntry,
  DocumentStoragePort,
  StoredDocumentSnapshot,
} from './storage';
export type { RavzExternalStore, StoreListener } from './store';

export type CoreExportTier = 'stable' | 'experimental' | 'internal';

export const CORE_EXPORT_MANIFEST: ReadonlyArray<{
  readonly symbol: string;
  readonly tier: CoreExportTier;
}> = Object.freeze([
  { symbol: 'PROTOCOL_VERSION', tier: 'stable' },
  { symbol: 'EXTENSION_API_VERSION', tier: 'stable' },
  { symbol: 'SDK_VERSION', tier: 'stable' },
  { symbol: 'CONTRACT_BUILD_HASH', tier: 'stable' },
  { symbol: 'CORE_EXPORT_MANIFEST', tier: 'stable' },
  { symbol: 'negotiate', tier: 'stable' },
  { symbol: 'preloadWasm', tier: 'stable' },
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
