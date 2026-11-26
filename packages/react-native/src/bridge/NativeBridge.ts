import { RavzSdkError } from '../types/wire';
import type {
  CommandInput,
  DeltaPayload,
  DocumentSliceWire,
  EditorModeName,
  FullStateSnapshot,
  InputIntentInput,
  SelectionInput,
  ValidationResult,
} from '../types/wire';
import { assertBoundedPayload, parseNativeError, resolveNativeHost } from './guards';
import {
  MAX_BRIDGE_PAYLOAD_BYTES,
  MAX_DOCUMENT_LOAD_BYTES,
} from './types';
import type {
  CreateNativeBridgeOptions,
  RavzNativeEditorHandle,
  RavzNativeHost,
} from './types';

export { MAX_BRIDGE_PAYLOAD_BYTES, MAX_DOCUMENT_LOAD_BYTES } from './types';
export type {
  CreateNativeBridgeOptions,
  RavzNativeEditorHandle,
  RavzNativeHost,
} from './types';
export { resolveNativeHost } from './guards';

/**
 * Typed synchronous JSI/FFI client hiding all raw handle lifecycles and JSON wire marshaling.
 */
export class NativeBridgeClient {
  private readonly raw: RavzNativeEditorHandle;
  private destroyed = false;

  constructor(options: CreateNativeBridgeOptions = {}) {
    const host = resolveNativeHost(options.nativeHost);
    if (host.abiVersion() !== 1) {
      throw new RavzSdkError(
        'FFI-ABI-MISMATCH',
        `Unsupported FFI ABI version ${host.abiVersion()}; expected 1`,
      );
    }
    if (typeof host.extensionAbiVersion === 'function' && host.extensionAbiVersion() !== 1) {
      throw new RavzSdkError(
        'API-VERSION-MISMATCH',
        `Unsupported extension ABI version ${host.extensionAbiVersion()}; expected 1`,
      );
    }
    const wireCfg: Record<string, unknown> = {};
    if (options.seed !== undefined) wireCfg.seed = options.seed;
    if (options.emptyDocument !== undefined) wireCfg.emptyDocument = options.emptyDocument;
    if (options.historyMaxEntries !== undefined) {
      wireCfg.historyMaxEntries = options.historyMaxEntries;
    }
    if (options.historyMaxBytes !== undefined) wireCfg.historyMaxBytes = options.historyMaxBytes;
    if (options.coalesceWindowMs !== undefined) {
      wireCfg.coalesceWindowMs = options.coalesceWindowMs;
    }
    if (options.manualClockMs !== undefined) wireCfg.manualClockMs = options.manualClockMs;
    if (options.mode !== undefined) wireCfg.mode = options.mode;
    if (options.compositionConflictPolicy !== undefined) {
      wireCfg.compositionConflictPolicy = options.compositionConflictPolicy;
    }
    if (options.unknownBlockPolicy !== undefined) {
      wireCfg.unknownBlockPolicy = options.unknownBlockPolicy;
    }
    try {
      this.raw =
        options.manifestJson !== undefined
          ? host.createEditor(JSON.stringify(wireCfg), options.manifestJson)
          : host.createEditor(JSON.stringify(wireCfg));
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  private assertLive(): void {
    if (this.destroyed) {
      throw new RavzSdkError('JSI-HANDLE-DESTROYED', 'Editor handle has already been destroyed');
    }
  }

  getStateSnapshot(): FullStateSnapshot {
    this.assertLive();
    try {
      return JSON.parse(this.raw.getStateSnapshot()) as FullStateSnapshot;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  loadSerialized(docJson: string): FullStateSnapshot {
    this.assertLive();
    assertBoundedPayload(docJson, MAX_DOCUMENT_LOAD_BYTES);
    try {
      return JSON.parse(this.raw.loadSerialized(docJson)) as FullStateSnapshot;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  validateSerialized(docJson: string): ValidationResult {
    this.assertLive();
    assertBoundedPayload(docJson, MAX_DOCUMENT_LOAD_BYTES);
    if (typeof this.raw.validateSerialized === 'function') {
      try {
        return JSON.parse(this.raw.validateSerialized(docJson)) as ValidationResult;
      } catch (err) {
        const sdkErr = parseNativeError(err);
        return { valid: false, code: sdkErr.code, message: sdkErr.message };
      }
    }
    try {
      const parsed = JSON.parse(docJson) as {
        schemaVersion?: unknown;
        documentId?: unknown;
        blocks?: unknown;
      };
      if (
        typeof parsed !== 'object' ||
        parsed === null ||
        parsed.schemaVersion !== 1 ||
        typeof parsed.documentId !== 'string' ||
        !Array.isArray(parsed.blocks)
      ) {
        return {
          valid: false,
          code: 'SER-MALFORMED-JSON',
          message: 'Document envelope missing valid schemaVersion=1, documentId, or blocks array',
        };
      }
      return {
        valid: true,
        documentId: parsed.documentId,
        blockCount: parsed.blocks.length,
      };
    } catch (err) {
      return {
        valid: false,
        code: 'SER-MALFORMED-JSON',
        message: err instanceof Error ? err.message : String(err),
      };
    }
  }

  setClockMs(nowMs: number): void {
    this.assertLive();
    if (typeof this.raw.setClockMs === 'function') {
      this.raw.setClockMs(nowMs);
    }
  }

  exportSerialized(): string {
    this.assertLive();
    try {
      return this.raw.exportSerialized();
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  dispatchCommand(command: CommandInput): DeltaPayload {
    this.assertLive();
    const wire = JSON.stringify(command);
    assertBoundedPayload(wire, MAX_BRIDGE_PAYLOAD_BYTES);
    try {
      return JSON.parse(this.raw.dispatchCommand(wire)) as DeltaPayload;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  dispatchIntent(intent: InputIntentInput): DeltaPayload {
    this.assertLive();
    const wire = JSON.stringify(intent);
    assertBoundedPayload(wire, MAX_BRIDGE_PAYLOAD_BYTES);
    try {
      return JSON.parse(this.raw.dispatchIntent(wire)) as DeltaPayload;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  setSelection(selection: SelectionInput): DeltaPayload {
    this.assertLive();
    const wire = JSON.stringify(selection);
    assertBoundedPayload(wire, MAX_BRIDGE_PAYLOAD_BYTES);
    try {
      return JSON.parse(this.raw.setSelection(wire)) as DeltaPayload;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  setMode(mode: EditorModeName): DeltaPayload {
    this.assertLive();
    const code = mode === 'readOnly' ? 1 : 0;
    try {
      return JSON.parse(this.raw.setMode(code)) as DeltaPayload;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  undo(): DeltaPayload {
    this.assertLive();
    try {
      return JSON.parse(this.raw.undo()) as DeltaPayload;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  redo(): DeltaPayload {
    this.assertLive();
    try {
      return JSON.parse(this.raw.redo()) as DeltaPayload;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  canExecute(command: CommandInput): boolean {
    this.assertLive();
    const wire = JSON.stringify(command);
    assertBoundedPayload(wire, MAX_BRIDGE_PAYLOAD_BYTES);
    try {
      return this.raw.canExecute(wire);
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  extractSlice(): DocumentSliceWire {
    this.assertLive();
    try {
      return JSON.parse(this.raw.extractSlice()) as DocumentSliceWire;
    } catch (err) {
      throw parseNativeError(err);
    }
  }

  isDestroyed(): boolean {
    return this.destroyed;
  }

  destroy(): void {
    if (!this.destroyed) {
      this.destroyed = true;
      this.raw.destroy();
    }
  }
}
