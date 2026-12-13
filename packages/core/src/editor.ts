/**
 * Framework-free `@ravz/core` editor lifecycle & narrow-protocol client (`§13.4`, `ADR-B01`).
 */

import type {
  RavzWasmCarrier,
  WasmHostCallbacks,
  WasmInitOptions,
} from '@ravz/wasm';
import { assertNoLoneSurrogates, RavzError } from './errors';
import { createInitialSnapshot } from './events';
import {
  assertSafeManifestValue,
  createExtensionHandlerCallbacks,
  type CoreHostCallbacks,
  type ExtensionDefinition,
  type ExtensionHandlerPort,
} from './extensions';
import {
  CONTRACT_BUILD_HASH,
  PROTOCOL_VERSION,
  type BatchEnvelope,
  type BatchFailurePolicy,
  type BatchResultWire,
  type BoundaryEventWire,
  type CommandPayload,
  type CoreHello,
  type CreateConfig,
  type ExtensionKeymapPlatform,
  type ExtensionQueryResultWire,
  type HostHello,
  type IntentPayload,
  type KeymapResolveResultWire,
  type LoadMode,
  type ProtocolRequest,
  type RequestResultWire,
  type UiItemsQueryResultWire,
} from './generated/protocol';
import {
  getOrInitSharedCarrier,
  registerFinalizerBackstop,
  unregisterFinalizerBackstop,
  type LeakBackstopHooks,
} from './internal/carrier_registry';
import { CoreStoreController, type RavzExternalStore } from './store';

const symDispose: symbol =
  (Symbol as unknown as { dispose?: symbol }).dispose ?? Symbol.for('Symbol.dispose');

