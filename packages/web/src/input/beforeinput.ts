/**
 * W3C Input Events Level 2 `beforeinput` Translation Table (`@ravz/web/src/input/beforeinput.ts`, §7.2, ADR-W08).
 *
 * Implements Policy `P1` (synchronous `preventDefault()`, translate to engine intent/command, render patches)
 * across all non-composition input classes, while deferring non-cancelable `insertCompositionText` to
 * `CompositionController` (`Policy P2`, `WEB-004`).
 * Unknown `inputType` values are canceled synchronously and reported with `WEB-013`.
 */

import {
  commands,
  intents,
  type RavzCoreEditor,
  type WirePosition,
} from '@ravz/core';
import { isInsideIslandBoundary } from '../islands/host';
import type { DomRenderer } from '../renderer/dom-renderer';
import { mapDomPointToEnginePosition } from '../selection/mapping';
import type { ClipboardCodecRegistry } from './clipboard';
import { extractAndDeliverFiles, type FileIntakeHandler } from './files';

export interface BeforeInputControllerOptions {
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly renderer: DomRenderer;
  readonly clipboard: ClipboardCodecRegistry;
  readonly isReadOnly: () => boolean;
  readonly isComposing: () => boolean;
  readonly didCompositionJustCommit: () => boolean;
  readonly onFiles?: FileIntakeHandler | undefined;
  readonly onDiagnostic?: ((code: string, detail: string) => void) | undefined;
  readonly onCommandAnnounce?: ((commandName: string) => void) | undefined;
  readonly onAfterCommit: () => void;
  readonly trackListener?: ((label: string) => () => void) | undefined;
}

interface MappedTargetRange {
  readonly start: WirePosition;
  readonly end: WirePosition;
}

function resolveEventTargetRange(
  ev: InputEvent,
  renderer: DomRenderer,
  surfaceEl: HTMLElement,
): MappedTargetRange | null {
  if (typeof ev.getTargetRanges !== 'function') return null;
  const ranges = ev.getTargetRanges();
  if (!ranges || ranges.length === 0) return null;
  const r = ranges[0]!;
  const start = mapDomPointToEnginePosition(
    { node: r.startContainer, offset: r.startOffset },
    renderer.index,
    surfaceEl,
  );
  const end = mapDomPointToEnginePosition(
    { node: r.endContainer, offset: r.endOffset },
    renderer.index,
    surfaceEl,
  );
  if (!start || !end) return null;
  return { start, end };
}

function selectTargetRangeIfCrossesOrDiffers(
  editor: RavzCoreEditor,
  range: MappedTargetRange | null,
): void {
  if (!range) return;
  const isCollapsed =
    range.start.blockId === range.end.blockId &&
    range.start.offset.value === range.end.offset.value;
  if (isCollapsed) return;
  editor.callBatch([
    {
      kind: 'set_selection',
      payload: {
        selection: { kind: 'range', anchor: range.start, focus: range.end },
        normalizeGrapheme: true,
      },
    },
  ]);
}

