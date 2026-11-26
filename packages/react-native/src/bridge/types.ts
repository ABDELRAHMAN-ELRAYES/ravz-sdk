import type { EditorModeName } from '../types/wire';

/** Maximum payload size permitted for commands, intents, or clipboard crossing JSI (`4 MiB`). */
export const MAX_BRIDGE_PAYLOAD_BYTES = 4 * 1024 * 1024;
export const MAX_DOCUMENT_LOAD_BYTES = 32 * 1024 * 1024;

export interface RavzNativeEditorHandle {
  destroy(): void;
  getStateSnapshot(): string;
  loadSerialized(docJson: string): string;
  validateSerialized?(docJson: string): string;
  setClockMs?(nowMs: number): void;
  exportSerialized(): string;
  dispatchCommand(cmdJson: string): string;
  dispatchIntent(intentJson: string): string;
  setSelection(selJson: string): string;
  setMode(modeCode: number): string;
  undo(): string;
  redo(): string;
  canExecute(cmdJson: string): boolean;
  extractSlice(): string;
}

export interface RavzNativeHost {
  abiVersion(): number;
  extensionAbiVersion?(): number;
  createEditor(configJson?: string, manifestJson?: string): RavzNativeEditorHandle;
}

export interface CreateNativeBridgeOptions {
  seed?: number | undefined;
  emptyDocument?: boolean | undefined;
  historyMaxEntries?: number | undefined;
  historyMaxBytes?: number | undefined;
  coalesceWindowMs?: number | undefined;
  manualClockMs?: number | undefined;
  mode?: EditorModeName | undefined;
  compositionConflictPolicy?: 'RejectWithConflict' | 'AutoCancel' | undefined;
  unknownBlockPolicy?: 'reject' | 'preserve' | undefined;
  manifestJson?: string | undefined;
  nativeHost?: RavzNativeHost | undefined;
}
