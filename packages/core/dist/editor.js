/**
 * Framework-free `@ravz/core` editor lifecycle & narrow-protocol client (`§13.4`, `ADR-B01`).
 */
import { assertNoLoneSurrogates, RavzError } from './errors.js';
import { createInitialSnapshot } from './events.js';
import { assertSafeManifestValue, createExtensionHandlerCallbacks, } from './extensions.js';
import { CONTRACT_BUILD_HASH, PROTOCOL_VERSION, } from './generated/protocol.js';
import { getOrInitSharedCarrier, registerFinalizerBackstop, unregisterFinalizerBackstop, } from './internal/carrier_registry.js';
import { CoreStoreController } from './store.js';
const symDispose = Symbol.dispose ?? Symbol.for('Symbol.dispose');
function normalizeExtensionEntry(ext, label) {
    if (typeof ext === 'string') {
        assertNoLoneSurrogates(ext, label);
        return ext;
    }
    if (typeof ext === 'object' &&
        ext !== null &&
        'manifestJson' in ext &&
        'manifest' in ext &&
        typeof ext.manifestJson === 'string') {
        return ext.manifest;
    }
    assertSafeManifestValue(ext, label);
    return ext;
}
function validateRequestStrings(req) {
    if (req.kind === 'command') {
        if (req.payload.name === 'InsertText') {
            assertNoLoneSurrogates(req.payload.text, 'Command.InsertText.text');
        }
        else if (req.payload.name === 'ApplyLink') {
            assertNoLoneSurrogates(req.payload.href, 'Command.ApplyLink.href');
        }
        else if (req.payload.name === 'UpdateBlockContent') {
            assertNoLoneSurrogates(req.payload.plainText, 'Command.UpdateBlockContent.plainText');
        }
    }
    else if (req.kind === 'intent') {
        if (req.payload.intentKind === 'insert_text' || req.payload.intentKind === 'paste_plain_text') {
            assertNoLoneSurrogates(req.payload.text, 'Intent.text');
        }
        else if (req.payload.intentKind === 'replace_range') {
            assertNoLoneSurrogates(req.payload.text, 'Intent.replace_range.text');
        }
        else if (req.payload.intentKind === 'commit_composition') {
            assertNoLoneSurrogates(req.payload.finalText, 'Intent.commit_composition.finalText');
        }
    }
    else if (req.kind === 'group') {
        for (const sub of req.payload.requests) {
            validateRequestStrings(sub);
        }
    }
}
export async function negotiate(hello, wasmOptions) {
    const carrier = await getOrInitSharedCarrier(wasmOptions);
    const fullHello = {
        supportedProtocols: hello?.supportedProtocols ?? [PROTOCOL_VERSION],
        contractBuildHash: hello?.contractBuildHash ?? CONTRACT_BUILD_HASH,
        hostPlatform: hello?.hostPlatform ?? 'wasm',
        ...(hello?.requestedCapabilities !== undefined
            ? { requestedCapabilities: hello.requestedCapabilities }
            : {}),
    };
    const raw = carrier.negotiate(JSON.stringify(fullHello));
    if (!raw.ok) {
        throw RavzError.fromWire(raw.error);
    }
    return JSON.parse(raw.json);
}
export class RavzCoreEditor {
    handleId;
    store;
    storeCtrl;
    carrier;
    services;
    finalizerToken = {};
    nextBatchCounter = 1;
    isDisposedFlag = false;
    /** @internal */
    constructor(carrier, handleId, initialEvent, services, devHooks) {
        const typedCarrier = carrier;
        this.carrier = typedCarrier;
        this.handleId = handleId;
        this.services = services;
        this.storeCtrl = new CoreStoreController(createInitialSnapshot(initialEvent));
        this.store = this.storeCtrl;
        registerFinalizerBackstop(this, this.finalizerToken, devHooks
            ? { carrier: typedCarrier, handleId, hooks: devHooks }
            : { carrier: typedCarrier, handleId });
    }
    get isDisposed() {
        return this.isDisposedFlag;
    }
    callBatch(requests, options) {
        for (const r of requests) {
            validateRequestStrings(r);
        }
        const batchId = options?.batchId ?? `core-b-${this.nextBatchCounter++}`;
        const envelope = {
            protocol: PROTOCOL_VERSION,
            batchId,
            onError: options?.onError ?? 'stop',
            ...(options?.timestampMs !== undefined
                ? { hostInfo: { timestampMs: options.timestampMs } }
                : {}),
            requests,
        };
        this.carrier.setActiveCallbacks(this.services);
        const raw = this.carrier.call(this.handleId, JSON.stringify(envelope));
        this.carrier.setActiveCallbacks(undefined);
        if (!raw.ok) {
            throw RavzError.fromWire(raw.error);
        }
        const batchRes = JSON.parse(raw.json);
        if (batchRes.envelopeError) {
            throw RavzError.fromWire(batchRes.envelopeError);
        }
        this.storeCtrl.commitBatch(batchRes.events, batchRes.slices, batchRes.sliceFlags);
        return batchRes;
    }
    /**
     * Dispatches a single typed command in exactly ONE boundary crossing (`BND-018`).
     * Ordinary command rejections return `{ status: 'not_applicable' | 'rejected' }` without throwing (§13.5);
     * lifecycle, fault, and protocol errors throw `RavzError`.
     */
    dispatch(command) {
        if (this.storeCtrl.isNotifying) {
            // Queue reentrant store-listener dispatch until after current notification pass (§13.6, ADR-B09)
            this.storeCtrl.enqueueDuringNotify(() => {
                this.dispatch(command);
            });
            return { status: 'not_applicable', reason: 'queued_during_store_notification' };
        }
        const batchRes = this.callBatch([{ kind: 'command', payload: command }]);
        return mapSingleOutcome(batchRes.results[0], batchRes.events);
    }
    /** Dispatches a single platform-neutral input intent in ONE boundary crossing (`BND-018`). */
    dispatchIntent(intent) {
        const batchRes = this.callBatch([{ kind: 'intent', payload: intent }]);
        return mapSingleOutcome(batchRes.results[0], batchRes.events);
    }
    /** Moves caret along visual layout via host geometry callback (`§9.1`, `BND-019`). */
    moveCaretLayout(direction) {
        const batchRes = this.callBatch([{ kind: 'move_caret_layout', payload: { direction } }]);
        return mapSingleOutcome(batchRes.results[0], batchRes.events);
    }
    /** Executes multiple requests as one atomic all-or-nothing transaction (`group`, `BND-009`). */
    transaction(requests) {
        const batchRes = this.callBatch([{ kind: 'group', payload: { requests } }]);
        return mapSingleOutcome(batchRes.results[0], batchRes.events);
    }
    loadDocument(documentJson, mode = 'strict') {
        assertNoLoneSurrogates(documentJson, 'documentJson');
        const res = this.callBatch([{ kind: 'load_document', payload: { documentJson, mode } }]);
        return unwrapSingleOk(res.results[0]);
    }
    replaceDocument(documentJson, mode = 'strict') {
        assertNoLoneSurrogates(documentJson, 'documentJson');
        const res = this.callBatch([{ kind: 'replace_document', payload: { documentJson, mode } }]);
        return unwrapSingleOk(res.results[0]);
    }
    exportDocument(includeFingerprint = false) {
        const res = this.callBatch([
            { kind: 'export_document', payload: { includeFingerprint } },
        ]);
        return unwrapSingleOk(res.results[0]);
    }
    resyncSnapshot() {
        const res = this.callBatch([{ kind: 'query_snapshot' }]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Registers an extension manifest idempotently on a non-schema-contributing post-create path (`§15.2`). */
    registerExtension(ext) {
        const manifest = normalizeExtensionEntry(ext, 'registerExtension.manifest');
        const res = this.callBatch([{ kind: 'register_extension', payload: { manifest } }]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Activates one extension or all resolved extensions when `extensionId` is omitted (`§8.1`). */
    activateExtension(extensionId) {
        const res = this.callBatch([
            {
                kind: 'activate_extension',
                payload: extensionId !== undefined ? { extensionId } : {},
            },
        ]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Deactivates an active extension cleanly (`EXT-015` if non-optional dependents are active). */
    deactivateExtension(extensionId) {
        const res = this.callBatch([{ kind: 'deactivate_extension', payload: { extensionId } }]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Terminal disposal of an inactive or faulted extension (`§8.1`). */
    disposeExtension(extensionId) {
        const res = this.callBatch([{ kind: 'dispose_extension', payload: { extensionId } }]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Explicitly clears quarantine and re-activates a faulted extension (`§10.4`). */
    reenableExtension(extensionId) {
        const res = this.callBatch([{ kind: 'reenable_extension', payload: { extensionId } }]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Dispatches an extension command (`T1` template or `T2` host handler) in ONE crossing (`§9.2`). */
    executeExtensionCommand(commandId, args) {
        assertNoLoneSurrogates(commandId, 'commandId');
        const batchRes = this.callBatch([
            {
                kind: 'ext_command',
                payload: args !== undefined ? { commandId, args } : { commandId },
            },
        ]);
        return mapSingleOutcome(batchRes.results[0], batchRes.events);
    }
    /** Queries extension statuses, topological order, schema fingerprint, and structured diagnostics (`§15.1`). */
    queryExtensions() {
        const res = this.callBatch([{ kind: 'query_extensions', payload: {} }]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Queries plain-data toolbar/menu/slash UI items with live `enabled`/`active`/`shortcutHint` (`§9.5`). */
    queryUiItems(options) {
        const res = this.callBatch([
            {
                kind: 'query_ui_items',
                payload: {
                    ...(options?.kind !== undefined ? { kind: options.kind } : {}),
                    ...(options?.platform !== undefined ? { platform: options.platform } : {}),
                },
            },
        ]);
        return unwrapSingleOk(res.results[0]);
    }
    /** Resolves a normalized shortcut chord (or two-stroke sequence) against active extension keymaps (`§9.3`). */
    resolveKeymap(chord, previousChord) {
        const res = this.callBatch([
            {
                kind: 'resolve_keymap',
                payload: previousChord !== undefined ? { chord, previousChord } : { chord },
            },
        ]);
        return unwrapSingleOk(res.results[0]);
    }
    drain() {
        const raw = this.carrier.drain(this.handleId);
        if (!raw.ok) {
            throw RavzError.fromWire(raw.error);
        }
        const parsed = JSON.parse(raw.json);
        return parsed.events;
    }
    /** Deterministic idempotent disposal (`BND-006`, `BND-020`). */
    dispose() {
        unregisterFinalizerBackstop(this.finalizerToken);
        this.storeCtrl.dispose();
        if (this.isDisposedFlag) {
            // Still forward to carrier so double-dispose idempotency is exercised end-to-end when live
            if (!this.carrier.isTrapped) {
                this.carrier.dispose(this.handleId);
            }
            return;
        }
        this.isDisposedFlag = true;
        if (!this.carrier.isTrapped) {
            const raw = this.carrier.dispose(this.handleId);
            if (!raw.ok) {
                throw RavzError.fromWire(raw.error);
            }
        }
    }
    [symDispose]() {
        this.dispose();
    }
}
function mapSingleOutcome(r, events) {
    if (r.status === 'ok') {
        return { status: 'applied', data: r.data, events };
    }
    if (r.status === 'not_applicable') {
        return { status: 'not_applicable', reason: r.data.reason };
    }
    if (r.status === 'rejected') {
        return { status: 'rejected', error: RavzError.fromWire(r.error) };
    }
    if (r.status === 'error') {
        throw RavzError.fromWire(r.error);
    }
    return { status: 'not_applicable', reason: 'skipped' };
}
function unwrapSingleOk(r) {
    if (r.status === 'ok')
        return r.data;
    if (r.status === 'rejected' || r.status === 'error') {
        throw RavzError.fromWire(r.error);
    }
    throw new RavzError('INVALID_ARGUMENT', 'semantic', 'Request was not applicable');
}
export async function createEditor(options) {
    if (options?.documentJson !== undefined) {
        assertNoLoneSurrogates(options.documentJson, 'CreateConfig.documentJson');
    }
    const carrier = options?.carrier ??
        (await getOrInitSharedCarrier(options?.wasm));
    // Verify protocol & contractBuildHash negotiation before first create (`BND-015`)
    const neg = carrier.negotiate(JSON.stringify({
        supportedProtocols: [PROTOCOL_VERSION],
        contractBuildHash: CONTRACT_BUILD_HASH,
        hostPlatform: 'wasm',
    }));
    if (!neg.ok) {
        throw RavzError.fromWire(neg.error);
    }
    const normalizedExts = options?.extensions?.map((e, idx) => normalizeExtensionEntry(e, `CreateConfig.extensions[${idx}]`));
    const wireCfg = {
        protocol: PROTOCOL_VERSION,
        ...(options?.documentJson !== undefined ? { documentJson: options.documentJson } : {}),
        ...(options?.documentBytesBase64 !== undefined
            ? { documentBytesBase64: options.documentBytesBase64 }
            : {}),
        ...(options?.loadMode !== undefined ? { loadMode: options.loadMode } : {}),
        ...(options?.offsetUnit !== undefined ? { offsetUnit: options.offsetUnit } : {}),
        ...(options?.themeMode !== undefined ? { themeMode: options.themeMode } : {}),
        ...(options?.editorMode !== undefined ? { editorMode: options.editorMode } : {}),
        ...(options?.seed !== undefined ? { seed: options.seed } : {}),
        ...(options?.initialClockMs !== undefined ? { initialClockMs: options.initialClockMs } : {}),
        ...(options?.enableInputRules !== undefined
            ? { enableInputRules: options.enableInputRules }
            : {}),
        ...(options?.limits !== undefined ? { limits: options.limits } : {}),
        ...(normalizedExts !== undefined ? { extensions: normalizedExts } : {}),
        ...(options?.conflictPolicy !== undefined ? { conflictPolicy: options.conflictPolicy } : {}),
        ...(options?.extensionPlatform !== undefined
            ? { extensionPlatform: options.extensionPlatform }
            : {}),
        ...(options?.includeBuiltinDogfood !== undefined
            ? { includeBuiltinDogfood: options.includeBuiltinDogfood }
            : {}),
        ...(options?.preserveUnknownBlocks !== undefined
            ? { preserveUnknownBlocks: options.preserveUnknownBlocks }
            : {}),
    };
    const mergedServices = options?.extensionHandlers
        ? createExtensionHandlerCallbacks(options.extensionHandlers, options.services)
        : options?.services;
    carrier.setActiveCallbacks(mergedServices);
    const raw = carrier.create(JSON.stringify(wireCfg), {
        hasGeometry: Boolean(mergedServices?.onGeometry),
        hasNotify: Boolean(mergedServices?.onNotify),
        hasEntropy: Boolean(mergedServices?.onEntropy),
        hasExtensionHandlers: Boolean(mergedServices?.onExtensionHandler || mergedServices?.onExtensionIdentity),
    });
    carrier.setActiveCallbacks(undefined);
    if (!raw.ok) {
        throw RavzError.fromWire(raw.error);
    }
    const created = JSON.parse(raw.json);
    return new RavzCoreEditor(carrier, created.handle, created.initialEvent, mergedServices, options?.devHooks);
}