export function attachBeforeInputController(opts: BeforeInputControllerOptions): () => void {
  const { surfaceEl, editor, renderer, clipboard } = opts;

  const onBeforeInput = (ev: InputEvent): void => {
    if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) {
      return;
    }

    const inputType = ev.inputType;

    // Composition inputs are owned transiently by `CompositionController` (`Policy P2`, `WEB-004`)
    if (
      inputType === 'insertCompositionText' ||
      inputType === 'deleteCompositionText' ||
      inputType === 'insertFromComposition'
    ) {
      if (opts.didCompositionJustCommit() && ev.cancelable) {
        // Suppress duplicate trailing composition input after `compositionend`
        ev.preventDefault();
      }
      return;
    }

    if (opts.isComposing() || ev.isComposing) {
      return;
    }

    if (opts.isReadOnly()) {
      if (ev.cancelable) {
        ev.preventDefault();
      }
      return;
    }

    const targetRange = resolveEventTargetRange(ev, renderer, surfaceEl);

    switch (inputType) {
      case 'insertText': {
        if (ev.cancelable) ev.preventDefault();
        const text = ev.data ?? '';
        if (text.length === 0) return;
        if (
          targetRange &&
          targetRange.start.blockId === targetRange.end.blockId &&
          targetRange.start.offset.value !== targetRange.end.offset.value
        ) {
          editor.dispatchIntent(
            intents.replaceRange(
              targetRange.start.blockId,
              targetRange.start.offset,
              targetRange.end.offset,
              text,
            ),
          );
        } else {
          selectTargetRangeIfCrossesOrDiffers(editor, targetRange);
          editor.dispatchIntent(intents.insertText(text));
        }
        opts.onAfterCommit();
        return;
      }

      case 'insertReplacementText': {
        // Spell-check & autocorrect replacement (`§7.2`, `§7.8`)
        if (ev.cancelable) ev.preventDefault();
        const replacement =
          ev.data ?? ev.dataTransfer?.getData('text/plain') ?? '';
        if (targetRange && targetRange.start.blockId === targetRange.end.blockId) {
          editor.dispatchIntent(
            intents.replaceRange(
              targetRange.start.blockId,
              targetRange.start.offset,
              targetRange.end.offset,
              replacement,
            ),
          );
        } else {
          selectTargetRangeIfCrossesOrDiffers(editor, targetRange);
          editor.dispatchIntent(intents.insertText(replacement));
        }
        opts.onAfterCommit();
        return;
      }

      case 'insertParagraph': {
        if (ev.cancelable) ev.preventDefault();
        selectTargetRangeIfCrossesOrDiffers(editor, targetRange);
        editor.dispatchIntent(intents.insertParagraph());
        opts.onAfterCommit();
        return;
      }

      case 'insertLineBreak': {
        if (ev.cancelable) ev.preventDefault();
        selectTargetRangeIfCrossesOrDiffers(editor, targetRange);
        editor.dispatchIntent(intents.insertHardBreak());
        opts.onAfterCommit();
        return;
      }

      case 'deleteContentBackward':
      case 'deleteContent': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatchIntent(intents.deleteBackward('grapheme'));
        opts.onAfterCommit();
        return;
      }

      case 'deleteContentForward': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatchIntent(intents.deleteForward('grapheme'));
        opts.onAfterCommit();
        return;
      }

      case 'deleteWordBackward': {
        if (ev.cancelable) ev.preventDefault();
        if (
          targetRange &&
          targetRange.start.blockId === targetRange.end.blockId &&
          targetRange.start.offset.value !== targetRange.end.offset.value
        ) {
          editor.dispatchIntent(
            intents.replaceRange(targetRange.start.blockId, targetRange.start.offset, targetRange.end.offset, ''),
          );
        } else {
          editor.dispatchIntent(intents.deleteBackward('word'));
        }
        opts.onAfterCommit();
        return;
      }

      case 'deleteWordForward': {
        if (ev.cancelable) ev.preventDefault();
        if (
          targetRange &&
          targetRange.start.blockId === targetRange.end.blockId &&
          targetRange.start.offset.value !== targetRange.end.offset.value
        ) {
          editor.dispatchIntent(
            intents.replaceRange(targetRange.start.blockId, targetRange.start.offset, targetRange.end.offset, ''),
          );
        } else {
          editor.dispatchIntent(intents.deleteForward('word'));
        }
        opts.onAfterCommit();
        return;
      }

      case 'deleteSoftLineBackward':
      case 'deleteHardLineBackward': {
        if (ev.cancelable) ev.preventDefault();
        if (
          targetRange &&
          targetRange.start.blockId === targetRange.end.blockId &&
          targetRange.start.offset.value !== targetRange.end.offset.value
        ) {
          editor.dispatchIntent(
            intents.replaceRange(targetRange.start.blockId, targetRange.start.offset, targetRange.end.offset, ''),
          );
        } else {
          editor.dispatchIntent(intents.deleteBackward('line'));
        }
        opts.onAfterCommit();
        return;
      }

      case 'deleteSoftLineForward':
      case 'deleteHardLineForward': {
        if (ev.cancelable) ev.preventDefault();
        if (
          targetRange &&
          targetRange.start.blockId === targetRange.end.blockId &&
          targetRange.start.offset.value !== targetRange.end.offset.value
        ) {
          editor.dispatchIntent(
            intents.replaceRange(targetRange.start.blockId, targetRange.start.offset, targetRange.end.offset, ''),
          );
        } else {
          editor.dispatchIntent(intents.deleteForward('line'));
        }
        opts.onAfterCommit();
        return;
      }

      case 'deleteByCut':
      case 'deleteByDrag': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatch(commands.deleteBackward());
        opts.onAfterCommit();
        return;
      }

      case 'insertFromPaste':
      case 'insertFromPasteAsQuotation':
      case 'insertFromYank':
      case 'insertFromDrop': {
        if (ev.cancelable) ev.preventDefault();
        if (extractAndDeliverFiles(ev.dataTransfer, 'paste', targetRange?.start ?? null, opts.onFiles, opts.onDiagnostic)) {
          return;
        }
        if (ev.dataTransfer) {
          const decoded = clipboard.decodeFromDataTransfer(ev.dataTransfer, opts.onDiagnostic);
          if (decoded) {
            editor.dispatchIntent(decoded);
            opts.onAfterCommit();
            return;
          }
        }
        if (typeof ev.data === 'string' && ev.data.length > 0) {
          editor.dispatchIntent(intents.pastePlainText(ev.data));
          opts.onAfterCommit();
        }
        return;
      }

      // Native undo/redo (from browser Edit menu, touch shake/three-finger undo, etc.) is NEVER allowed to run (`§2.5`, `§7.2`)
      case 'historyUndo': {
        if (ev.cancelable) ev.preventDefault();
        const out = editor.dispatch(commands.undo());
        if (out.status === 'applied') {
          opts.onCommandAnnounce?.('Undo');
          opts.onAfterCommit();
        }
        return;
      }

      case 'historyRedo': {
        if (ev.cancelable) ev.preventDefault();
        const out = editor.dispatch(commands.redo());
        if (out.status === 'applied') {
          opts.onCommandAnnounce?.('Redo');
          opts.onAfterCommit();
        }
        return;
      }

      case 'formatBold': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatch(commands.toggleMark('bold'));
        opts.onCommandAnnounce?.('Bold');
        opts.onAfterCommit();
        return;
      }

      case 'formatItalic': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatch(commands.toggleMark('italic'));
        opts.onCommandAnnounce?.('Italic');
        opts.onAfterCommit();
        return;
      }

      case 'formatUnderline': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatch(commands.toggleMark('underline'));
        opts.onCommandAnnounce?.('Underline');
        opts.onAfterCommit();
        return;
      }

      case 'formatStrikeThrough': {
        if (ev.cancelable) ev.preventDefault();
        editor.dispatch(commands.toggleMark('strikethrough'));
        opts.onCommandAnnounce?.('Strikethrough');
        opts.onAfterCommit();
        return;
      }

      default: {
        // Unknown or unsupported `inputType`: cancel synchronously and emit `WEB-013` (`§7.2`)
        if (ev.cancelable) {
          ev.preventDefault();
        }
        opts.onDiagnostic?.('WEB-013', `Unsupported InputEvent.inputType '${inputType}' canceled`);
      }
    }
  };

  surfaceEl.addEventListener('beforeinput', onBeforeInput);
  const rel = opts.trackListener?.('surface:beforeinput') ?? (() => {});

  return () => {
    surfaceEl.removeEventListener('beforeinput', onBeforeInput);
    rel();
  };
}
