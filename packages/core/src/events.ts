/**
 * Event stream state projection helpers (`@ravz/core/events.ts`, §8, BND-004).
 */

import type { BoundaryEventWire, EditorMode, SliceFlags, StateSlicesWire } from './generated/protocol';

export interface RenderRunMirror {
  readonly text: string;
  readonly styles: readonly unknown[];
  readonly link: unknown;
  readonly atom: unknown;
  readonly hardBreak: boolean;
}

export interface RenderBlockMirror {
  readonly id: number | string;
  readonly kind: string;
  readonly role: string;
  readonly editable: boolean;
  readonly attrs: Record<string, unknown>;
  readonly content: { readonly mode?: string; readonly runs?: readonly RenderRunMirror[]; readonly [k: string]: unknown };
  readonly children: readonly RenderBlockMirror[];
  readonly [key: string]: unknown;
}

export interface RenderTreeMirror {
  readonly epoch: number | string;
  readonly context: Record<string, unknown>;
  readonly root: readonly RenderBlockMirror[];
}

export interface CoreSnapshot {
  readonly epoch: string;
  readonly seq: string;
  readonly revision: string;
  readonly renderTree: RenderTreeMirror | null;
  readonly selection: Readonly<Record<string, unknown>>;
  readonly mode: EditorMode;
  readonly capabilities: Readonly<Record<string, unknown>>;
  readonly metadata: Readonly<Record<string, unknown>>;
  readonly composition: Readonly<Record<string, unknown>> | null;
  readonly history: Readonly<{
    canUndo: boolean;
    canRedo: boolean;
    undoDepth: number;
    redoDepth: number;
  }>;
  readonly requiresResync: boolean;
}

export type SliceKey = keyof SliceFlags | 'document';

export function createInitialSnapshot(initialEvent: BoundaryEventWire): CoreSnapshot {
  const payload = initialEvent.payload as {
    tree?: RenderTreeMirror;
    selection?: Record<string, unknown>;
  };
  return Object.freeze({
    epoch: initialEvent.epoch,
    seq: initialEvent.seq,
    revision: initialEvent.revision,
    renderTree: payload.tree ?? null,
    selection: Object.freeze(payload.selection ?? { kind: 'none' }),
    mode: 'editable',
    capabilities: Object.freeze({}),
    metadata: Object.freeze({}),
    composition: null,
    history: Object.freeze({ canUndo: false, canRedo: false, undoDepth: 0, redoDepth: 0 }),
    requiresResync: false,
  });
}

function sameId(a: number | string, b: unknown): boolean {
  return String(a) === String(b);
}

function canCoalesceRuns(a: RenderRunMirror, b: RenderRunMirror): boolean {
  if (a.hardBreak || b.hardBreak || a.atom !== null || b.atom !== null) return false;
  return JSON.stringify(a.styles) === JSON.stringify(b.styles) && JSON.stringify(a.link) === JSON.stringify(b.link);
}

function coalesceRuns(runs: readonly RenderRunMirror[]): readonly RenderRunMirror[] {
  const out: RenderRunMirror[] = [];
  for (const r of runs) {
    if (!r.hardBreak && r.atom === null && r.text.length === 0) continue;
    const prev = out[out.length - 1];
    if (prev && canCoalesceRuns(prev, r)) {
      out[out.length - 1] = { ...prev, text: prev.text + r.text };
    } else {
      out.push(r);
    }
  }
  return out;
}

