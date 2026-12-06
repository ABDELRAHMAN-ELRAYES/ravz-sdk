/**
 * `@ravz/core` extension authoring, prototype-pollution guard, and T2 host-handler bridge
 * (`Phase 5 §15.2`, `§15.3`, `§19.2`, `ADR-X01`, `ADR-X06`).
 */

import { assertNoLoneSurrogates, RavzError } from './errors';
import { EXTENSION_API_VERSION } from './generated/protocol';

/**
 * Low-level host callback table (`@tier experimental`).
 * Structurally compatible with `@ravz/wasm` without leaking internal package imports into `.d.ts`.
 */
export interface CoreHostCallbacks {
  readonly onEntropy?: (dest: Uint8Array) => void;
  readonly onGeometry?: (query: {
    readonly epoch: string;
    readonly blockId: string;
    readonly offset: number;
    readonly direction: string;
  }) => {
    readonly epoch: string;
    readonly targetBlockId: string;
    readonly targetUtf8Offset: number;
  } | null;
  readonly onNotify?: (handleId: string, revision: string) => void;
  readonly onExtensionIdentity?: (extensionId: string) => string | null | undefined;
  readonly onExtensionHandler?: (requestJson: string) => string;
}

const FORBIDDEN_PROTO_KEYS: ReadonlySet<string> = new Set([
  '__proto__',
  'constructor',
  'prototype',
]);

export interface ExtensionDependencySpec {
  readonly id: string;
  readonly range: string;
  readonly optional?: boolean;
}

export interface ExtensionMetadataSpec {
  readonly displayName?: string;
  readonly description?: string;
  readonly homepage?: string;
}

export interface ExtensionManifestSpec {
  readonly id: string;
  readonly version: string;
  readonly ravzApi?: string;
  readonly priority?: number;
  readonly usesExperimental?: boolean;
  readonly platforms?: readonly string[];
  readonly capabilities?: readonly string[];
  readonly dependencies?: readonly ExtensionDependencySpec[];
  readonly handlers?: readonly string[];
  readonly metadata?: ExtensionMetadataSpec;
  readonly contributes?: Record<string, unknown>;
}

export interface ExtensionDefinition<
  TManifest extends ExtensionManifestSpec = ExtensionManifestSpec,
> {
  readonly id: string;
  readonly version: string;
  readonly manifest: Readonly<TManifest>;
  readonly manifestJson: string;
}

/**
 * Recursively validates an untrusted or caller-supplied extension manifest value in JS before
 * crossing the boundary (`§15.2`, `§19.2`):
 * - rejects `__proto__`, `constructor`, and `prototype` own-properties (`EXT-001`),
 * - rejects functions, symbols, `bigint`, non-finite numbers, and floating-point numbers (`EXT-001`),
 * - rejects lone UTF-16 surrogates (`TXT-INVALID-UTF16-OFFSET` / `EXT-001`),
 * - rejects non-plain prototype chains.
 */
export function assertSafeManifestValue(value: unknown, pathLabel = 'manifest', depth = 0): void {
  if (depth > 32) {
    throw new RavzError('LIM-EXT-DEPTH', 'limit', `${pathLabel}: manifest nesting depth exceeds 32`);
  }
  if (value === null || typeof value === 'boolean') {
    return;
  }
  if (typeof value === 'string') {
    assertNoLoneSurrogates(value, pathLabel);
    if (value.includes('\u0000')) {
      throw new RavzError('EXT-001', 'syntax', `${pathLabel}: NUL byte forbidden in manifest string`);
    }
    return;
  }
  if (typeof value === 'number') {
    if (!Number.isFinite(value) || !Number.isInteger(value)) {
      throw new RavzError(
        'EXT-001',
        'syntax',
        `${pathLabel}: floating-point or non-finite numbers are forbidden in extension manifests`,
      );
    }
    return;
  }
  if (Array.isArray(value)) {
    for (let i = 0; i < value.length; i++) {
      assertSafeManifestValue(value[i], `${pathLabel}[${i}]`, depth + 1);
    }
    return;
  }
  if (typeof value === 'object') {
    const proto = Object.getPrototypeOf(value);
    if (proto !== Object.prototype && proto !== null) {
      throw new RavzError(
        'EXT-001',
        'syntax',
        `${pathLabel}: manifest objects must be plain JSON objects`,
      );
    }
    if (Object.getOwnPropertySymbols(value).length > 0) {
      throw new RavzError('EXT-001', 'syntax', `${pathLabel}: Symbol keys forbidden in manifest`);
    }
    for (const key of Object.getOwnPropertyNames(value)) {
      if (FORBIDDEN_PROTO_KEYS.has(key)) {
        throw new RavzError(
          'EXT-001',
          'security',
          `${pathLabel}: prototype-pollution key '${key}' is forbidden`,
        );
      }
      assertNoLoneSurrogates(key, `${pathLabel}.${key}`);
      const propVal = (value as Record<string, unknown>)[key];
      if (propVal !== undefined) {
        assertSafeManifestValue(propVal, `${pathLabel}.${key}`, depth + 1);
      }
    }
    return;
  }
  throw new RavzError(
    'EXT-001',
    'syntax',
    `${pathLabel}: unsupported JS value of type '${typeof value}' in declarative manifest`,
  );
}

