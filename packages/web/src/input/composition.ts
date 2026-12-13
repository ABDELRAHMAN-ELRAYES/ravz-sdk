/**
 * IME Composition Controller (`@ravz/web/src/input/composition.ts`, §7.3, ADR-E05, ADR-W08, WEB-004).
 *
 * Follows the engine's composition state machine:
 * 1. On `compositionstart`, records the replaced range/anchor, notifies the engine via `start_composition`
 *    (deleting any non-collapsed selection first if needed), and locks `composingBlockId` on `DomRenderer` (`WEB-004`).
 * 2. During `compositionupdate`, browser owns composing DOM text; `update_composition` informs the engine
 *    without writing DOM patches or selection inside `composingBlockId`.
 * 3. External store changes arriving mid-composition are held in a bounded FIFO queue (`LIM-WEB-COMPOSITION-QUEUE`).
 * 4. On `compositionend` (or cancel/dispose), commits once via `commit_composition`, unlocks `DomRenderer`,
 *    re-renders from engine `RenderTree`, restores DOM selection, and flushes queued external tasks in order.
 */

import { intents, type RavzCoreEditor, type WireSelection } from '@ravz/core';
import { isInsideIslandBoundary } from '../islands/host';
import type { DomRenderer } from '../renderer/dom-renderer';
import { makeUtf16WirePosition } from '../selection/mapping';

export const MAX_QUEUED_COMPOSITION_UPDATES = 64;

export interface CompositionControllerOptions {
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly renderer: DomRenderer;
  readonly isReadOnly: () => boolean;
  readonly getSelection: () => WireSelection;
  readonly onAfterCommit: () => void;
  readonly trackListener?: ((label: string) => () => void) | undefined;
  readonly onDiagnostic?: ((code: string, detail: string) => void) | undefined;
}

export class CompositionController {
  private readonly opts: CompositionControllerOptions;
  private activeBlockId: string | null = null;
  private justCommittedInTurn = false;
  private disposed = false;
  private readonly queuedAfterComposition: Array<() => void> = [];
  private readonly releases: Array<() => void> = [];

  public constructor(opts: CompositionControllerOptions) {
    this.opts = opts;
    this.attach();
  }

  public get isComposing(): boolean {
    return this.activeBlockId !== null;
  }

  public get justCommittedThisTurn(): boolean {
    return this.justCommittedInTurn;
  }

  public enqueueExternalUpdate(task: () => void): void {
    if (this.queuedAfterComposition.length >= MAX_QUEUED_COMPOSITION_UPDATES) {
      this.opts.onDiagnostic?.(
        'LIM-WEB-COMPOSITION-QUEUE',
        `Composition external update queue exceeded ${MAX_QUEUED_COMPOSITION_UPDATES}`,
      );
      return;
    }
    this.queuedAfterComposition.push(task);
  }

  private attach(): void {
    const { surfaceEl } = this.opts;

    const bind = <K extends keyof HTMLElementEventMap>(
      type: K,
      fn: (ev: HTMLElementEventMap[K]) => void,
    ): void => {
      surfaceEl.addEventListener(type, fn);
      const rel = this.opts.trackListener?.(`surface:${type}`) ?? (() => {});
      this.releases.push(() => {
        surfaceEl.removeEventListener(type, fn);
        rel();
      });
    };

    bind('compositionstart', (ev: CompositionEvent) => {
      if (this.disposed || this.opts.isReadOnly()) return;
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;

      const sel = this.opts.getSelection();
      let blockId: string | null = null;
      let startOffset = 0;

      if (sel.kind === 'collapsed') {
        blockId = sel.position.blockId;
        startOffset = sel.position.offset.value;
      } else if (sel.kind === 'range') {
        // Delete selected range in engine first so `start_composition` anchors cleanly
        this.opts.editor.dispatchIntent(intents.deleteBackward('grapheme'));
        const postSnap = this.opts.editor.store.getSnapshot();
        const postPos = (postSnap.selection as { position?: { blockId?: string; offset?: number | { value?: number } } })
          ?.position;
        blockId = postPos?.blockId ? String(postPos.blockId) : sel.anchor.blockId;
        startOffset =
          typeof postPos?.offset === 'number'
            ? postPos.offset
            : Number(postPos?.offset?.value ?? Math.min(sel.anchor.offset.value, sel.focus.offset.value));
      } else {
        const firstRec = this.opts.renderer.index.values().next().value;
        if (firstRec) {
          blockId = firstRec.blockId;
          startOffset = 0;
        }
      }

      if (!blockId) return;
      this.activeBlockId = blockId;
      this.opts.renderer.setComposingBlock(blockId);

      const pos = makeUtf16WirePosition(blockId, startOffset);
      this.opts.editor.dispatchIntent(intents.startComposition(blockId, pos.offset));
    });

    bind('compositionupdate', (ev: CompositionEvent) => {
      if (this.disposed || !this.activeBlockId) return;
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
      const text = ev.data ?? '';
      this.opts.editor.dispatchIntent(intents.updateComposition(text, text.length));
    });

    bind('compositionend', (ev: CompositionEvent) => {
      if (this.disposed || !this.activeBlockId) return;
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
      const finalText = ev.data ?? '';
      this.finishComposition(finalText, false);
    });
  }

  public cancelIfActive(): void {
    if (!this.activeBlockId) return;
    this.finishComposition('', true);
  }

  private finishComposition(finalText: string, cancelled: boolean): void {
    const composingId = this.activeBlockId;
    if (!composingId) return;

    this.activeBlockId = null;

    // Guard against engines that emit a trailing `insertCompositionText` in the same microtask turn (`ADR-W08 §2.3`)
    this.justCommittedInTurn = true;
    queueMicrotask(() => {
      this.justCommittedInTurn = false;
    });

    try {
      if (cancelled) {
        this.opts.editor.dispatchIntent(intents.cancelComposition());
      } else {
        this.opts.editor.dispatchIntent(intents.commitComposition(finalText));
      }
    } catch {
      // Recover DOM from engine snapshot below
    }

    // Flush composition MutationRecords while composingBlockId is still locked, unlock, and reset DOM (`WEB-001`, `WEB-003`)
    const snap = this.opts.editor.store.getSnapshot();
    this.opts.renderer.finishCompositionAndReset(snap.renderTree);

    // Flush queued external updates in exact arrival order (`§7.3.2`, `§17.6.5`)
    while (!this.disposed && this.queuedAfterComposition.length > 0) {
      const nextTask = this.queuedAfterComposition.shift();
      nextTask?.();
    }

    this.opts.onAfterCommit();
  }

  public dispose(): void {
    if (this.disposed) return;
    if (this.activeBlockId && !this.opts.editor.isDisposed) {
      try {
        this.opts.editor.dispatchIntent(intents.cancelComposition());
      } catch {
        // Ignore if editor already disposed
      }
    }
    this.disposed = true;
    this.activeBlockId = null;
    this.opts.renderer.setComposingBlock(null);
    this.queuedAfterComposition.length = 0;
    for (const r of this.releases) r();
    this.releases.length = 0;
  }
}