function applyTextEditToRuns(
  runs: readonly RenderRunMirror[],
  offsetUtf16: number,
  deletedLenUtf16: number,
  insertedRuns: readonly RenderRunMirror[],
): readonly RenderRunMirror[] {
  const prefix: RenderRunMirror[] = [];
  const suffix: RenderRunMirror[] = [];
  const delEnd = offsetUtf16 + deletedLenUtf16;
  let pos = 0;

  for (const r of runs) {
    const rLen = r.hardBreak || r.atom !== null ? 1 : r.text.length;
    const rStart = pos;
    const rEnd = pos + rLen;
    pos = rEnd;

    if (rEnd <= offsetUtf16) {
      prefix.push(r);
    } else if (rStart >= delEnd) {
      suffix.push(r);
    } else {
      if (rStart < offsetUtf16 && !r.hardBreak && r.atom === null) {
        prefix.push({ ...r, text: r.text.slice(0, offsetUtf16 - rStart) });
      }
      if (rEnd > delEnd && !r.hardBreak && r.atom === null) {
        suffix.push({ ...r, text: r.text.slice(delEnd - rStart) });
      }
    }
  }
  return coalesceRuns([...prefix, ...insertedRuns, ...suffix]);
}

function insertAtAnchor(
  list: readonly RenderBlockMirror[],
  subtree: RenderBlockMirror,
  anchor: { readonly pos?: string; readonly siblingId?: number | string } | undefined,
): readonly RenderBlockMirror[] {
  if (!anchor || anchor.pos === 'firstChild') {
    return [subtree, ...list];
  }
  if (anchor.pos === 'afterSibling' && anchor.siblingId !== undefined) {
    const idx = list.findIndex((item) => sameId(item.id, anchor.siblingId));
    if (idx !== -1) {
      const out = [...list];
      out.splice(idx + 1, 0, subtree);
      return out;
    }
  }
  return [...list, subtree];
}

function applyContentPatchOp(
  nodes: readonly RenderBlockMirror[],
  op: Record<string, unknown>,
): readonly RenderBlockMirror[] {
  const kind = op.op as string;

  if (kind === 'text.edit') {
    const targetId = op.blockId;
    const offset = op.offset as number;
    const deletedLen = op.deletedLen as number;
    const insertedRuns = (op.insertedRuns as readonly RenderRunMirror[]) ?? [];
    return nodes.map((n) => {
      if (sameId(n.id, targetId)) {
        const nextRuns = applyTextEditToRuns(n.content.runs ?? [], offset, deletedLen, insertedRuns);
        return {
          ...n,
          content: { ...n.content, runs: nextRuns },
        };
      }
      return n.children.length > 0
        ? { ...n, children: applyContentPatchOp(n.children, op) }
        : n;
    });
  }

  if (kind === 'content.replace') {
    const targetId = op.blockId;
    const content = op.content as RenderBlockMirror['content'];
    return nodes.map((n) =>
      sameId(n.id, targetId)
        ? { ...n, content }
        : n.children.length > 0
          ? { ...n, children: applyContentPatchOp(n.children, op) }
          : n,
    );
  }

  if (kind === 'block.attrs') {
    const targetId = op.blockId;
    return nodes.map((n) => {
      if (sameId(n.id, targetId)) {
        const nextAttrs = { ...n.attrs, ...((op.setAttrs as Record<string, unknown>) ?? {}) };
        for (const unsetKey of (op.unsetAttrs as readonly string[]) ?? []) {
          delete nextAttrs[unsetKey];
        }
        return {
          ...n,
          nestingDepth: op.nestingDepth ?? n.nestingDepth,
          editable: (op.editable as boolean) ?? n.editable,
          attrs: nextAttrs,
          marker: op.marker ?? n.marker,
          table: op.table ?? n.table,
          semantics: op.semantics ?? n.semantics,
        };
      }
      return n.children.length > 0
        ? { ...n, children: applyContentPatchOp(n.children, op) }
        : n;
    });
  }

  if (kind === 'block.retag') {
    const header = op.node as RenderBlockMirror;
    return nodes.map((n) =>
      sameId(n.id, header.id)
        ? { ...header, content: n.content, children: n.children }
        : n.children.length > 0
          ? { ...n, children: applyContentPatchOp(n.children, op) }
          : n,
    );
  }

  if (kind === 'block.remove') {
    const targetId = op.blockId;
    return nodes
      .filter((n) => !sameId(n.id, targetId))
      .map((n) => (n.children.length > 0 ? { ...n, children: applyContentPatchOp(n.children, op) } : n));
  }

  if (kind === 'block.insert') {
    const parent = op.parent as number | string | null;
    const subtree = op.subtree as RenderBlockMirror;
    const anchor = op.anchor as { pos?: string; siblingId?: number | string } | undefined;
    if (parent === null || parent === undefined) {
      return insertAtAnchor(nodes, subtree, anchor);
    }
    return nodes.map((n) =>
      sameId(n.id, parent)
        ? { ...n, children: insertAtAnchor(n.children, subtree, anchor) }
        : n.children.length > 0
          ? { ...n, children: applyContentPatchOp(n.children, op) }
          : n,
    );
  }

  return nodes;
}