/**
 * Validates and freezes a declarative (`T1`) or hybrid (`T1` + `T2` handler-named) extension
 * manifest (`Phase 5 §15.2`, `@tier stable`).
 */
export function defineExtension<TManifest extends ExtensionManifestSpec>(
  spec: TManifest,
): ExtensionDefinition<TManifest> {
  if (typeof spec !== 'object' || spec === null || Array.isArray(spec)) {
    throw new RavzError('EXT-001', 'syntax', 'defineExtension expects a plain manifest object');
  }
  const normalized = {
    ...spec,
    ravzApi: spec.ravzApi ?? `^${EXTENSION_API_VERSION}`,
  } as TManifest;
  assertSafeManifestValue(normalized, 'manifest');
  if (typeof normalized.id !== 'string' || normalized.id.length === 0) {
    throw new RavzError('EXT-002', 'semantic', 'manifest.id must be a non-empty string');
  }
  if (typeof normalized.version !== 'string' || normalized.version.length === 0) {
    throw new RavzError('EXT-001', 'syntax', 'manifest.version must be a non-empty SemVer string');
  }
  const manifestJson = JSON.stringify(normalized);
  return Object.freeze({
    id: normalized.id,
    version: normalized.version,
    manifest: Object.freeze({ ...normalized }),
    manifestJson,
  });
}

// ---------------------------------------------------------------------------
// Experimental T2 Host Handler Port (`@tier experimental`, Phase 5 §9.2, §15.2)
// ---------------------------------------------------------------------------

export type ExtensionProposedOp =
  | { readonly op: 'insert_text_at_cursor'; readonly text: string }
  | {
      readonly op: 'insert_block_after_cursor';
      readonly blockType: string;
      readonly text?: string;
      readonly properties?: Record<string, unknown>;
    }
  | { readonly op: 'update_focused_block_properties'; readonly patch: Record<string, unknown> }
  | {
      readonly op: 'change_focused_block_type';
      readonly newType: string;
      readonly properties?: Record<string, unknown>;
    }
  | {
      readonly op: 'insert_inline_atom_at_cursor';
      readonly kind: string;
      readonly attrs?: Record<string, string | number | boolean>;
    };

export interface ExtensionCommandContext {
  readonly extensionId: string;
  readonly commandId: string;
  readonly handlerName: string;
  readonly args: Record<string, unknown>;
  readonly revision: string;
  readonly blockCount: number;
  readonly focusedBlockId: string | null;
  readonly focusedOffsetUtf8: number | null;
  readonly focusedBlockText: string | null;
}

export interface ExtensionCommitEvent {
  readonly extensionId: string;
  readonly handlerName: string;
  readonly revision: string;
  readonly touchedBlockCount: number;
  readonly selectionChanged: boolean;
  readonly originExtension: string | null;
}

export interface ExtensionDecorationsRequest {
  readonly extensionId: string;
  readonly handlerName: string;
  readonly blockCount: number;
  readonly firstBlockId: string | null;
  readonly firstBlockLenUtf8: number;
}

export interface ExtensionDecorationItem {
  readonly id?: string;
  readonly blockId: string;
  readonly start: number;
  readonly end: number;
  readonly kind?: string;
  readonly priority?: number;
}

export type ExtensionCommandHandlerOutcome =
  | { readonly status: 'propose'; readonly ops: readonly ExtensionProposedOp[]; readonly elapsedUs?: number }
  | { readonly status: 'not_applicable'; readonly elapsedUs?: number }
  | {
      readonly status: 'rejected';
      readonly reasonCode?: string;
      readonly message: string;
      readonly elapsedUs?: number;
    };

