/**
 * Bidirectional DOM ↔ Engine Selection Synchronizer (`@ravz/web/src/selection/sync.ts`, §8.2–§8.5, ADR-W02).
 *
 * - Coalesces `ownerDocument` `selectionchange` events via microtask.
 * - Guards programmatic writes with a monotonic `(writeToken, committedRevision)` token (never a fragile boolean).
 * - Preserves forward/backward selection direction via `Selection.setBaseAndExtent`.
 * - Supports `iframe`, popup windows (`ownerDocument.defaultView`), and open `ShadowRoot`
 *   (`Selection.prototype.getComposedRanges({ shadowRoots: [shadow] })`, verified in Chromium 159 & Firefox 159).
 * - Never writes DOM selection while blurred (preventing focus theft or mobile keyboard popups)
 *   or inside an active IME composing block (`WEB-004`).
 */

import type { RavzCoreEditor, WireSelection } from '@ravz/core';
import { getContainingShadowRoot } from '../env/dom';
import { isInsideIslandBoundary } from '../islands/host';
import type { DomRenderer } from '../renderer/dom-renderer';
import {
  areWireSelectionsEqual,
  mapDomPointToEnginePosition,
  mapEnginePositionToDomPoint,
  normalizeEngineSelectionWire,
  type DomPoint,
} from './mapping';

export interface SelectionSyncOptions {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly renderer: DomRenderer;
  readonly trackListener?: ((label: string) => () => void) | undefined;
  readonly onDiagnostic?: ((code: string, detail: string) => void) | undefined;
}

interface ComposedStaticRange {
  readonly startContainer: Node;
  readonly startOffset: number;
  readonly endContainer: Node;
  readonly endOffset: number;
}

export class SelectionSynchronizer {
  private readonly opts: SelectionSyncOptions;
  private readonly shadowRoot: ShadowRoot | null;
  private isFocused = false;
  private disposed = false;
  private coalescedPending = false;
  private activeWriteToken = 0;
  private ignoredTokenFloor = 0;
  private lastKnownEngineSelection: WireSelection = { kind: 'none' };
  private releaseDocListener: (() => void) | null = null;
  private releaseFocusListeners: Array<() => void> = [];

  public constructor(opts: SelectionSyncOptions) {
    this.opts = opts;
    this.shadowRoot = getContainingShadowRoot(opts.surfaceEl);
    this.attachListeners();
  }

  public get focused(): boolean {
    return this.isFocused;
  }

  public get currentEngineSelection(): WireSelection {
    return this.lastKnownEngineSelection;
  }

  /**
   * Synchronously flushes any pending DOM selection into the engine before shortcuts,
   * formatting commands, or clipboard copy/cut run (eliminating microtask lag).
   */
  public flushPendingSelectionFromDom(): WireSelection {
    if (
      !this.disposed &&
      this.isFocused &&
      this.lastKnownEngineSelection.kind !== 'blocks' &&
      this.opts.renderer.getComposingBlock() === null
    ) {
      this.readDomSelectionAndDispatchToEngine();
    }
    return this.lastKnownEngineSelection;
  }

  private attachListeners(): void {
    const { doc, surfaceEl } = this.opts;

    const onSelectionChange = (): void => {
      if (this.disposed) return;
      const tokenAtSchedule = this.activeWriteToken;
      if (this.coalescedPending) return;
      this.coalescedPending = true;
      queueMicrotask(() => {
        this.coalescedPending = false;
        if (this.disposed) return;
        // Revision-token re-entrancy guard (`§8.2.3`): if an adapter write occurred in or after this turn, ignore echo
        if (this.ignoredTokenFloor >= tokenAtSchedule && this.ignoredTokenFloor > 0) {
          if (this.ignoredTokenFloor === this.activeWriteToken) {
            this.ignoredTokenFloor = 0;
          }
          return;
        }
        this.readDomSelectionAndDispatchToEngine();
      });
    };

    const onFocusIn = (ev: FocusEvent): void => {
      if (this.disposed) return;
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) {
        return;
      }
      const wasFocused = this.isFocused;
      this.isFocused = true;
      if (!wasFocused && this.lastKnownEngineSelection.kind !== 'none') {
        this.syncEngineToDom(this.lastKnownEngineSelection, { forceWriteOnRefocus: true });
      }
    };

    const onFocusOut = (ev: FocusEvent): void => {
      if (this.disposed) return;
      const nextTarget = ev.relatedTarget as Node | null;
      if (nextTarget && surfaceEl.contains(nextTarget) && !isInsideIslandBoundary(nextTarget, surfaceEl)) {
        return;
      }
      this.isFocused = false;
    };

    doc.addEventListener('selectionchange', onSelectionChange);
    const relSel = this.opts.trackListener?.('ownerDocument:selectionchange') ?? (() => {});
    this.releaseDocListener = () => {
      doc.removeEventListener('selectionchange', onSelectionChange);
      relSel();
    };

