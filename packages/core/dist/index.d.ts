/**
 * `@ravz/core` public entrypoint (`Phase 4 §13.4` & `Phase 5 §12–§13` Freeze Candidate).
 *
 * Every exported value and type is tiered (`stable` or `experimental`) in `contracts/api/tiers.json`
 * and guarded by `tools/api-snapshot/verify-snapshots.mjs`.
 */
export { commands, intents } from './commands.js';
export { createEditor, negotiate, RavzCoreEditor, type CommandDispatchOutcome, type CoreLeakDiagnosticsHooks, type CoreWasmLoadOptions, type CreateCoreEditorOptions, } from './editor.js';
export { assertNoLoneSurrogates, isRavzError, RavzError } from './errors.js';
export { createExtensionHandlerCallbacks, defineExtension, type CoreHostCallbacks, type ExtensionCommandContext, type ExtensionCommandHandlerOutcome, type ExtensionCommitEvent, type ExtensionDecorationItem, type ExtensionDecorationsRequest, type ExtensionDefinition, type ExtensionDependencySpec, type ExtensionHandlerPort, type ExtensionManifestSpec, type ExtensionMetadataSpec, type ExtensionProposedOp, } from './extensions.js';
export type { CoreSnapshot, RenderBlockMirror, RenderTreeMirror, SliceKey, } from './events.js';
export { CONTRACT_BUILD_HASH, EXTENSION_API_VERSION, PROTOCOL_VERSION, SDK_VERSION, type BatchEnvelope, type BatchFailurePolicy, type BatchResultWire, type BoundaryErrorWire, type BoundaryEventKind, type BoundaryEventWire, type BoundaryLimits, type BuiltinCommandPayload, type CommandPayload, type CoreHello, type CreateConfig, type CustomCommandPayloadMap, type DeleteUnitWire, type EditorMode, type ErrorClass, type ErrorCode, type ExtensionConflictPolicy, type ExtensionDiagnosticWire, type ExtensionKeymapPlatform, type ExtensionQueryResultWire, type ExtensionStateWire, type ExtensionStatusWire, type HostHello, type HostPlatform, type IntentPayload, type KeymapResolveResultWire, type LoadMode, type MarkKindWire, type ProtocolRequest, type RegisteredErrorCode, type RequestResultWire, type ResolvedUiItemWire, type SliceFlags, type StateSlicesWire, type ThemeMode, type UiItemsQueryResultWire, type WireOffset, type WirePosition, type WireSelection, type WireUnit, } from './generated/protocol.js';
export type { CommitLogEntry, DocumentStoragePort, StoredDocumentSnapshot, } from './storage.js';
export type { RavzExternalStore, StoreListener } from './store.js';
export type CoreExportTier = 'stable' | 'experimental' | 'internal';
export declare const CORE_EXPORT_MANIFEST: ReadonlyArray<{
    readonly symbol: string;
    readonly tier: CoreExportTier;
}>;