export interface ExtensionHandlerPort {
  readonly identity: string;
  readonly invokeCommand?: (
    handlerName: string,
    ctx: ExtensionCommandContext,
  ) => ExtensionCommandHandlerOutcome;
  readonly onEvent?: (handlerName: string, event: ExtensionCommitEvent) => void;
  readonly provideDecorations?: (
    handlerName: string,
    req: ExtensionDecorationsRequest,
  ) => readonly ExtensionDecorationItem[];
}

/**
 * Adapts a map of `extensionId -> ExtensionHandlerPort` into `WasmHostCallbacks` (`@tier experimental`).
 */
export function createExtensionHandlerCallbacks(
  ports: Readonly<Record<string, ExtensionHandlerPort>>,
  extraCallbacks?: Omit<CoreHostCallbacks, 'onExtensionIdentity' | 'onExtensionHandler'>,
): CoreHostCallbacks {
  return {
    ...extraCallbacks,
    onExtensionIdentity(extensionId: string): string | null {
      const port = Object.prototype.hasOwnProperty.call(ports, extensionId)
        ? ports[extensionId]
        : undefined;
      return port ? port.identity : null;
    },
    onExtensionHandler(requestJson: string): string {
      const req = JSON.parse(requestJson) as Record<string, unknown>;
      const extId = String(req.extensionId ?? '');
      const handlerName = String(req.handlerName ?? '');
      const kind = String(req.kind ?? '');
      const port = Object.prototype.hasOwnProperty.call(ports, extId) ? ports[extId] : undefined;
      if (!port) {
        return JSON.stringify({
          status: 'fault',
          faultKind: 'threw',
          detail: `missing ExtensionHandlerPort for '${extId}'`,
          elapsedUs: 5,
        });
      }
      if (kind === 'command') {
        if (!port.invokeCommand) {
          return JSON.stringify({
            status: 'fault',
            faultKind: 'threw',
            detail: `extension '${extId}' registered no invokeCommand handler`,
            elapsedUs: 5,
          });
        }
        const out = port.invokeCommand(handlerName, {
          extensionId: extId,
          commandId: String(req.commandId ?? ''),
          handlerName,
          args: (req.args as Record<string, unknown> | undefined) ?? {},
          revision: String(req.revision ?? '0'),
          blockCount: Number(req.blockCount ?? 0),
          focusedBlockId: (req.focusedBlockId as string | null) ?? null,
          focusedOffsetUtf8:
            typeof req.focusedOffsetUtf8 === 'number' ? req.focusedOffsetUtf8 : null,
          focusedBlockText: (req.focusedBlockText as string | null) ?? null,
        });
        return JSON.stringify({
          ...out,
          elapsedUs: out.elapsedUs ?? 20,
        });
      }
      if (kind === 'event') {
        port.onEvent?.(handlerName, {
          extensionId: extId,
          handlerName,
          revision: String(req.revision ?? '0'),
          touchedBlockCount: Number(req.touchedBlockCount ?? 0),
          selectionChanged: Boolean(req.selectionChanged),
          originExtension: (req.originExtension as string | null) ?? null,
        });
        return JSON.stringify({ status: 'ok', elapsedUs: 15 });
      }
      if (kind === 'decorations') {
        const items =
          port.provideDecorations?.(handlerName, {
            extensionId: extId,
            handlerName,
            blockCount: Number(req.blockCount ?? 0),
            firstBlockId: (req.firstBlockId as string | null) ?? null,
            firstBlockLenUtf8: Number(req.firstBlockLenUtf8 ?? 0),
          }) ?? [];
        return JSON.stringify({ status: 'ok', items, elapsedUs: 20 });
      }
      return JSON.stringify({
        status: 'fault',
        faultKind: 'threw',
        detail: `unknown handler call kind '${kind}'`,
        elapsedUs: 5,
      });
    },
  };
}

/**
 * Cross-binding Standard Test Handler Pack (`Phase 5 §15.3`, `@tier internal` — conformance & fault testing).
 */