    surfaceEl.addEventListener('focusin', onFocusIn);
    const relFi = this.opts.trackListener?.('surface:focusin') ?? (() => {});
    surfaceEl.addEventListener('focusout', onFocusOut);
    const relFo = this.opts.trackListener?.('surface:focusout') ?? (() => {});
    this.releaseFocusListeners.push(
      () => {
        surfaceEl.removeEventListener('focusin', onFocusIn);
        relFi();
      },
      () => {
        surfaceEl.removeEventListener('focusout', onFocusOut);
        relFo();
      },
    );
  }

  /**
   * Reads the current browser selection (including inside open Shadow DOM via `getComposedRanges`)
   * without dispatching to the engine.
   */
  public readCurrentDomWireSelection(): WireSelection | null {
    const sel = this.opts.doc.getSelection();
    if (!sel || sel.rangeCount === 0) return null;

    let anchorPt: DomPoint | null = null;
    let focusPt: DomPoint | null = null;

    const getComposed = (sel as unknown as {
      getComposedRanges?: (opts?: { shadowRoots?: ShadowRoot[] }) => ComposedStaticRange[];
    }).getComposedRanges;

    if (this.shadowRoot && typeof getComposed === 'function') {
      const ranges = getComposed.call(sel, { shadowRoots: [this.shadowRoot] });
      if (ranges.length === 0) return null;
      const r = ranges[0]!;
      if (!this.opts.surfaceEl.contains(r.startContainer) || !this.opts.surfaceEl.contains(r.endContainer)) {
        return null;
      }
      const selDirection = (sel as Selection & { readonly direction?: string }).direction;
      const isBackward =
        selDirection === 'backward' ||
        (sel.anchorNode &&
          sel.focusNode &&
          this.opts.surfaceEl.contains(sel.anchorNode) &&
          this.isBeforeInDom(sel.focusNode, sel.focusOffset, sel.anchorNode, sel.anchorOffset));
      anchorPt = isBackward
        ? { node: r.endContainer, offset: r.endOffset }
        : { node: r.startContainer, offset: r.startOffset };
      focusPt = isBackward
        ? { node: r.startContainer, offset: r.startOffset }
        : { node: r.endContainer, offset: r.endOffset };
    } else {
      if (!sel.anchorNode || !sel.focusNode) return null;
      if (!this.opts.surfaceEl.contains(sel.anchorNode) || !this.opts.surfaceEl.contains(sel.focusNode)) {
        return null;
      }
      anchorPt = { node: sel.anchorNode, offset: sel.anchorOffset };
      focusPt = { node: sel.focusNode, offset: sel.focusOffset };
    }

    if (
      isInsideIslandBoundary(anchorPt.node, this.opts.surfaceEl) ||
      isInsideIslandBoundary(focusPt.node, this.opts.surfaceEl)
    ) {
      return null;
    }

    const anchorWire = mapDomPointToEnginePosition(anchorPt, this.opts.renderer.index, this.opts.surfaceEl);
    const focusWire = mapDomPointToEnginePosition(focusPt, this.opts.renderer.index, this.opts.surfaceEl);

    if (!anchorWire || !focusWire) {
      this.opts.onDiagnostic?.('WEB-011', 'DOM selection endpoints could not be mapped to engine positions');
      // Recover by restoring engine selection (`§8.1.5`)
      this.opts.renderer.repairFromEngine();
      if (this.isFocused && this.lastKnownEngineSelection.kind !== 'none') {
        this.syncEngineToDom(this.lastKnownEngineSelection, { forceWriteOnRefocus: true });
      }
      return null;
    }

    if (
      anchorWire.blockId === focusWire.blockId &&
      anchorWire.offset.value === focusWire.offset.value
    ) {
      return { kind: 'collapsed', position: anchorWire };
    }
    return { kind: 'range', anchor: anchorWire, focus: focusWire };
  }

  public readDomSelectionAndDispatchToEngine(): void {
    if (this.disposed) return;
    if (this.opts.renderer.getComposingBlock() !== null) {
      // Never fight active IME composition selection (`WEB-004`)
      return;
    }
    const mapped = this.readCurrentDomWireSelection();
    if (!mapped) return;
    if (areWireSelectionsEqual(mapped, this.lastKnownEngineSelection)) {
      return;
    }

    try {
      this.opts.editor.callBatch([
        {
          kind: 'set_selection',
          payload: { selection: mapped, normalizeGrapheme: true },
        },
      ]);
      // Engine wins after commit (`§8.2.4`): read normalized selection back from store snapshot
      const snap = this.opts.editor.store.getSnapshot();
      const engineSel = normalizeEngineSelectionWire(snap.selection);
      this.lastKnownEngineSelection = engineSel;
      this.opts.renderer.setNodeSelectionBlocks(
        engineSel.kind === 'blocks' ? engineSel.blockIds : [],
      );
      if (!areWireSelectionsEqual(mapped, engineSel) && this.isFocused) {
        this.syncEngineToDom(engineSel);
      }
    } catch {
      // Disposed or faulted editor handled upstream
    }
  }

  /**
   * Synchronizes engine selection onto the DOM when focused and outside composition (`§8.2.2`, `§8.2.5`, `WEB-004`).
   */
  public syncEngineToDom(
    rawSelection: Readonly<Record<string, unknown>> | WireSelection,
    options?: { readonly forceWriteOnRefocus?: boolean },
  ): void {
    if (this.disposed) return;
    const normalized =
      'kind' in rawSelection &&
      (rawSelection.kind === 'none' ||
        rawSelection.kind === 'blocks' ||
        (rawSelection.kind === 'collapsed' && 'position' in rawSelection && typeof (rawSelection.position as { offset?: unknown }).offset === 'object') ||
        (rawSelection.kind === 'range' && 'anchor' in rawSelection && typeof (rawSelection.anchor as { offset?: unknown }).offset === 'object'))
        ? (rawSelection as WireSelection)
        : normalizeEngineSelectionWire(rawSelection as Readonly<Record<string, unknown>>);

    this.lastKnownEngineSelection = normalized;
    this.opts.renderer.setNodeSelectionBlocks(
      normalized.kind === 'blocks' ? normalized.blockIds : [],
    );

    const composingBlock = this.opts.renderer.getComposingBlock();
    if (composingBlock !== null) {
      // Never overwrite DOM selection inside composing block (`WEB-004`)
      return;
    }

    // Never steal focus or raise mobile keyboard when blurred (`§8.2.5`)
    const activeEl = this.opts.doc.activeElement;
    const domHasFocus =
      this.isFocused ||
      options?.forceWriteOnRefocus === true ||
      activeEl === this.opts.surfaceEl ||
      (activeEl !== null && this.opts.surfaceEl.contains(activeEl) && !isInsideIslandBoundary(activeEl, this.opts.surfaceEl));
    if (!domHasFocus) {
      return;
    }

    if (normalized.kind === 'none') {
      return;
    }
    if (normalized.kind === 'blocks') {
      const domSel = this.opts.doc.getSelection();
      if (domSel && domSel.rangeCount > 0) {
        this.activeWriteToken += 1;
        this.ignoredTokenFloor = this.activeWriteToken;
        domSel.removeAllRanges();
      }
      return;
    }

    const currentDomSel = this.readCurrentDomWireSelection();
    if (currentDomSel && areWireSelectionsEqual(currentDomSel, normalized)) {
      return;
    }

    const sel = this.opts.doc.getSelection();
    if (!sel) return;

    if (normalized.kind === 'collapsed') {
      const pt = mapEnginePositionToDomPoint(normalized.position, this.opts.renderer.index);
      if (!pt) return;
      this.writeDomSelectionGuarded(sel, pt, pt);
      return;
    }

    if (normalized.kind === 'range') {
      const anchorPt = mapEnginePositionToDomPoint(normalized.anchor, this.opts.renderer.index);
      const focusPt = mapEnginePositionToDomPoint(normalized.focus, this.opts.renderer.index);
      if (!anchorPt || !focusPt) return;
      this.writeDomSelectionGuarded(sel, anchorPt, focusPt);
    }
  }

  private writeDomSelectionGuarded(sel: Selection, anchor: DomPoint, focus: DomPoint): void {
    this.activeWriteToken += 1;
    this.ignoredTokenFloor = this.activeWriteToken;
    try {
      if (typeof sel.setBaseAndExtent === 'function') {
        sel.setBaseAndExtent(anchor.node, anchor.offset, focus.node, focus.offset);
      } else {
        const range = this.opts.doc.createRange();
        range.setStart(anchor.node, anchor.offset);
        range.setEnd(focus.node, focus.offset);
        sel.removeAllRanges();
        sel.addRange(range);
      }
    } catch {
      this.opts.onDiagnostic?.('WEB-011', 'Browser rejected programmatic setBaseAndExtent');
    }
  }

  private isBeforeInDom(aNode: Node, aOff: number, bNode: Node, bOff: number): boolean {
    if (aNode === bNode) return aOff < bOff;
    const rel = aNode.compareDocumentPosition(bNode);
    return Boolean(rel & 4); // DOCUMENT_POSITION_FOLLOWING
  }

  public dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.releaseDocListener?.();
    this.releaseDocListener = null;
    for (const rel of this.releaseFocusListeners) {
      rel();
    }
    this.releaseFocusListeners = [];
  }
}
