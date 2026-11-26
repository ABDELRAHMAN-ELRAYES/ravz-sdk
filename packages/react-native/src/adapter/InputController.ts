import type { EditorStore } from '../store/EditorStore';
import type { NativeBridgeClient } from '../bridge/NativeBridge';
import type { KeymapResolver } from '../public/keymap';
import type {
  BlockIdString,
  ChangeSetSnapshot,
  CommandInput,
  InputIntentInput,
  SelectionInput,
} from '../types/wire';
import { buildUtf16SelectionInput } from './SelectionCoordinator';
import { computeMinimalUtf16Diff } from './utf16Diff';

export { computeMinimalUtf16Diff } from './utf16Diff';

export interface KeyPressEventLike {
  readonly key: string;
  readonly shiftKey?: boolean | undefined;
  readonly metaKey?: boolean | undefined;
  readonly ctrlKey?: boolean | undefined;
  readonly altKey?: boolean | undefined;
}

export interface NativeTextInputHandlers {
  readonly onFocus: () => void;
  readonly onBlur: () => void;
  readonly onChangeText: (nextText: string) => void;
  readonly onSelectionChange: (startUtf16: number, endUtf16: number) => void;
  readonly onKeyPress: (event: KeyPressEventLike) => boolean;
  readonly onCompositionStart: (offsetUtf16?: number) => void;
  readonly onCompositionUpdate: (text: string, selectionUtf16?: number) => void;
  readonly onCompositionEnd: (finalText: string) => void;
  readonly onCompositionCancel: () => void;
}

/**
 * Platform input & IME adapter coordinating `INP-002` active composition locks and
 * `INP-003` loop-guarded UTF-16 selection sync (`ADR-R01`, `ADR-R03`, `ADR-R04`).
 */
export class EditorInputAdapter {
  private readonly bridge: NativeBridgeClient;
  private readonly store: EditorStore;
  private composingBlockId: BlockIdString | null = null;
  private isApplyingSelectionFromEngine = false;
  private pendingAppliedSelection: {
    blockId: BlockIdString;
    startUtf16: number;
    endUtf16: number;
  } | null = null;
  private suppressedSelectionEchoCount = 0;
  private keymapResolver: KeymapResolver | null = null;

  constructor(
    bridge: NativeBridgeClient,
    store: EditorStore,
    keymapResolver?: KeymapResolver,
  ) {
    this.bridge = bridge;
    this.store = store;
    this.keymapResolver = keymapResolver ?? null;
  }

  setKeymapResolver(resolver: KeymapResolver | null): void {
    this.keymapResolver = resolver;
  }

  /** Returns `true` when `blockId` has an active OS IME composition (`INP-002`). */
  isComposingBlock(blockId: BlockIdString): boolean {
    if (this.composingBlockId === blockId) {
      return true;
    }
    const comp = this.store.getComposition();
    return comp !== null && comp.active && comp.blockId === blockId;
  }

  /**
   * Returns the safe text value to pass to a native text view: while `INP-002` is locked on
   * `blockId`, returns `null` (signaling the view must keep its live OS composing string untouched).
   */
  getLockedValueOrNull(blockId: BlockIdString): string | null {
    if (this.isComposingBlock(blockId)) {
      return null;
    }
    return this.store.getBlock(blockId)?.plainText ?? '';
  }

  getSuppressedSelectionEchoCount(): number {
    return this.suppressedSelectionEchoCount;
  }

  /**
   * Executes an engine selection-applying phase (`INP-003`) so immediate native
   * `onSelectionChange` echoes matching `(blockId, startUtf16, endUtf16)` do not loop back.
   */
  applySelectionFromEngine(blockId: BlockIdString, startUtf16: number, endUtf16: number): void {
    this.isApplyingSelectionFromEngine = true;
    this.pendingAppliedSelection = { blockId, startUtf16, endUtf16 };
  }

  finishEngineSelectionApply(): void {
    this.isApplyingSelectionFromEngine = false;
  }

  private runCommand(cmd: CommandInput): ChangeSetSnapshot {
    const delta = this.bridge.dispatchCommand(cmd);
    this.store.applyDelta(delta);
    this.syncEngineSelectionGuardFromStore();
    return delta.changeSet;
  }

  private runIntent(intent: InputIntentInput): ChangeSetSnapshot {
    const delta = this.bridge.dispatchIntent(intent);
    this.store.applyDelta(delta);
    this.syncEngineSelectionGuardFromStore();
    return delta.changeSet;
  }

  private syncEngineSelectionGuardFromStore(): void {
    const sel = this.store.getSelection();
    if (sel.kind === 'collapsed') {
      this.pendingAppliedSelection = {
        blockId: sel.blockId,
        startUtf16: sel.offsetUtf16,
        endUtf16: sel.offsetUtf16,
      };
    } else if (sel.kind === 'textRange' && sel.anchor.blockId === sel.focus.blockId) {
      this.pendingAppliedSelection = {
        blockId: sel.anchor.blockId,
        startUtf16: Math.min(sel.anchor.offsetUtf16, sel.focus.offsetUtf16),
        endUtf16: Math.max(sel.anchor.offsetUtf16, sel.focus.offsetUtf16),
      };
    } else {
      this.pendingAppliedSelection = null;
    }
  }

  setSelection(selection: SelectionInput): ChangeSetSnapshot {
    const delta = this.bridge.setSelection(selection);
    this.store.applyDelta(delta);
    this.syncEngineSelectionGuardFromStore();
    return delta.changeSet;
  }

