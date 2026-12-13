/**
 * Text Drag-and-Drop & External Drop Handler (`@ravz/web/src/input/dnd.ts`, §7.6).
 *
 * - Intra-surface drag-move executes as one atomic `editor.transaction(...)` (delete source + insert at drop target).
 * - External drops pass through `ClipboardCodecRegistry` or `FileIntake` seam.
 * - `Escape` cancels active drag session cleanly.
 */

import { commands, type RavzCoreEditor, type WireSelection } from '@ravz/core';
import type { WebGeometryPort } from '../geometry/port';
import { isInsideIslandBoundary } from '../islands/host';
import type { ClipboardCodecRegistry } from './clipboard';
import { extractAndDeliverFiles, type FileIntakeHandler } from './files';

/** MIME type used by block-handle drag-and-drop delegation (`Phase 7 §10.9`). @public */
export const RAVZ_BLOCK_DRAG_MIME = 'application/x-ravz-block-id' as const;

export interface DragDropControllerOptions {
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly geometry: WebGeometryPort;
  readonly clipboard: ClipboardCodecRegistry;
  readonly isReadOnly: () => boolean;
  readonly getSelection: () => WireSelection;
  readonly onFiles?: FileIntakeHandler | undefined;
  readonly trackListener?: ((label: string) => () => void) | undefined;
  readonly onDiagnostic?: ((code: string, detail: string) => void) | undefined;
  readonly onAfterCommit?: (() => void) | undefined;
}

export function attachDragDropController(opts: DragDropControllerOptions): () => void {
  const { surfaceEl, editor, geometry, clipboard } = opts;
  let internalDragSourceSelection: WireSelection | null = null;
  let cancelledByEscape = false;
  const releases: Array<() => void> = [];

  const bind = <K extends keyof HTMLElementEventMap>(
    type: K,
    fn: (ev: HTMLElementEventMap[K]) => void,
  ): void => {
    surfaceEl.addEventListener(type, fn);
    const rel = opts.trackListener?.(`surface:${type}`) ?? (() => {});
    releases.push(() => {
      surfaceEl.removeEventListener(type, fn);
      rel();
    });
  };

  bind('dragstart', (ev: DragEvent) => {
    if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
    cancelledByEscape = false;
    const exported = editor.exportSelection();
    if (exported.isEmpty || !ev.dataTransfer) {
      internalDragSourceSelection = null;
      return;
    }
    internalDragSourceSelection = opts.getSelection();
    clipboard.writeToDataTransfer(ev.dataTransfer, exported, opts.onDiagnostic);
    ev.dataTransfer.effectAllowed = opts.isReadOnly() ? 'copy' : 'copyMove';
  });

  bind('dragover', (ev: DragEvent) => {
    if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
    if (opts.isReadOnly() || cancelledByEscape) return;
    ev.preventDefault();
    if (ev.dataTransfer) {
      ev.dataTransfer.dropEffect = internalDragSourceSelection ? 'move' : 'copy';
    }
  });

  bind('keydown', (ev: KeyboardEvent) => {
    if (ev.key === 'Escape' && internalDragSourceSelection !== null) {
      cancelledByEscape = true;
      internalDragSourceSelection = null;
    }
  });

  bind('dragend', () => {
    internalDragSourceSelection = null;
    cancelledByEscape = false;
  });

  bind('drop', (ev: DragEvent) => {
    if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
    ev.preventDefault();
    if (opts.isReadOnly() || cancelledByEscape) {
      internalDragSourceSelection = null;
      return;
    }

    const hit = geometry.hitTest(ev.clientX, ev.clientY);
    const dropPos = hit ? hit.position : null;

    if (extractAndDeliverFiles(ev.dataTransfer, 'drop', dropPos, opts.onFiles, opts.onDiagnostic)) {
      internalDragSourceSelection = null;
      return;
    }

    if (!ev.dataTransfer) {
      internalDragSourceSelection = null;
      return;
    }

    // Delegated block-handle drag-reorder (`Phase 7 §10.9`): translates drop target into MoveBlock
    const draggedBlockId = ev.dataTransfer.getData(RAVZ_BLOCK_DRAG_MIME).trim();
    if (draggedBlockId.length > 0) {
      internalDragSourceSelection = null;
      const targetBlockId = geometry.blockIdAtPoint(ev.clientX, ev.clientY);
      if (targetBlockId && targetBlockId !== draggedBlockId) {
        editor.dispatch(commands.moveBlock(draggedBlockId, null, targetBlockId));
        opts.onAfterCommit?.();
      }
      return;
    }

    const pasteIntent = clipboard.decodeFromDataTransfer(ev.dataTransfer, opts.onDiagnostic);
    if (!pasteIntent) {
      internalDragSourceSelection = null;
      return;
    }

    const sourceSel = internalDragSourceSelection;
    internalDragSourceSelection = null;

    if (sourceSel && sourceSel.kind === 'range' && dropPos) {
      // If dropped inside the dragged range itself, treat as no-op
      if (
        sourceSel.anchor.blockId === dropPos.blockId &&
        sourceSel.focus.blockId === dropPos.blockId
      ) {
        const minOff = Math.min(sourceSel.anchor.offset.value, sourceSel.focus.offset.value);
        const maxOff = Math.max(sourceSel.anchor.offset.value, sourceSel.focus.offset.value);
        if (dropPos.offset.value >= minOff && dropPos.offset.value <= maxOff) {
          return;
        }
      }
      // Atomic move transaction: select source -> delete -> set drop caret -> paste
      editor.transaction([
        { kind: 'set_selection', payload: { selection: sourceSel, normalizeGrapheme: true } },
        { kind: 'command', payload: commands.deleteBackward() },
        {
          kind: 'set_selection',
          payload: { selection: { kind: 'collapsed', position: dropPos }, normalizeGrapheme: true },
        },
        { kind: 'intent', payload: pasteIntent },
      ]);
      opts.onAfterCommit?.();
      return;
    }

    if (dropPos) {
      editor.transaction([
        {
          kind: 'set_selection',
          payload: { selection: { kind: 'collapsed', position: dropPos }, normalizeGrapheme: true },
        },
        { kind: 'intent', payload: pasteIntent },
      ]);
    } else {
      editor.dispatchIntent(pasteIntent);
    }
    opts.onAfterCommit?.();
  });

  return () => {
    for (const r of releases) r();
    releases.length = 0;
  };
}
