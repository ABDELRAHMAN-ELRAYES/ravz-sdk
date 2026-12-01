/**
 * `@ravz/core` public entrypoint (`Phase 4 §13.4`, `§7.6` tiered exports — zero `stable` items).
 */

export { commands, intents } from './commands';
export {
  createEditor,
  negotiate,
  RavzCoreEditor,
  type CommandDispatchOutcome,
  type CreateCoreEditorOptions,
} from './editor';
export { assertNoLoneSurrogates, isRavzError, RavzError } from './errors';
export type {
  CoreSnapshot,
  RenderBlockMirror,
  RenderTreeMirror,
  SliceKey,
} from './events';
export {
  CONTRACT_BUILD_HASH,
  PROTOCOL_VERSION,
  SDK_VERSION,
  type BatchEnvelope,
  type BatchFailurePolicy,
  type BatchResultWire,
  type BoundaryEventKind,
  type BoundaryEventWire,
  type BoundaryLimits,
  type CommandPayload,
  type CoreHello,
  type CreateConfig,
  type CustomCommandPayloadMap,
  type DeleteUnitWire,
  type EditorMode,
  type ErrorClass,
  type ErrorCode,
  type HostHello,
  type HostPlatform,
  type IntentPayload,
  type LoadMode,
  type MarkKindWire,
  type ProtocolRequest,
  type RegisteredErrorCode,
  type RequestResultWire,
  type SliceFlags,
  type StateSlicesWire,
  type ThemeMode,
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