export function createStandardTestHandlerPackCallbacks(options?: {
  readonly identity?: string;
  readonly onCommitObserved?: (event: ExtensionCommitEvent) => void;
  readonly attemptReentrantDispatch?: () => void;
}): CoreHostCallbacks {
  const identity = options?.identity ?? 'standard-test-handler-pack-v1';
  return {
    onExtensionIdentity(): string {
      return identity;
    },
    onExtensionHandler(requestJson: string): string {
      const req = JSON.parse(requestJson) as Record<string, unknown>;
      const extId = String(req.extensionId ?? '');
      const handlerName = String(req.handlerName ?? '');
      const kind = String(req.kind ?? '');

      if (kind === 'command') {
        const args = (req.args as Record<string, unknown> | undefined) ?? {};
        switch (handlerName) {
          case 'echo_insert': {
            const suffix = typeof args.text === 'string' ? args.text : 'ok';
            return JSON.stringify({
              status: 'propose',
              ops: [{ op: 'insert_text_at_cursor', text: `echo:${suffix}` }],
              elapsedUs: 25,
            });
          }
          case 'insert_custom_block': {
            const blockType =
              typeof args.blockType === 'string' ? args.blockType : 'test.pack.callout';
            const text = typeof args.text === 'string' ? args.text : 'Pack block';
            return JSON.stringify({
              status: 'propose',
              ops: [{ op: 'insert_block_after_cursor', blockType, text, properties: {} }],
              elapsedUs: 35,
            });
          }
          case 'throw_error':
          case 'panic_now': {
            // Deliberately throw real JS Error to prove @ravz/wasm catches exceptions before WASM frame!
            throw new Error('simulated handler error');
          }
          case 'invalid_empty_proposal':
            return JSON.stringify({ status: 'propose', ops: [], elapsedUs: 15 });
          case 'invalid_unknown_block':
            return JSON.stringify({
              status: 'propose',
              ops: [
                {
                  op: 'insert_block_after_cursor',
                  blockType: 'nonexistent.missing_block',
                  text: '',
                  properties: {},
                },
              ],
              elapsedUs: 15,
            });
          case 'slow_over_budget':
            return JSON.stringify({
              status: 'propose',
              ops: [{ op: 'insert_text_at_cursor', text: 'slow' }],
              elapsedUs: 50_000,
            });
          case 'reentrant_dispatch': {
            if (options?.attemptReentrantDispatch) {
              // Live re-entry attempt: throws RavzError('REENTRANT_CALL'), caught by @ravz/wasm -> faultKind: 'reentrant' -> EXT-016!
              options.attemptReentrantDispatch();
            }
            return JSON.stringify({
              status: 'fault',
              faultKind: 'reentrant',
              detail: 'REENTRANT_CALL',
              elapsedUs: 12,
            });
          }
          case 'not_applicable':
            return JSON.stringify({ status: 'not_applicable', elapsedUs: 5 });
          case 'reject_with_reason':
            return JSON.stringify({
              status: 'rejected',
              reasonCode: `${extId}.rejected`,
              message: 'handler rejected execution',
              elapsedUs: 8,
            });
          default:
            throw new Error(`unknown test handler '${handlerName}'`);
        }
      }

      if (kind === 'event') {
        if (handlerName === 'observe_commits') {
          options?.onCommitObserved?.({
            extensionId: extId,
            handlerName,
            revision: String(req.revision ?? '0'),
            touchedBlockCount: Number(req.touchedBlockCount ?? 0),
            selectionChanged: Boolean(req.selectionChanged),
            originExtension: (req.originExtension as string | null) ?? null,
          });
          return JSON.stringify({ status: 'ok', elapsedUs: 15 });
        }
        if (handlerName === 'throw_on_event') {
          throw new Error('simulated event observer error');
        }
        return JSON.stringify({ status: 'ok', elapsedUs: 5 });
      }

      if (kind === 'decorations') {
        if (handlerName === 'provide_sample_decorations') {
          const firstBlockId = (req.firstBlockId as string | null) ?? null;
          const firstLen = Number(req.firstBlockLenUtf8 ?? 0);
          const end = Math.min(firstLen, 5);
          const items =
            firstBlockId && end > 0
              ? [
                  {
                    id: '900001',
                    blockId: firstBlockId,
                    start: 0,
                    end,
                    kind: 'ext.sample_highlight',
                    priority: 10,
                  },
                ]
              : [];
          return JSON.stringify({ status: 'ok', items, elapsedUs: 20 });
        }
        if (handlerName === 'throw_decorations') {
          throw new Error('simulated decoration provider error');
        }
        return JSON.stringify({ status: 'ok', items: [], elapsedUs: 5 });
      }

      throw new Error(`unknown handler kind '${kind}'`);
    },
  };
}
