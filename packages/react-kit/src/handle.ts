/**
 * Imperative Handle & Notification Summary Types for `<RavzEditor>`
 * (`@ravz/react-kit/src/handle.ts`, §11.2, §11.3, ADR-K06).
 *
 * Summaries carry revision/block/selection metadata and NEVER leak document text.
 */

import type {
  CommandDispatchOutcome,
  CommandPayload,
  EditorMode,
  RavzCoreEditor,
  WireSelection,
} from '@ravz/react';

/** @public */
export type DocumentSource = string | { readonly json: string };

/** @public */
export interface ChangeInfo {
  readonly revision: string;
  readonly eventCount: number;
  readonly mode: EditorMode;
}

/** @public */
export interface SelectionSummary {
  readonly kind: WireSelection['kind'];
  readonly blockId: string | null;
  readonly isCollapsed: boolean;
  readonly selectedBlockCount: number;
}

/**
 * Stable public imperative handle exposed via `<RavzEditor ref={...} />` and `onReady` (`§11.3`).
 * Exposes only supported public operations; never exposes raw document or internal engine state.
 * @public
 */
export interface RavzEditorHandle {
  focus(options?: { readonly preventScroll?: boolean | undefined }): void;
  blur(): void;
  getDocument(format?: 'json'): string | null;
  replaceDocument(source: DocumentSource): void;
  run(request: CommandPayload): CommandDispatchOutcome | null;
  canRun(commandName: string): boolean;
  undo(): CommandDispatchOutcome | null;
  redo(): CommandDispatchOutcome | null;
  getSelectionSummary(): SelectionSummary;
  /** Documented escape hatch to the Layer 1 `RavzCoreEditor` handle for gradual migration (`§11.3`). */
  getEditor(): RavzCoreEditor | null;
}

export function summarizeSelection(sel: WireSelection): SelectionSummary {
  if (sel.kind === 'collapsed') {
    return Object.freeze({
      kind: 'collapsed',
      blockId: sel.position.blockId,
      isCollapsed: true,
      selectedBlockCount: 1,
    });
  }
  if (sel.kind === 'range') {
    return Object.freeze({
      kind: 'range',
      blockId: sel.focus.blockId,
      isCollapsed: false,
      selectedBlockCount: sel.anchor.blockId === sel.focus.blockId ? 1 : 2,
    });
  }
  if (sel.kind === 'blocks') {
    return Object.freeze({
      kind: 'blocks',
      blockId: sel.blockIds[0] ?? null,
      isCollapsed: false,
      selectedBlockCount: sel.blockIds.length,
    });
  }
  return Object.freeze({
    kind: 'none',
    blockId: null,
    isCollapsed: true,
    selectedBlockCount: 0,
  });
}

export function extractDocumentJson(source: DocumentSource | undefined): string | undefined {
  if (source === undefined) return undefined;
  return typeof source === 'string' ? source : source.json;
}