  handleNativeSelectionChange(blockId: BlockIdString, startUtf16: number, endUtf16: number): boolean {
    if (this.isComposingBlock(blockId)) {
      return false;
    }
    const lo = Math.min(startUtf16, endUtf16);
    const hi = Math.max(startUtf16, endUtf16);
    if (this.isApplyingSelectionFromEngine) {
      this.suppressedSelectionEchoCount += 1;
      return false;
    }
    if (
      this.pendingAppliedSelection !== null &&
      this.pendingAppliedSelection.blockId === blockId &&
      this.pendingAppliedSelection.startUtf16 === lo &&
      this.pendingAppliedSelection.endUtf16 === hi
    ) {
      this.pendingAppliedSelection = null;
      this.suppressedSelectionEchoCount += 1;
      return false;
    }

    const delta = this.bridge.setSelection(buildUtf16SelectionInput(blockId, startUtf16, endUtf16));
    this.store.applyDelta(delta);
    return true;
  }

  handleNativeTextChange(blockId: BlockIdString, nextText: string): ChangeSetSnapshot | null {
    if (this.isComposingBlock(blockId)) {
      // OS IME controls the candidate span until `onCompositionEnd` commits (`INP-002`).
      return null;
    }
    const current = this.store.getBlock(blockId)?.plainText ?? '';
    if (current === nextText) {
      return null;
    }
    const diff = computeMinimalUtf16Diff(current, nextText);
    return this.runIntent({
      type: 'ReplaceRange',
      blockId,
      startUtf16: diff.startUtf16,
      endUtf16: diff.endUtf16,
      text: diff.insertText,
    });
  }

  startComposition(blockId: BlockIdString, offsetUtf16?: number): ChangeSetSnapshot {
    let off = offsetUtf16;
    if (off === undefined) {
      const sel = this.store.getSelection();
      if (sel.kind === 'collapsed' && sel.blockId === blockId) {
        off = sel.offsetUtf16;
      } else {
        off = this.store.getBlock(blockId)?.utf16Len ?? 0;
      }
    }
    this.composingBlockId = blockId;
    return this.runIntent({
      type: 'StartComposition',
      blockId,
      offsetUtf16: off,
    });
  }

  updateComposition(text: string, selectionUtf16 = text.length): ChangeSetSnapshot {
    return this.runIntent({
      type: 'UpdateComposition',
      text,
      selectionUtf16,
    });
  }

  commitComposition(finalText: string): ChangeSetSnapshot {
    try {
      return this.runIntent({
        type: 'CommitComposition',
        finalText,
      });
    } finally {
      this.composingBlockId = null;
    }
  }

  cancelComposition(): ChangeSetSnapshot {
    try {
      return this.runIntent({ type: 'CancelComposition' });
    } finally {
      this.composingBlockId = null;
    }
  }

  handleKeyPress(blockId: BlockIdString, event: KeyPressEventLike): boolean {
    if (this.isComposingBlock(blockId)) {
      return false;
    }
    if (this.keymapResolver) {
      const mapped = this.keymapResolver.resolve(event);
      if (mapped) {
        this.runCommand(mapped);
        return true;
      }
    }
    const key = event.key;
    const mod = Boolean(event.metaKey || event.ctrlKey);

    if (mod && (key === 'z' || key === 'Z')) {
      const delta = event.shiftKey ? this.bridge.redo() : this.bridge.undo();
      this.store.applyDelta(delta);
      this.syncEngineSelectionGuardFromStore();
      return true;
    }
    if (mod && (key === 'y' || key === 'Y')) {
      const delta = this.bridge.redo();
      this.store.applyDelta(delta);
      this.syncEngineSelectionGuardFromStore();
      return true;
    }

    if (key === 'Enter') {
      if (event.shiftKey) {
        this.runIntent({ type: 'InsertHardBreak' });
      } else {
        this.runIntent({ type: 'InsertParagraph' });
      }
      return true;
    }

    if (key === 'Tab') {
      this.runCommand({
        type: event.shiftKey ? 'OutdentBlock' : 'IndentBlock',
        blockId,
      });
      return true;
    }

    if (key === 'Backspace') {
      const sel = this.store.getSelection();
      if (sel.kind === 'collapsed' && sel.blockId === blockId && sel.offsetUtf16 === 0) {
        this.runIntent({ type: 'DeleteBackward', unit: 'grapheme' });
        return true;
      }
    }

    return false;
  }

  handlersForBlock(blockId: BlockIdString): NativeTextInputHandlers {
    return {
      onFocus: () => {
        const block = this.store.getBlock(blockId);
        if (!block) return;
        const sel = this.store.getSelection();
        if (sel.kind === 'collapsed' && sel.blockId === blockId) return;
        this.setSelection({
          kind: 'collapsed',
          blockId,
          offsetUtf16: block.utf16Len,
        });
      },
      onBlur: () => {
        if (this.composingBlockId === blockId) {
          this.cancelComposition();
        }
      },
      onChangeText: (nextText: string) => {
        this.handleNativeTextChange(blockId, nextText);
      },
      onSelectionChange: (startUtf16: number, endUtf16: number) => {
        this.handleNativeSelectionChange(blockId, startUtf16, endUtf16);
      },
      onKeyPress: (ev: KeyPressEventLike) => this.handleKeyPress(blockId, ev),
      onCompositionStart: (offsetUtf16?: number) => {
        this.startComposition(blockId, offsetUtf16);
      },
      onCompositionUpdate: (text: string, selectionUtf16?: number) => {
        this.updateComposition(text, selectionUtf16);
      },
      onCompositionEnd: (finalText: string) => {
        this.commitComposition(finalText);
      },
      onCompositionCancel: () => {
        this.cancelComposition();
      },
    };
  }
}
