/**
 * `@ravz/core` public entrypoint (`Phase 4 §13.4`, `§7.6` tiered exports — zero `stable` items).
 */
export { commands, intents } from './commands.js';
export { createEditor, negotiate, RavzCoreEditor, type CommandDispatchOutcome, type CreateCoreEditorOptions, } from './editor.js';
export { assertNoLoneSurrogates, isRavzError, RavzError } from './errors.js';
export type { CoreSnapshot, RenderBlockMirror, RenderTreeMirror, SliceKey, } from './events.js';
export { CONTRACT_BUILD_HASH, PROTOCOL_VERSION, SDK_VERSION, type BatchEnvelope, type BatchFailurePolicy, type BatchResultWire, type BoundaryEventKind, type BoundaryEventWire, type BoundaryLimits, type CommandPayload, type CoreHello, type CreateConfig, type CustomCommandPayloadMap, type DeleteUnitWire, type EditorMode, type ErrorClass, type ErrorCode, type HostHello, type HostPlatform, type IntentPayload, type LoadMode, type MarkKindWire, type ProtocolRequest, type RegisteredErrorCode, type RequestResultWire, type SliceFlags, type StateSlicesWire, type ThemeMode, type WireOffset, type WirePosition, type WireSelection, type WireUnit, } from './generated/protocol.js';
export type { CommitLogEntry, DocumentStoragePort, StoredDocumentSnapshot, } from './storage.js';
export type { RavzExternalStore, StoreListener } from './store.js';
export type CoreExportTier = 'stable' | 'experimental' | 'internal';
export declare const CORE_EXPORT_MANIFEST: ReadonlyArray<{
    readonly symbol: string;
    readonly tier: CoreExportTier;
}>;