export function applyBatchEventsAndSlices(
  prev: CoreSnapshot,
  events: readonly BoundaryEventWire[],
  slices: StateSlicesWire,
  flags: SliceFlags,
): { next: CoreSnapshot; documentChanged: boolean } {
  let renderTree = prev.renderTree;
  let epoch = prev.epoch;
  let seq = prev.seq;
  let revision = prev.revision;
  let requiresResync = prev.requiresResync;
  let documentChanged = false;
  let selection = prev.selection;

  for (const ev of events) {
    epoch = ev.epoch;
    seq = ev.seq;
    revision = ev.revision;
    if (ev.kind === 'snapshot') {
      const p = ev.payload as { tree?: RenderTreeMirror; selection?: Record<string, unknown> };
      renderTree = p.tree ?? renderTree;
      if (p.selection) selection = Object.freeze(p.selection);
      requiresResync = false;
      documentChanged = true;
    } else if (ev.kind === 'patch') {
      const p = ev.payload as {
        mode?: string;
        toEpoch?: number | string;
        tree?: RenderTreeMirror;
        contentOps?: readonly Record<string, unknown>[];
        selection?: Record<string, unknown> | null;
      };
      if (p.mode === 'reset' && p.tree) {
        renderTree = p.tree;
        documentChanged = true;
      } else if (renderTree && Array.isArray(p.contentOps) && p.contentOps.length > 0) {
        let nextRoot = renderTree.root;
        for (const op of p.contentOps) {
          nextRoot = applyContentPatchOp(nextRoot, op);
        }
        renderTree = {
          ...renderTree,
          epoch: p.toEpoch ?? renderTree.epoch,
          root: nextRoot,
        };
        documentChanged = true;
      }
      if (p.selection) {
        selection = Object.freeze(p.selection);
      }
    } else if (ev.kind === 'resync_required') {
      requiresResync = true;
    }
  }

  if (flags.selection && slices.selection) {
    selection = Object.freeze(slices.selection);
  }
  const mode = flags.mode && slices.mode ? slices.mode : prev.mode;
  const capabilities =
    flags.capabilities && slices.capabilities ? Object.freeze(slices.capabilities) : prev.capabilities;
  const metadata = flags.metadata && slices.metadata ? Object.freeze(slices.metadata) : prev.metadata;
  const composition =
    flags.composition && slices.composition !== undefined
      ? slices.composition
        ? Object.freeze(slices.composition)
        : null
      : prev.composition;
  const history = flags.history && slices.history ? Object.freeze(slices.history) : prev.history;

  if (
    !documentChanged &&
    !flags.selection &&
    !flags.mode &&
    !flags.capabilities &&
    !flags.metadata &&
    !flags.composition &&
    !flags.history &&
    epoch === prev.epoch &&
    seq === prev.seq &&
    requiresResync === prev.requiresResync
  ) {
    return { next: prev, documentChanged: false };
  }

  return {
    next: Object.freeze({
      epoch,
      seq,
      revision,
      renderTree,
      selection,
      mode,
      capabilities,
      metadata,
      composition,
      history,
      requiresResync,
    }),
    documentChanged,
  };
}
