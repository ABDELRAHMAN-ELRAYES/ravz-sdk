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
  CONTRACT_BUILD_HASH,
  PROTOCOL_VERSION,
  type BatchEnvelope,
  type BatchFailurePolicy,
  type BatchResultWire,
  type BoundaryEventWire,
  type CommandPayload,
  type CoreHello,
  type CreateConfig,
  type HostHello,
  type IntentPayload,
  type LoadMode,
  type ProtocolRequest,
  type RequestResultWire,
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

export interface CreateCoreEditorOptions extends Omit<CreateConfig, 'protocol'> {
  readonly wasm?: WasmInitOptions;
  readonly carrier?: RavzWasmCarrier;
  readonly services?: WasmHostCallbacks;
  readonly devHooks?: LeakBackstopHooks;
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
  wasmOptions?: WasmInitOptions,
): Promise<CoreHello> {
  const carrier = await getOrInitSharedCarrier(wasmOptions);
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

  public constructor(
    carrier: RavzWasmCarrier,
    handleId: string,
    initialEvent: BoundaryEventWire,
    services: WasmHostCallbacks | undefined,
    devHooks: LeakBackstopHooks | undefined,
  ) {
    this.carrier = carrier;
    this.handleId = handleId;
    this.services = services;
    this.storeCtrl = new CoreStoreController(createInitialSnapshot(initialEvent));
    this.store = this.storeCtrl;
    registerFinalizerBackstop(
      this,
      this.finalizerToken,
      devHooks ? { carrier, handleId, hooks: devHooks } : { carrier, handleId },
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

  public resyncSnapshot(): Record<string, unknown> {
    const res = this.callBatch([{ kind: 'query_snapshot' }]);
    return unwrapSingleOk(res.results[0]!);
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
  const carrier = options?.carrier ?? (await getOrInitSharedCarrier(options?.wasm));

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
    ...(options?.extensions !== undefined ? { extensions: options.extensions } : {}),
  };

  carrier.setActiveCallbacks(options?.services);
  const raw = carrier.create(JSON.stringify(wireCfg), {
    hasGeometry: Boolean(options?.services?.onGeometry),
    hasNotify: Boolean(options?.services?.onNotify),
    hasEntropy: Boolean(options?.services?.onEntropy),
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
    options?.services,
    options?.devHooks,
  );
}