export interface CoreWasmLoadOptions {
  readonly wasmBytes?: Uint8Array | ArrayBuffer;
  readonly wasmUrl?: string | URL;
  readonly fetchImpl?: (input: string | URL) => Promise<{
    readonly ok: boolean;
    readonly status: number;
    readonly headers?: { get(name: string): string | null };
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

function normalizeExtensionEntry(
  ext: ExtensionDefinition | Record<string, unknown> | string,
  label: string,
): Record<string, unknown> | string {
  if (typeof ext === 'string') {
    assertNoLoneSurrogates(ext, label);
    return ext;
  }
  if (
    typeof ext === 'object' &&
    ext !== null &&
    'manifestJson' in ext &&
    'manifest' in ext &&
    typeof (ext as ExtensionDefinition).manifestJson === 'string'
  ) {
    return (ext as ExtensionDefinition).manifest as unknown as Record<string, unknown>;
  }
  assertSafeManifestValue(ext, label);
  return ext as Record<string, unknown>;
}

export type CommandDispatchOutcome =
  | { readonly status: 'applied'; readonly data: Record<string, unknown>; readonly events: readonly BoundaryEventWire[] }
  | { readonly status: 'not_applicable'; readonly reason: string }
  | { readonly status: 'rejected'; readonly error: RavzError };

function validateRequestStrings(req: ProtocolRequest): void {
  if (req.kind === 'command') {
    if (req.payload.name === 'InsertText') {
      assertNoLoneSurrogates(req.payload.text, 'Command.InsertText.text');
    } else if (req.payload.name === 'ApplyLink') {
      assertNoLoneSurrogates(req.payload.href, 'Command.ApplyLink.href');
    } else if (req.payload.name === 'UpdateBlockContent') {
      assertNoLoneSurrogates(req.payload.plainText, 'Command.UpdateBlockContent.plainText');
    }
  } else if (req.kind === 'intent') {
    if (req.payload.intentKind === 'insert_text' || req.payload.intentKind === 'paste_plain_text') {
      assertNoLoneSurrogates(req.payload.text, 'Intent.text');
    } else if (req.payload.intentKind === 'paste_slice') {
      assertNoLoneSurrogates(req.payload.sliceJson, 'Intent.paste_slice.sliceJson');
    } else if (req.payload.intentKind === 'replace_range') {
      assertNoLoneSurrogates(req.payload.text, 'Intent.replace_range.text');
    } else if (req.payload.intentKind === 'commit_composition') {
      assertNoLoneSurrogates(req.payload.finalText, 'Intent.commit_composition.finalText');
    }
  } else if (req.kind === 'group') {
    for (const sub of req.payload.requests) {
      validateRequestStrings(sub);
    }
  }
}

export async function negotiate(
  hello?: Partial<HostHello>,
  wasmOptions?: CoreWasmLoadOptions,
): Promise<CoreHello> {
  const carrier = await getOrInitSharedCarrier(wasmOptions as WasmInitOptions | undefined);
  const fullHello: HostHello = {
    supportedProtocols: hello?.supportedProtocols ?? [PROTOCOL_VERSION],
    contractBuildHash: hello?.contractBuildHash ?? CONTRACT_BUILD_HASH,
    hostPlatform: hello?.hostPlatform ?? 'wasm',
    ...(hello?.requestedCapabilities !== undefined
      ? { requestedCapabilities: hello.requestedCapabilities }
      : {}),
  };
  const raw = carrier.negotiate(JSON.stringify(fullHello));
  if (!raw.ok) {
    throw RavzError.fromWire(raw.error as Parameters<typeof RavzError.fromWire>[0]);
  }
  return JSON.parse(raw.json) as CoreHello;
}

export class RavzCoreEditor {
  public readonly handleId: string;
  public readonly store: RavzExternalStore;
  private readonly storeCtrl: CoreStoreController;
  private readonly carrier: RavzWasmCarrier;
  private readonly services: WasmHostCallbacks | undefined;
  private readonly finalizerToken = {};
  private nextBatchCounter = 1;
  private isDisposedFlag = false;

  /** @internal */
  public constructor(
    carrier: unknown,
    handleId: string,
    initialEvent: BoundaryEventWire,
    services: CoreHostCallbacks | undefined,
    devHooks: CoreLeakDiagnosticsHooks | undefined,
  ) {
    const typedCarrier = carrier as RavzWasmCarrier;
    this.carrier = typedCarrier;
    this.handleId = handleId;
    this.services = services as WasmHostCallbacks | undefined;
    this.storeCtrl = new CoreStoreController(createInitialSnapshot(initialEvent));
    this.store = this.storeCtrl;
    registerFinalizerBackstop(
      this,
      this.finalizerToken,
      devHooks
        ? { carrier: typedCarrier, handleId, hooks: devHooks as LeakBackstopHooks }
        : { carrier: typedCarrier, handleId },
    );
  }

  public get isDisposed(): boolean {
    return this.isDisposedFlag;
  }

  public callBatch(
    requests: readonly ProtocolRequest[],
    options?: { batchId?: string; onError?: BatchFailurePolicy; timestampMs?: string },
  ): BatchResultWire {
    for (const r of requests) {
      validateRequestStrings(r);
    }
    const batchId = options?.batchId ?? `core-b-${this.nextBatchCounter++}`;
    const envelope: BatchEnvelope = {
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
      throw RavzError.fromWire(raw.error as Parameters<typeof RavzError.fromWire>[0]);
    }
    const batchRes = JSON.parse(raw.json) as BatchResultWire;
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
  public dispatch(command: CommandPayload): CommandDispatchOutcome {
    if (this.storeCtrl.isNotifying) {
      // Queue reentrant store-listener dispatch until after current notification pass (§13.6, ADR-B09)
      this.storeCtrl.enqueueDuringNotify(() => {
        this.dispatch(command);
      });
      return { status: 'not_applicable', reason: 'queued_during_store_notification' };
    }
    const batchRes = this.callBatch([{ kind: 'command', payload: command }]);
    return mapSingleOutcome(batchRes.results[0]!, batchRes.events);
  }

  /** Dispatches a single platform-neutral input intent in ONE boundary crossing (`BND-018`). */
  public dispatchIntent(intent: IntentPayload): CommandDispatchOutcome {
    const batchRes = this.callBatch([{ kind: 'intent', payload: intent }]);
    return mapSingleOutcome(batchRes.results[0]!, batchRes.events);
  }

  /** Moves caret along visual layout via host geometry callback (`§9.1`, `BND-019`). */
  public moveCaretLayout(direction: 'up' | 'down' | 'left' | 'right' | 'lineStart' | 'lineEnd'): CommandDispatchOutcome {
    const batchRes = this.callBatch([{ kind: 'move_caret_layout', payload: { direction } }]);
    return mapSingleOutcome(batchRes.results[0]!, batchRes.events);
  }

  /** Executes multiple requests as one atomic all-or-nothing transaction (`group`, `BND-009`). */
  public transaction(requests: readonly ProtocolRequest[]): CommandDispatchOutcome {
    const batchRes = this.callBatch([{ kind: 'group', payload: { requests } }]);
    return mapSingleOutcome(batchRes.results[0]!, batchRes.events);
  }

  public loadDocument(documentJson: string, mode: LoadMode = 'strict'): Record<string, unknown> {
    assertNoLoneSurrogates(documentJson, 'documentJson');
    const res = this.callBatch([{ kind: 'load_document', payload: { documentJson, mode } }]);
    return unwrapSingleOk(res.results[0]!);
  }

  public replaceDocument(documentJson: string, mode: LoadMode = 'strict'): Record<string, unknown> {
    assertNoLoneSurrogates(documentJson, 'documentJson');
    const res = this.callBatch([{ kind: 'replace_document', payload: { documentJson, mode } }]);
    return unwrapSingleOk(res.results[0]!);
  }

  public exportDocument(includeFingerprint = false): {
    readonly documentJson: string;
    readonly revision: string;
    readonly fingerprint?: string;
  } {
    const res = this.callBatch([
      { kind: 'export_document', payload: { includeFingerprint } },
    ]);
    return unwrapSingleOk(res.results[0]!) as {
      documentJson: string;
      revision: string;
      fingerprint?: string;
    };
  }

  /** Exports the active selection as both canonical Ravz DocumentSlice JSON and plain text (`ADR-W08`, Finding M3). */
  public exportSelection(): {
    readonly isEmpty: boolean;
    readonly plainText: string;
    readonly sliceJson: string;
  } {
    const res = this.callBatch([{ kind: 'query_state', payload: { slices: ['selectionSlice'] } }]);
    const raw = unwrapSingleOk(res.results[0]!) as {
      readonly selectionSlice?: {
        readonly isEmpty: boolean;
        readonly plainText: string;
        readonly sliceJson: string;
      };
    };
    return raw.selectionSlice ?? { isEmpty: true, plainText: '', sliceJson: '' };
  }

  public resyncSnapshot(): Record<string, unknown> {
    const res = this.callBatch([{ kind: 'query_snapshot' }]);
    return unwrapSingleOk(res.results[0]!);
  }

  /** Registers an extension manifest idempotently on a non-schema-contributing post-create path (`§15.2`). */
  public registerExtension(
    ext: ExtensionDefinition | Record<string, unknown> | string,
  ): Record<string, unknown> {
    const manifest = normalizeExtensionEntry(ext, 'registerExtension.manifest');
    const res = this.callBatch([{ kind: 'register_extension', payload: { manifest } }]);
    return unwrapSingleOk(res.results[0]!);
  }

  /** Activates one extension or all resolved extensions when `extensionId` is omitted (`§8.1`). */
  public activateExtension(extensionId?: string): Record<string, unknown> {
    const res = this.callBatch([
      {
        kind: 'activate_extension',
        payload: extensionId !== undefined ? { extensionId } : {},
      },
    ]);
    return unwrapSingleOk(res.results[0]!);
  }

  /** Deactivates an active extension cleanly (`EXT-015` if non-optional dependents are active). */
  public deactivateExtension(extensionId: string): Record<string, unknown> {
    const res = this.callBatch([{ kind: 'deactivate_extension', payload: { extensionId } }]);
    return unwrapSingleOk(res.results[0]!);
  }

  /** Terminal disposal of an inactive or faulted extension (`§8.1`). */
  public disposeExtension(extensionId: string): Record<string, unknown> {
    const res = this.callBatch([{ kind: 'dispose_extension', payload: { extensionId } }]);
    return unwrapSingleOk(res.results[0]!);
  }

  /** Explicitly clears quarantine and re-activates a faulted extension (`§10.4`). */
  public reenableExtension(extensionId: string): Record<string, unknown> {
    const res = this.callBatch([{ kind: 'reenable_extension', payload: { extensionId } }]);
    return unwrapSingleOk(res.results[0]!);
  }

  /** Dispatches an extension command (`T1` template or `T2` host handler) in ONE crossing (`§9.2`). */
  public executeExtensionCommand(
    commandId: string,
    args?: Record<string, unknown>,
  ): CommandDispatchOutcome {
    assertNoLoneSurrogates(commandId, 'commandId');
    const batchRes = this.callBatch([
      {
        kind: 'ext_command',
        payload: args !== undefined ? { commandId, args } : { commandId },
      },
    ]);
    return mapSingleOutcome(batchRes.results[0]!, batchRes.events);
  }

  /** Queries extension statuses, topological order, schema fingerprint, and structured diagnostics (`§15.1`). */
  public queryExtensions(): ExtensionQueryResultWire {
    const res = this.callBatch([{ kind: 'query_extensions', payload: {} }]);
    return unwrapSingleOk(res.results[0]!) as unknown as ExtensionQueryResultWire;
  }

  /** Queries plain-data toolbar/menu/slash UI items with live `enabled`/`active`/`shortcutHint` (`§9.5`). */
  public queryUiItems(options?: {
    readonly kind?: string;
    readonly platform?: ExtensionKeymapPlatform;
  }): UiItemsQueryResultWire {
    const res = this.callBatch([{ kind: 'query_ui_items', payload: {} }]);
    const wire = unwrapSingleOk(res.results[0]!) as unknown as UiItemsQueryResultWire;
    if (options?.kind !== undefined) {
      return { items: wire.items.filter((it) => it.kind === options.kind) };
    }
    return wire;
  }

  /** Resolves a normalized shortcut chord (or two-stroke sequence) against active extension keymaps (`§9.3`). */
  public resolveKeymap(
    chord: string,
    previousChord?: string | null,
    platform?: ExtensionKeymapPlatform,
  ): KeymapResolveResultWire {
    const strokes =
      previousChord !== undefined && previousChord !== null
        ? [parseChordToStroke(previousChord, platform), parseChordToStroke(chord, platform)]
        : [parseChordToStroke(chord, platform)];
    const res = this.callBatch([
      {
        kind: 'resolve_keymap',
        payload: {
          strokes,
          ...(platform !== undefined ? { platform } : {}),
        },
      },
    ]);
    return unwrapSingleOk(res.results[0]!) as unknown as KeymapResolveResultWire;
  }

  public drain(): readonly BoundaryEventWire[] {
    const raw = this.carrier.drain(this.handleId);
    if (!raw.ok) {
      throw RavzError.fromWire(raw.error as Parameters<typeof RavzError.fromWire>[0]);
    }
    const parsed = JSON.parse(raw.json) as { events: BoundaryEventWire[] };
    return parsed.events;
  }

  /** Deterministic idempotent disposal (`BND-006`, `BND-020`). */
  public dispose(): void {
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
        throw RavzError.fromWire(raw.error as Parameters<typeof RavzError.fromWire>[0]);
      }
    }
  }

  public [symDispose](): void {
    this.dispose();
  }
}

function parseChordToStroke(
  chord: string,
  platform: ExtensionKeymapPlatform | undefined,
): {
  readonly key: string;
  readonly ctrl: boolean;
  readonly meta: boolean;
  readonly alt: boolean;
  readonly shift: boolean;
} {
  const parts = chord
    .split(/[+-]/)
    .map((p) => p.trim())
    .filter((p) => p.length > 0);
  let ctrl = false;
  let meta = false;
  let alt = false;
  let shift = false;
  let key = '';
  const isApple = platform === 'apple';
  for (let i = 0; i < parts.length; i++) {
    const token = parts[i]!;
    const lower = token.toLowerCase();
    if (i < parts.length - 1) {
      if (lower === 'mod') {
        if (isApple) meta = true;
        else ctrl = true;
        continue;
      }
      if (lower === 'ctrl' || lower === 'control') {
        ctrl = true;
        continue;
      }
      if (lower === 'meta' || lower === 'cmd' || lower === 'command') {
        meta = true;
        continue;
      }
      if (lower === 'alt' || lower === 'option') {
        alt = true;
        continue;
      }
      if (lower === 'shift') {
        shift = true;
        continue;
      }
    }
    key = token.length === 1 ? token.toLowerCase() : lower;
  }
  return { key, ctrl, meta, alt, shift };
}

function mapSingleOutcome(
  r: RequestResultWire,
  events: readonly BoundaryEventWire[],
): CommandDispatchOutcome {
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

function unwrapSingleOk(r: RequestResultWire): Record<string, unknown> {
  if (r.status === 'ok') return r.data;
  if (r.status === 'rejected' || r.status === 'error') {
    throw RavzError.fromWire(r.error);
  }
  throw new RavzError('INVALID_ARGUMENT', 'semantic', 'Request was not applicable');
}

export async function createEditor(options?: CreateCoreEditorOptions): Promise<RavzCoreEditor> {
  if (options?.documentJson !== undefined) {
    assertNoLoneSurrogates(options.documentJson, 'CreateConfig.documentJson');
  }
  const carrier =
    (options?.carrier as RavzWasmCarrier | undefined) ??
    (await getOrInitSharedCarrier(options?.wasm as WasmInitOptions | undefined));

  // Verify protocol & contractBuildHash negotiation before first create (`BND-015`)
  const neg = carrier.negotiate(
    JSON.stringify({
      supportedProtocols: [PROTOCOL_VERSION],
      contractBuildHash: CONTRACT_BUILD_HASH,
      hostPlatform: 'wasm',
    }),
  );
  if (!neg.ok) {
    throw RavzError.fromWire(neg.error as Parameters<typeof RavzError.fromWire>[0]);
  }

  const normalizedExts = options?.extensions?.map((e, idx) =>
    normalizeExtensionEntry(e, `CreateConfig.extensions[${idx}]`),
  );

  const wireCfg: CreateConfig = {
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

  const mergedServices: CoreHostCallbacks | undefined = options?.extensionHandlers
    ? createExtensionHandlerCallbacks(options.extensionHandlers, options.services)
    : options?.services;

  carrier.setActiveCallbacks(mergedServices as WasmHostCallbacks | undefined);
  const raw = carrier.create(JSON.stringify(wireCfg), {
    hasGeometry: Boolean(mergedServices?.onGeometry),
    hasNotify: Boolean(mergedServices?.onNotify),
    hasEntropy: Boolean(mergedServices?.onEntropy),
    hasExtensionHandlers: Boolean(
      mergedServices?.onExtensionHandler || mergedServices?.onExtensionIdentity,
    ),
  });
  carrier.setActiveCallbacks(undefined);

  if (!raw.ok) {
    throw RavzError.fromWire(raw.error as Parameters<typeof RavzError.fromWire>[0]);
  }
  const created = JSON.parse(raw.json) as {
    handle: string;
    initialEvent: BoundaryEventWire;
  };
  return new RavzCoreEditor(
    carrier,
    created.handle,
    created.initialEvent,
    mergedServices,
    options?.devHooks,
  );
}

/**
 * Starts fetching and compiling the shared WASM carrier early (`Phase 7 §11.5`).
 * Safe to call multiple times; subsequent calls reuse the shared carrier promise.
 * @public
 */
export async function preloadWasm(options?: CoreWasmLoadOptions): Promise<void> {
  await getOrInitSharedCarrier(options as WasmInitOptions | undefined);
}
