/**
 * Framework-free `@ravz/core` editor lifecycle & narrow-protocol client (`§13.4`, `ADR-B01`).
 */
import { RavzError } from './errors.js';
import { type CoreHostCallbacks, type ExtensionDefinition, type ExtensionHandlerPort } from './extensions.js';
import { type BatchFailurePolicy, type BatchResultWire, type BoundaryEventWire, type CommandPayload, type CoreHello, type CreateConfig, type ExtensionKeymapPlatform, type ExtensionQueryResultWire, type HostHello, type IntentPayload, type KeymapResolveResultWire, type LoadMode, type ProtocolRequest, type UiItemsQueryResultWire } from './generated/protocol.js';
import { type RavzExternalStore } from './store.js';
export interface CoreWasmLoadOptions {
    readonly wasmBytes?: Uint8Array | ArrayBuffer;
    readonly wasmUrl?: string | URL;
    readonly fetchImpl?: (input: string | URL) => Promise<{
        readonly ok: boolean;
        readonly status: number;
        readonly headers?: {
            get(name: string): string | null;
        };
        arrayBuffer(): Promise<ArrayBuffer>;
    }>;
}
export interface CoreLeakDiagnosticsHooks {
    readonly onUnclosedFinalized?: (handleId: string) => void;
}
export interface CreateCoreEditorOptions extends Omit<CreateConfig, 'protocol' | 'extensions'> {
    readonly extensions?: readonly (ExtensionDefinition | Record<string, unknown> | string)[];
    readonly extensionHandlers?: Readonly<Record<string, ExtensionHandlerPort>>;
    readonly wasm?: CoreWasmLoadOptions;
    readonly carrier?: unknown;
    readonly services?: CoreHostCallbacks;
    readonly devHooks?: CoreLeakDiagnosticsHooks;
}
export type CommandDispatchOutcome = {
    readonly status: 'applied';
    readonly data: Record<string, unknown>;
    readonly events: readonly BoundaryEventWire[];
} | {
    readonly status: 'not_applicable';
    readonly reason: string;
} | {
    readonly status: 'rejected';
    readonly error: RavzError;
};
export declare function negotiate(hello?: Partial<HostHello>, wasmOptions?: CoreWasmLoadOptions): Promise<CoreHello>;
export declare class RavzCoreEditor {
    readonly handleId: string;
    readonly store: RavzExternalStore;
    private readonly storeCtrl;
    private readonly carrier;
    private readonly services;
    private readonly finalizerToken;
    private nextBatchCounter;
    private isDisposedFlag;
    /** @internal */
    constructor(carrier: unknown, handleId: string, initialEvent: BoundaryEventWire, services: CoreHostCallbacks | undefined, devHooks: CoreLeakDiagnosticsHooks | undefined);
    get isDisposed(): boolean;
    callBatch(requests: readonly ProtocolRequest[], options?: {
        batchId?: string;
        onError?: BatchFailurePolicy;
        timestampMs?: string;
    }): BatchResultWire;
    /**
     * Dispatches a single typed command in exactly ONE boundary crossing (`BND-018`).
     * Ordinary command rejections return `{ status: 'not_applicable' | 'rejected' }` without throwing (§13.5);
     * lifecycle, fault, and protocol errors throw `RavzError`.
     */
    dispatch(command: CommandPayload): CommandDispatchOutcome;
    /** Dispatches a single platform-neutral input intent in ONE boundary crossing (`BND-018`). */
    dispatchIntent(intent: IntentPayload): CommandDispatchOutcome;
    /** Moves caret along visual layout via host geometry callback (`§9.1`, `BND-019`). */
    moveCaretLayout(direction: 'up' | 'down' | 'left' | 'right' | 'lineStart' | 'lineEnd'): CommandDispatchOutcome;
    /** Executes multiple requests as one atomic all-or-nothing transaction (`group`, `BND-009`). */
    transaction(requests: readonly ProtocolRequest[]): CommandDispatchOutcome;
    loadDocument(documentJson: string, mode?: LoadMode): Record<string, unknown>;
    replaceDocument(documentJson: string, mode?: LoadMode): Record<string, unknown>;
    exportDocument(includeFingerprint?: boolean): {
        readonly documentJson: string;
        readonly revision: string;
        readonly fingerprint?: string;
    };
    resyncSnapshot(): Record<string, unknown>;
    /** Registers an extension manifest idempotently on a non-schema-contributing post-create path (`§15.2`). */
    registerExtension(ext: ExtensionDefinition | Record<string, unknown> | string): Record<string, unknown>;
    /** Activates one extension or all resolved extensions when `extensionId` is omitted (`§8.1`). */
    activateExtension(extensionId?: string): Record<string, unknown>;
    /** Deactivates an active extension cleanly (`EXT-015` if non-optional dependents are active). */
    deactivateExtension(extensionId: string): Record<string, unknown>;
    /** Terminal disposal of an inactive or faulted extension (`§8.1`). */
    disposeExtension(extensionId: string): Record<string, unknown>;
    /** Explicitly clears quarantine and re-activates a faulted extension (`§10.4`). */
    reenableExtension(extensionId: string): Record<string, unknown>;
    /** Dispatches an extension command (`T1` template or `T2` host handler) in ONE crossing (`§9.2`). */
    executeExtensionCommand(commandId: string, args?: Record<string, unknown>): CommandDispatchOutcome;
    /** Queries extension statuses, topological order, schema fingerprint, and structured diagnostics (`§15.1`). */
    queryExtensions(): ExtensionQueryResultWire;
    /** Queries plain-data toolbar/menu/slash UI items with live `enabled`/`active`/`shortcutHint` (`§9.5`). */
    queryUiItems(options?: {
        readonly kind?: string;
        readonly platform?: ExtensionKeymapPlatform;
    }): UiItemsQueryResultWire;
    /** Resolves a normalized shortcut chord (or two-stroke sequence) against active extension keymaps (`§9.3`). */
    resolveKeymap(chord: string, previousChord?: string | null): KeymapResolveResultWire;
    drain(): readonly BoundaryEventWire[];
    /** Deterministic idempotent disposal (`BND-006`, `BND-020`). */
    dispose(): void;
}
export declare function createEditor(options?: CreateCoreEditorOptions): Promise<RavzCoreEditor>;
