/**
 * Incremental DOM Patch & Full-Tree Renderer (`@ravz/web/src/renderer/dom-renderer.ts`, §6.3, ADR-W07).
 *
 * Satisfies Platform-Renderer Contract (`contracts/README.md`):
 * - `REN-014`: Strict `fromEpoch -> toEpoch` continuity; mismatches trigger `RESYNC_REQUIRED` fallback.
 * - `REN-004`: Atomic validation before mutating DOM; cycle/missing-target patches throw `PATCH_INVALID`
 *   leaving prior DOM intact.
 * - `REN-005` / `WEB-001`: Incremental patch application produces canonical DOM and `RenderProjection`
 *   identical to a fresh `applyReset` build.
 * - `WEB-004`: Never mutates DOM inside an active IME composing block (`composingBlockId`).
 * - `REN-009` / `REN-015` / `WEB-006`: Zero HTML sinks; links & assets pass `UrlSecurityPolicy`;
 *   unsupported islands & placeholders project declared inert fallback text.
 */

import {
  RavzError,
  type RenderBlockMirror,
  type RenderTreeMirror,
} from '@ravz/core';
import type { MessageCatalog } from '../a11y/messages';
import { applyBlockSemantics, type WireSemantics } from '../a11y/semantics';
import {
  applyCssomStyles,
  DOM_CONTRACT_ATTRIBUTES,
  FUNCTIONAL_STYLE_CONTRACT,
  resolveBlockTagName,
  resolveInlineRoleTag,
} from '../contract/attributes';
import type { IslandController } from '../islands/host';
import { sanitizeAssetUrl, sanitizeLinkUrl, type UrlSecurityPolicy } from '../security/url-policy';
import { tokenizeCode } from '../syntax/tokenizer';
import { DomBlockIndex, type BlockDomRecord, type RunDomSpan } from './index-map';

/** @public */
export interface AssetResolution {
  readonly url: string;
  readonly alt?: string | undefined;
}

/** @public */
export type AssetResolver = (assetId: string) => AssetResolution | null;

export interface WireDecorationSpan {
  readonly id: string;
  readonly role: string;
  readonly blockId: string;
  readonly start: number;
  readonly end: number;
}

export interface DomRendererOptions {
  readonly doc: Document;
  readonly rootEl: HTMLElement;
  readonly messages: MessageCatalog;
  readonly islands: IslandController;
  readonly resolveAsset?: AssetResolver | undefined;
  readonly urlPolicy?: UrlSecurityPolicy | undefined;
  readonly placeholder?: string | undefined;
  readonly onBeforeAdapterMutation?: (() => void) | undefined;
  readonly onAfterAdapterMutation?: (() => void) | undefined;
  readonly onDiagnostic?: ((code: string, detail: string) => void) | undefined;
}

interface RawRunWire {
  readonly text?: string;
  readonly styles?: readonly unknown[];
  readonly link?: { readonly href?: string; readonly classification?: string; readonly title?: string | null } | null;
  readonly atom?: { readonly kind?: string; readonly label?: string; readonly attrs?: Record<string, unknown> } | null;
  readonly hardBreak?: boolean;
}

function detectAutomaticDirection(text: string): 'ltr' | 'rtl' {
  for (let i = 0; i < text.length; i++) {
    const cp = text.codePointAt(i) ?? 0;
    if (cp > 0xffff) i++;
    // Strong RTL ranges: Hebrew, Arabic, Syriac, Thaana, NKo, Arabic Presentation Forms
    if (
      (cp >= 0x0590 && cp <= 0x08ff) ||
      (cp >= 0xfb1d && cp <= 0xfdff) ||
      (cp >= 0xfe70 && cp <= 0xfeff)
    ) {
      return 'rtl';
    }
    // Strong LTR ASCII & Latin/Greek/Cyrillic letters
    if (
      (cp >= 0x0041 && cp <= 0x005a) ||
      (cp >= 0x0061 && cp <= 0x007a) ||
      (cp >= 0x00c0 && cp <= 0x02af) ||
      (cp >= 0x0370 && cp <= 0x052f)
    ) {
      return 'ltr';
    }
  }
  return 'ltr';
}

function toLowerAlpha(n: number): string {
  let num = Math.max(1, Math.floor(n));
  let out = '';
  while (num > 0) {
    num -= 1;
    out = String.fromCharCode(97 + (num % 26)) + out;
    num = Math.floor(num / 26);
  }
  return out;
}

function toLowerRoman(n: number): string {
  const num = Math.max(1, Math.min(3999, Math.floor(n)));
  const vals: ReadonlyArray<[number, string]> = [
    [1000, 'm'],
    [900, 'cm'],
    [500, 'd'],
    [400, 'cd'],
    [100, 'c'],
    [90, 'xc'],
    [50, 'l'],
    [40, 'xl'],
    [10, 'x'],
    [9, 'ix'],
    [5, 'v'],
    [4, 'iv'],
    [1, 'i'],
  ];
  let rem = num;
  let out = '';
  for (const [v, sym] of vals) {
    while (rem >= v) {
      out += sym;
      rem -= v;
    }
  }
  return out;
}

function formatWireListMarker(
  marker: { family?: string; style?: string; ordinal?: number; depth?: number; text?: string } | null | undefined,
): string | null {
  if (!marker) return null;
  if (typeof marker.text === 'string' && marker.text.length > 0) return marker.text;
  if (marker.family === 'bullet') {
    if (marker.style === 'circle') return '◦';
    if (marker.style === 'square') return '▪';
    return '•';
  }
  if (marker.family === 'numbered') {
    const ord = Math.max(1, Number(marker.ordinal ?? 1));
    if (marker.style === 'lowerAlpha') return `${toLowerAlpha(ord)}.`;
    if (marker.style === 'lowerRoman') return `${toLowerRoman(ord)}.`;
    return `${ord}.`;
  }
  return null;
}

interface WireTableGridCell {
  readonly slotIndex: number;
  readonly text: string;
  readonly pos?: { readonly rowIndex?: number; readonly colIndex?: number; readonly isHeaderRow?: boolean };
}

interface WireTableGridRow {
  readonly rowIndex: number;
  readonly isHeaderRow: boolean;
  readonly cells: readonly WireTableGridCell[];
}

interface WireTableGrid {
  readonly rowCount: number;
  readonly colCount: number;
  readonly hasHeaderRow: boolean;
  readonly degradedFallback?: boolean;
  readonly rows: readonly WireTableGridRow[];
}

const CODE_LANGUAGES: ReadonlyArray<readonly [string, string]> = Object.freeze([
  ['plain', 'Plain text'],
  ['typescript', 'TypeScript'],
  ['javascript', 'JavaScript'],
  ['rust', 'Rust'],
  ['python', 'Python'],
  ['go', 'Go'],
  ['c', 'C'],
  ['cpp', 'C++'],
  ['csharp', 'C#'],
  ['java', 'Java'],
  ['kotlin', 'Kotlin'],
  ['swift', 'Swift'],
  ['dart', 'Dart'],
  ['html', 'HTML'],
  ['css', 'CSS'],
  ['json', 'JSON'],
  ['yaml', 'YAML'],
  ['sql', 'SQL'],
  ['bash', 'Bash'],
  ['markdown', 'Markdown'],
]);

function extractStyleRoleName(styleItem: unknown): { role: string; param?: string } {
  if (typeof styleItem === 'string') return { role: styleItem };
  if (styleItem && typeof styleItem === 'object') {
    const rec = styleItem as Record<string, unknown>;
    const role = String(rec.role ?? '');
    const color =
      typeof rec.token === 'string'
        ? rec.token
        : typeof rec.color === 'string'
          ? rec.color
          : undefined;
    return color !== undefined ? { role, param: color } : { role };
  }
  return { role: '' };
}

export class DomRenderer {
  public readonly index = new DomBlockIndex();
  private readonly opts: DomRendererOptions;
  private currentEpoch: string | null = null;
  private currentTree: RenderTreeMirror | null = null;
  private composingBlockId: string | null = null;
  private selectedBlockIds = new Set<string>();
  private readonly decorationsById = new Map<string, WireDecorationSpan>();

  public constructor(opts: DomRendererOptions) {
    this.opts = opts;
  }

  public get epoch(): string | null {
    return this.currentEpoch;
  }

  public get tree(): RenderTreeMirror | null {
    return this.currentTree;
  }

  public setComposingBlock(blockId: string | null): void {
    if (blockId !== null) {
      this.composingBlockId = blockId;
    }
    this.withMutationGuard(() => {
      this.composingBlockId = blockId;
      if (blockId) {
        this.opts.rootEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.composing, 'true');
      } else {
        this.opts.rootEl.removeAttribute(DOM_CONTRACT_ATTRIBUTES.composing);
      }
    });
  }

  /**
   * Atomically flushes pending composition DOM mutations while `composingBlockId` is still set,
   * then clears composing state and reconciles the DOM from `tree` without triggering false `WEB-003` repairs.
   */
  public finishCompositionAndReset(tree: RenderTreeMirror | null): void {
    this.withMutationGuard(() => {
      this.composingBlockId = null;
      this.opts.rootEl.removeAttribute(DOM_CONTRACT_ATTRIBUTES.composing);
      if (tree) {
        this.applyReset(tree);
      }
    });
  }

  public getComposingBlock(): string | null {
    return this.composingBlockId;
  }

  public setNodeSelectionBlocks(blockIds: readonly string[]): void {
    const nextSet = new Set(blockIds.map(String));
    this.withMutationGuard(() => {
      for (const prevId of this.selectedBlockIds) {
        if (!nextSet.has(prevId)) {
          this.index.get(prevId)?.element.removeAttribute(DOM_CONTRACT_ATTRIBUTES.selected);
        }
      }
      for (const nextId of nextSet) {
        this.index.get(nextId)?.element.setAttribute(DOM_CONTRACT_ATTRIBUTES.selected, 'true');
      }
      this.selectedBlockIds = nextSet;
    });
  }

  private withMutationGuard<T>(fn: () => T): T {
    this.opts.onBeforeAdapterMutation?.();
    try {
      return fn();
    } finally {
      this.opts.onAfterAdapterMutation?.();
    }
  }

  /**
   * Rebuilds the entire surface DOM from `tree` (preserving existing island/block elements where IDs match).
   */
  public applyReset(tree: RenderTreeMirror): void {
    this.withMutationGuard(() => {
      const nextEpoch = String(tree.epoch);
      const prevIds = new Set<string>();
      for (const rec of this.index.values()) {
        prevIds.add(rec.blockId);
      }

      const seenIds = new Set<string>();
      const frag = this.opts.doc.createDocumentFragment();
      for (const rootNode of tree.root) {
        const el = this.buildOrReuseSubtree(rootNode, null, seenIds);
        frag.appendChild(el);
      }

      for (const oldId of prevIds) {
        if (!seenIds.has(oldId)) {
          this.opts.islands.unmount(oldId);
          this.index.deleteSubtree(oldId);
        }
      }

      // Replace non-announcer children cleanly
      const announcer = this.opts.rootEl.querySelector(`[${DOM_CONTRACT_ATTRIBUTES.announcer}="true"]`);
      while (this.opts.rootEl.firstChild) {
        this.opts.rootEl.removeChild(this.opts.rootEl.firstChild);
      }
      this.opts.rootEl.appendChild(frag);
      if (announcer) {
        this.opts.rootEl.appendChild(announcer);
      }

      this.currentEpoch = nextEpoch;
      this.currentTree = tree;
      this.syncSurfaceEmptyPlaceholderState();
    });
  }

  /**
   * Repairs a single block (or full surface if unknown) from `currentTree` without disturbing siblings (`WEB-003`).
   */
  public repairFromEngine(affectedBlockIds?: readonly string[]): void {
    if (!this.currentTree) return;
    if (this.composingBlockId !== null) return;
    if (!affectedBlockIds || affectedBlockIds.length === 0) {
      this.applyReset(this.currentTree);
      return;
    }
    const findMirror = (nodes: readonly RenderBlockMirror[], target: string): { node: RenderBlockMirror; parent: string | null } | null => {
      for (const n of nodes) {
        if (String(n.id) === target) return { node: n, parent: null };
        const sub = findInChildren(n.children ?? [], target, String(n.id));
        if (sub) return sub;
      }
      return null;
    };
    const findInChildren = (
      nodes: readonly RenderBlockMirror[],
      target: string,
      parentId: string,
    ): { node: RenderBlockMirror; parent: string | null } | null => {
      for (const n of nodes) {
        if (String(n.id) === target) return { node: n, parent: parentId };
        const sub = findInChildren(n.children ?? [], target, String(n.id));
        if (sub) return sub;
      }
      return null;
    };

    this.withMutationGuard(() => {
      for (const bid of affectedBlockIds) {
        if (bid === this.composingBlockId) continue;
        const found = findMirror(this.currentTree!.root, bid);
        const existing = this.index.get(bid);
        if (!found || !existing || !existing.element.parentNode) {
          this.applyReset(this.currentTree!);
          return;
        }
        const parentNode = existing.element.parentNode;
        const nextSibling = existing.element.nextSibling;
        const freshEl = this.createFreshBlockSubtree(found.node, found.parent);
        parentNode.insertBefore(freshEl, nextSibling);
        if (existing.element.parentNode === parentNode) {
          parentNode.removeChild(existing.element);
        }
      }
      this.syncSurfaceEmptyPlaceholderState();
    });
  }

  /**
   * Validates and applies an incremental `Update` batch atomically (`REN-004`, `REN-014`, `WEB-004`).
   */
  public applyUpdate(
    payload: {
      readonly fromEpoch?: number | string;
      readonly toEpoch?: number | string;
      readonly mode?: string;
      readonly tree?: RenderTreeMirror;
      readonly contentOps?: readonly Record<string, unknown>[];
      readonly decorationOps?: readonly Record<string, unknown>[];
    },
    fallbackTree?: RenderTreeMirror | null,
  ): void {
    if (payload.mode === 'reset' && payload.tree) {
      if (this.composingBlockId !== null) {
        throw new RavzError('WEB-004', 'internal', 'WEB-004: Reset patch attempted while IME composition is active');
      }
      this.applyReset(payload.tree);
      return;
    }

    if (payload.fromEpoch !== undefined && this.currentEpoch !== null) {
      if (String(payload.fromEpoch) !== this.currentEpoch) {
        if (fallbackTree && this.composingBlockId === null) {
          this.opts.onDiagnostic?.('RESYNC_REQUIRED', `Epoch mismatch ${this.currentEpoch} != ${String(payload.fromEpoch)}; applied full reset`);
          this.applyReset(fallbackTree);
          return;
        }
        throw new RavzError(
          'RESYNC_REQUIRED',
          'internal',
          `REN-014: Renderer epoch ${this.currentEpoch} != update.fromEpoch ${String(payload.fromEpoch)}`,
        );
      }
    }

    const contentOps = payload.contentOps ?? [];
    const decorationOps = payload.decorationOps ?? [];

    // Pre-validate all contentOps atomically BEFORE touching the DOM (`REN-004`, `WEB-004`)
    this.validateContentOpsAtomically(contentOps);

    this.withMutationGuard(() => {
      for (const op of contentOps) {
        this.applySingleContentOp(op);
      }
      for (const dop of decorationOps) {
        this.applySingleDecorationOp(dop);
      }
      if (payload.toEpoch !== undefined) {
        this.currentEpoch = String(payload.toEpoch);
      }
      if (fallbackTree) {
        this.currentTree = fallbackTree;
      }
      this.syncSurfaceEmptyPlaceholderState();
    });
  }

  private validateContentOpsAtomically(ops: readonly Record<string, unknown>[]): void {
    // Simulate structural parent pointers & block UTF-16 lengths on lightweight shadow maps before DOM writes
    const simParent = new Map<string, string | null>();
    const simLen = new Map<string, number>();
    for (const rec of this.index.values()) {
      simParent.set(rec.blockId, rec.parentId);
      simLen.set(rec.blockId, rec.totalUtf16Len);
    }

    const computeRunsUtf16Len = (runs: readonly RawRunWire[] | undefined): number => {
      if (!Array.isArray(runs)) return 0;
      let total = 0;
      for (const r of runs) {
        total += r.hardBreak || r.atom !== null && r.atom !== undefined ? 1 : (typeof r.text === 'string' ? r.text.length : 0);
      }
      return total;
    };

    const registerSubtree = (node: RenderBlockMirror, parentId: string | null): void => {
      const id = String(node.id);
      if (simParent.has(id)) {
        throw new RavzError('PATCH_INVALID', 'internal', `Duplicate block.insert id ${id}`);
      }
      simParent.set(id, parentId);
      simLen.set(id, computeRunsUtf16Len((node.content as { runs?: readonly RawRunWire[] } | undefined)?.runs));
      for (const c of node.children ?? []) {
        registerSubtree(c, id);
      }
    };

    const removeSubtreeSim = (targetId: string): void => {
      const toDelete = [targetId];
      for (let i = 0; i < toDelete.length; i++) {
        const cur = toDelete[i]!;
        simParent.delete(cur);
        simLen.delete(cur);
        for (const [k, p] of simParent.entries()) {
          if (p === cur) toDelete.push(k);
        }
      }
    };

    for (const op of ops) {
      const kind = String(op.op ?? '');
      const targetId = op.blockId !== undefined ? String(op.blockId) : op.node ? String((op.node as { id?: unknown }).id) : '';

      if (this.composingBlockId !== null && targetId === this.composingBlockId) {
        throw new RavzError(
          'WEB-004',
          'internal',
          `WEB-004: Content patch '${kind}' attempted to mutate composing block ${targetId}`,
        );
      }

      if (kind === 'block.insert') {
        const parent = op.parent !== null && op.parent !== undefined ? String(op.parent) : null;
        if (parent !== null && !simParent.has(parent)) {
          throw new RavzError('PATCH_INVALID', 'internal', `block.insert missing parent ${parent}`);
        }
        const anchor = op.anchor as { pos?: string; siblingId?: number | string } | undefined;
        if (anchor?.pos === 'afterSibling' && anchor.siblingId !== undefined) {
          const sibId = String(anchor.siblingId);
          if (!simParent.has(sibId) || simParent.get(sibId) !== parent) {
            throw new RavzError('PATCH_INVALID', 'internal', `block.insert invalid afterSibling ${sibId}`);
          }
        }
        registerSubtree(op.subtree as RenderBlockMirror, parent);
      } else if (kind === 'block.remove') {
        if (!simParent.has(targetId)) {
          throw new RavzError('PATCH_INVALID', 'internal', `block.remove missing block ${targetId}`);
        }
        removeSubtreeSim(targetId);
      } else if (kind === 'block.move') {
        if (!simParent.has(targetId)) {
          throw new RavzError('PATCH_INVALID', 'internal', `block.move missing block ${targetId}`);
        }
        const newParent =
          op.newParent !== undefined && op.newParent !== null
            ? String(op.newParent)
            : op.parent !== undefined && op.parent !== null
              ? String(op.parent)
              : null;
        if (newParent !== null && !simParent.has(newParent)) {
          throw new RavzError('PATCH_INVALID', 'internal', `block.move missing newParent ${newParent}`);
        }
        // Cycle check (`REN-004` / `render-apply-001`): walk ancestors of `newParent`
        let cur = newParent;
        while (cur !== null) {
          if (cur === targetId) {
            throw new RavzError('PATCH_INVALID', 'internal', `REN-004: Cycle detected moving ${targetId} under ${newParent}`);
          }
          cur = simParent.get(cur) ?? null;
        }
        simParent.set(targetId, newParent);
      } else if (kind === 'text.edit') {
        if (!simParent.has(targetId)) {
          throw new RavzError('PATCH_INVALID', 'internal', `text.edit missing target block ${targetId}`);
        }
        const curLen = simLen.get(targetId) ?? 0;
        const offset = Number(op.offset ?? 0);
        const deletedLen = Number(op.deletedLen ?? 0);
        if (!Number.isInteger(offset) || !Number.isInteger(deletedLen) || offset < 0 || deletedLen < 0 || offset + deletedLen > curLen) {
          throw new RavzError(
            'PATCH_INVALID',
            'internal',
            `REN-004: text.edit out-of-bounds offset=${offset} deletedLen=${deletedLen} on block ${targetId} (len=${curLen})`,
          );
        }
        const insertedRuns = op.insertedRuns as readonly RawRunWire[] | undefined;
        const insertLen = Array.isArray(insertedRuns)
          ? computeRunsUtf16Len(insertedRuns)
          : typeof op.insertText === 'string'
            ? op.insertText.length
            : 0;
        simLen.set(targetId, curLen - deletedLen + insertLen);
      } else if (kind === 'text.restyle') {
        if (!simParent.has(targetId)) {
          throw new RavzError('PATCH_INVALID', 'internal', `text.restyle missing target block ${targetId}`);
        }
        const curLen = simLen.get(targetId) ?? 0;
        const start = Number(op.start ?? 0);
        const end = Number(op.end ?? 0);
        if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end < start || end > curLen) {
          throw new RavzError(
            'PATCH_INVALID',
            'internal',
            `REN-004: text.restyle out-of-bounds range [${start}, ${end}) on block ${targetId} (len=${curLen})`,
          );
        }
      } else if (kind === 'content.replace') {
        if (!simParent.has(targetId)) {
          throw new RavzError('PATCH_INVALID', 'internal', `content.replace missing target block ${targetId}`);
        }
        const contentObj = op.content as { runs?: readonly RawRunWire[] } | undefined;
        simLen.set(targetId, computeRunsUtf16Len(contentObj?.runs));
      } else if (kind === 'block.retag' || kind === 'block.attrs') {
        if (!simParent.has(targetId)) {
          throw new RavzError('PATCH_INVALID', 'internal', `${kind} missing target block ${targetId}`);
        }
      } else {
        throw new RavzError('PATCH_INVALID', 'internal', `Unknown PatchOp '${kind}'`);
      }
    }
  }

  private applySingleContentOp(op: Record<string, unknown>): void {
    const kind = String(op.op);

    if (kind === 'block.insert') {
      const parentId = op.parent !== null && op.parent !== undefined ? String(op.parent) : null;
      const subtree = op.subtree as RenderBlockMirror;
      const anchor = op.anchor as { pos?: string; siblingId?: number | string } | undefined;
      const el = this.createFreshBlockSubtree(subtree, parentId);
      this.insertElementAtAnchor(el, parentId, anchor);
      return;
    }

    if (kind === 'block.remove') {
      const id = String(op.blockId);
      const rec = this.index.get(id);
      if (!rec) return;
      if (rec.element.parentNode) {
        rec.element.parentNode.removeChild(rec.element);
      }
      const deletedIds = this.index.deleteSubtree(id);
      for (const did of deletedIds) {
        this.opts.islands.unmount(did);
      }
      return;
    }

    if (kind === 'block.move') {
      const id = String(op.blockId);
      const rec = this.index.get(id);
      if (!rec) return;
      const newParentId =
        op.newParent !== undefined && op.newParent !== null
          ? String(op.newParent)
          : op.parent !== undefined && op.parent !== null
            ? String(op.parent)
            : null;
      const anchor = op.anchor as { pos?: string; siblingId?: number | string } | undefined;
      // Moving existing `rec.element` in-place preserves node identity, focus, and island state (`ADR-W07`)
      rec.parentId = newParentId;
      this.insertElementAtAnchor(rec.element, newParentId, anchor);
      return;
    }

    if (kind === 'block.attrs') {
      const id = String(op.blockId);
      const rec = this.index.get(id);
      if (!rec) return;
      const nextAttrs: Record<string, unknown> = {
        ...rec.mirror.attrs,
        ...((op.setAttrs as Record<string, unknown>) ?? {}),
      };
      for (const k of (op.unsetAttrs as readonly string[]) ?? []) {
        delete nextAttrs[k];
      }
      const updatedMirror: RenderBlockMirror = {
        ...rec.mirror,
        nestingDepth: op.nestingDepth ?? rec.mirror.nestingDepth,
        editable: (op.editable as boolean | undefined) ?? rec.mirror.editable,
        attrs: nextAttrs,
        marker: op.marker !== undefined ? op.marker : rec.mirror.marker,
        table: op.table !== undefined ? op.table : rec.mirror.table,
        tableGrid: op.tableGrid !== undefined ? op.tableGrid : rec.mirror.tableGrid,
        semantics: op.semantics !== undefined ? op.semantics : rec.mirror.semantics,
      };
      rec.mirror = updatedMirror;
      this.applyBlockAttributesAndSemantics(rec.element, updatedMirror);
      this.syncBlockPrefixChrome(rec);
      if (updatedMirror.class === 'island' && updatedMirror.island) {
        this.syncIslandBlock(rec.element, updatedMirror);
      } else if (updatedMirror.kind === 'core.table') {
        this.syncTableBlock(rec.element, updatedMirror);
      } else if (updatedMirror.kind === 'core.code') {
        this.renderBlockInlineContent(rec);
      }
      return;
    }

    if (kind === 'block.retag') {
      const header = op.node as RenderBlockMirror;
      const id = String(header.id);
      const rec = this.index.get(id);
      if (!rec) return;
      const mergedMirror: RenderBlockMirror = {
        ...header,
        content: rec.mirror.content,
        children: rec.mirror.children,
      };
      const desiredTag = resolveBlockTagName(mergedMirror.kind, mergedMirror.role, mergedMirror.attrs);
      const needsSeparateContentSlot =
        desiredTag === 'pre' ||
        mergedMirror.class === 'container' ||
        (mergedMirror.children ?? []).length > 0;
      const isNonTextTag =
        desiredTag === 'hr' || desiredTag === 'table' || desiredTag === 'tr' || desiredTag === 'figure';

      if (rec.element.tagName.toLowerCase() === desiredTag) {
        rec.mirror = mergedMirror;
        if (!isNonTextTag && needsSeparateContentSlot && rec.contentEl === rec.element) {
          const slot = this.opts.doc.createElement(desiredTag === 'pre' ? 'code' : 'div');
          slot.setAttribute(DOM_CONTRACT_ATTRIBUTES.contentSlot, 'true');
          while (rec.element.firstChild && rec.element.firstChild !== rec.childrenEl) {
            slot.appendChild(rec.element.firstChild);
          }
          rec.element.insertBefore(slot, rec.childrenEl ?? null);
          rec.contentEl = slot;
        }
        this.applyBlockAttributesAndSemantics(rec.element, mergedMirror);
        this.syncBlockPrefixChrome(rec);
        if (mergedMirror.kind === 'core.table') {
          this.syncTableBlock(rec.element, mergedMirror);
        }
        this.index.set(rec);
      } else {
        const oldEl = rec.element;
        const parentNode = oldEl.parentNode;
        const newEl = this.opts.doc.createElement(desiredTag);
        if (parentNode) {
          parentNode.replaceChild(newEl, oldEl);
        }

        let nextContentEl: HTMLElement | null = null;
        if (!isNonTextTag) {
          if (desiredTag === 'pre') {
            nextContentEl = this.opts.doc.createElement('code');
            nextContentEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.contentSlot, 'true');
            newEl.appendChild(nextContentEl);
          } else if (needsSeparateContentSlot) {
            if (rec.contentEl && rec.contentEl !== oldEl) {
              nextContentEl = rec.contentEl;
              newEl.appendChild(nextContentEl);
            } else {
              nextContentEl = this.opts.doc.createElement('div');
              nextContentEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.contentSlot, 'true');
              newEl.appendChild(nextContentEl);
            }
          } else {
            nextContentEl = newEl;
          }
        }
        if (rec.childrenEl) {
          newEl.appendChild(rec.childrenEl);
        }
        rec.element = newEl;
        rec.contentEl = nextContentEl;
        rec.mirror = mergedMirror;
        this.applyBlockAttributesAndSemantics(newEl, mergedMirror);
        this.syncBlockPrefixChrome(rec);
        if (mergedMirror.kind === 'core.table') {
          this.syncTableBlock(newEl, mergedMirror);
        } else if (mergedMirror.kind === 'core.image') {
          this.syncImageBlock(newEl, mergedMirror);
        } else if (nextContentEl !== null) {
          this.renderBlockInlineContent(rec);
        }
        this.index.set(rec);
      }
      return;
    }

    if (kind === 'content.replace') {
      const id = String(op.blockId);
      const rec = this.index.get(id);
      if (!rec) return;
      const nextContent = op.content as RenderBlockMirror['content'];
      rec.mirror = { ...rec.mirror, content: nextContent };
      this.renderBlockInlineContent(rec);
      return;
    }

    if (kind === 'text.edit') {
      const id = String(op.blockId);
      const rec = this.index.get(id);
      if (!rec) return;
      const offset = Number(op.offset ?? 0);
      const deletedLen = Number(op.deletedLen ?? 0);
      const insertedRuns = (op.insertedRuns as readonly RawRunWire[]) ?? [];
      const currentRuns = (rec.mirror.content.runs as readonly RawRunWire[]) ?? [];
      const nextRuns = this.spliceRunsUtf16(currentRuns, offset, deletedLen, insertedRuns);
      rec.mirror = {
        ...rec.mirror,
        content: {
          ...rec.mirror.content,
          runs: nextRuns as unknown as NonNullable<RenderBlockMirror['content']['runs']>,
        },
      };
      // Fast single-text-node in-place characterData edit when formatting hasn't changed (`ADR-W07`)
      const isHighlightedCode =
        rec.mirror.kind === 'core.code' &&
        String(rec.mirror.attrs?.codeLanguage ?? rec.mirror.attrs?.language ?? 'plain') !== 'plain';
      if (
        !isHighlightedCode &&
        rec.runs.length === 1 &&
        rec.runs[0]!.kind === 'text' &&
        rec.runs[0]!.domNode.nodeType === 3 &&
        nextRuns.length === 1 &&
        !nextRuns[0]!.hardBreak &&
        !nextRuns[0]!.atom &&
        (nextRuns[0]!.styles ?? []).length === 0 &&
        !nextRuns[0]!.link &&
        !this.hasBlockDecorations(id)
      ) {
        const textNode = rec.runs[0]!.domNode as Text;
        const fullText = nextRuns[0]!.text ?? '';
        textNode.data = fullText;
        rec.runs = [
          {
            kind: 'text',
            domNode: textNode,
            startUtf16: 0,
            endUtf16: fullText.length,
            text: fullText,
          },
        ];
        rec.totalUtf16Len = fullText.length;
        rec.element.removeAttribute(DOM_CONTRACT_ATTRIBUTES.empty);
        this.syncAutoBlockDirection(rec.element, rec.mirror, fullText);
      } else {
        this.renderBlockInlineContent(rec);
      }
      return;
    }

    if (kind === 'text.restyle') {
      const id = String(op.blockId);
      const rec = this.index.get(id);
      if (!rec) return;
      const start = Number(op.start ?? 0);
      const end = Number(op.end ?? 0);
      const addStyles = (op.addStyles as readonly unknown[]) ?? [];
      const removeRoles = new Set(((op.removeRoles as readonly string[]) ?? []).map(String));
      const hasAddLink = Object.prototype.hasOwnProperty.call(op, 'addLink');
      const addLink = op.addLink as RawRunWire['link'];
      const currentRuns = (rec.mirror.content.runs as readonly RawRunWire[]) ?? [];
      const nextRuns = this.restyleRunsUtf16(currentRuns, start, end, addStyles, removeRoles, hasAddLink, addLink);
      rec.mirror = {
        ...rec.mirror,
        content: {
          ...rec.mirror.content,
          runs: nextRuns as unknown as NonNullable<RenderBlockMirror['content']['runs']>,
        },
      };
      this.renderBlockInlineContent(rec);
    }
  }

  private applySingleDecorationOp(op: Record<string, unknown>): void {
    const kind = String(op.op ?? '');
    if (kind === 'decoration.clearAll') {
      const affectedBlocks = new Set<string>();
      for (const dec of this.decorationsById.values()) {
        affectedBlocks.add(dec.blockId);
      }
      this.decorationsById.clear();
      for (const bid of affectedBlocks) {
        if (bid === this.composingBlockId) continue;
        const rec = this.index.get(bid);
        if (rec) this.renderBlockInlineContent(rec);
      }
      return;
    }
    if (kind === 'decoration.clear') {
      const id = String(op.id ?? '');
      const existing = this.decorationsById.get(id);
      if (!existing) return;
      this.decorationsById.delete(id);
      if (existing.blockId !== this.composingBlockId) {
        const rec = this.index.get(existing.blockId);
        if (rec) this.renderBlockInlineContent(rec);
      }
      return;
    }
    if (kind === 'decoration.set') {
      const id = String(op.id ?? '');
      const role = String(op.role ?? 'decoration.highlight');
      const target = (op.target as Record<string, unknown> | undefined) ?? {};
      const blockId = String(target.blockId ?? target.block_id ?? '');
      const start = Number(target.start ?? target.offset ?? 0);
      const end = Number(target.end ?? start);
      if (!blockId) return;
      this.decorationsById.set(id, { id, role, blockId, start, end });
      if (blockId !== this.composingBlockId) {
        const rec = this.index.get(blockId);
        if (rec) this.renderBlockInlineContent(rec);
      }
    }
  }

  private hasBlockDecorations(blockId: string): boolean {
    for (const d of this.decorationsById.values()) {
      if (d.blockId === blockId) return true;
    }
    return false;
  }

  private insertElementAtAnchor(
    el: HTMLElement,
    parentId: string | null,
    anchor: { pos?: string; siblingId?: number | string } | undefined,
  ): void {
    let container: HTMLElement;
    if (parentId === null) {
      container = this.opts.rootEl;
    } else {
      const parentRec = this.index.get(parentId);
      if (!parentRec) return;
      if (!parentRec.childrenEl) {
        const tag = parentRec.element.tagName.toLowerCase() === 'table' ? 'tbody' : 'div';
        const childrenSlot = this.opts.doc.createElement(tag);
        childrenSlot.setAttribute(DOM_CONTRACT_ATTRIBUTES.childrenSlot, 'true');
        parentRec.element.appendChild(childrenSlot);
        parentRec.childrenEl = childrenSlot;
      }
      container = parentRec.childrenEl;
    }

    const announcer =
      parentId === null
        ? container.querySelector(`[${DOM_CONTRACT_ATTRIBUTES.announcer}="true"]`)
        : null;

    if (!anchor || anchor.pos === 'firstChild') {
      const firstNonAnnouncer = container.firstChild === announcer ? null : container.firstChild;
      container.insertBefore(el, firstNonAnnouncer);
      return;
    }
    if (anchor.pos === 'afterSibling' && anchor.siblingId !== undefined) {
      const sibRec = this.index.get(String(anchor.siblingId));
      if (sibRec && sibRec.element.parentNode === container) {
        container.insertBefore(el, sibRec.element.nextSibling);
        return;
      }
    }
    container.insertBefore(el, announcer);
  }

  private buildOrReuseSubtree(
    node: RenderBlockMirror,
    parentId: string | null,
    seenIds: Set<string>,
  ): HTMLElement {
    const id = String(node.id);
    seenIds.add(id);
    const existing = this.index.get(id);
    const desiredTag = resolveBlockTagName(node.kind, node.role, node.attrs);

    if (existing && existing.element.tagName.toLowerCase() === desiredTag) {
      existing.parentId = parentId;
      existing.mirror = node;
      this.applyBlockAttributesAndSemantics(existing.element, node);
      this.syncBlockPrefixChrome(existing);
      if (node.class === 'island') {
        this.syncIslandBlock(existing.element, node);
      } else if (node.class === 'placeholder') {
        this.syncPlaceholderBlock(existing.element, node);
      } else if (node.kind === 'core.image') {
        this.syncImageBlock(existing.element, node);
      } else if (node.kind === 'core.table') {
        this.syncTableBlock(existing.element, node);
      } else if (id !== this.composingBlockId) {
        this.renderBlockInlineContent(existing);
      }
      this.syncBlockChildren(existing, node.children ?? [], seenIds);
      return existing.element;
    }

    return this.createFreshBlockSubtree(node, parentId, seenIds);
  }

  private createFreshBlockSubtree(
    node: RenderBlockMirror,
    parentId: string | null,
    seenIds?: Set<string>,
  ): HTMLElement {
    const id = String(node.id);
    seenIds?.add(id);
    const tag = resolveBlockTagName(node.kind, node.role, node.attrs);
    const el = this.opts.doc.createElement(tag);

    let contentEl: HTMLElement | null = null;
    if (node.class === 'text' || node.class === 'container' || (node.content && Array.isArray(node.content.runs))) {
      if (tag !== 'hr' && tag !== 'table' && tag !== 'tr' && tag !== 'figure') {
        if (tag === 'pre') {
          contentEl = this.opts.doc.createElement('code');
          contentEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.contentSlot, 'true');
          el.appendChild(contentEl);
        } else if ((node.children ?? []).length > 0 || node.class === 'container') {
          contentEl = this.opts.doc.createElement('div');
          contentEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.contentSlot, 'true');
          el.appendChild(contentEl);
        } else {
          contentEl = el;
        }
      }
    }

    const record: BlockDomRecord = {
      blockId: id,
      parentId,
      element: el,
      contentEl,
      childrenEl: null,
      fillerBr: null,
      runs: [],
      totalUtf16Len: 0,
      mirror: node,
    };

    this.applyBlockAttributesAndSemantics(el, node);
    this.syncBlockPrefixChrome(record);

    if (node.class === 'island') {
      this.syncIslandBlock(el, node);
    } else if (node.class === 'placeholder') {
      this.syncPlaceholderBlock(el, node);
    } else if (node.kind === 'core.image') {
      this.syncImageBlock(el, node);
    } else if (node.kind === 'core.table') {
      this.syncTableBlock(el, node);
    } else if (contentEl !== null) {
      this.renderBlockInlineContent(record);
    }

    this.index.set(record);
    this.syncBlockChildren(record, node.children ?? [], seenIds);
    return el;
  }

  private syncBlockChildren(
    record: BlockDomRecord,
    children: readonly RenderBlockMirror[],
    seenIds?: Set<string>,
  ): void {
    if (children.length === 0 && !record.childrenEl) return;
    if (children.length === 0 && record.childrenEl) {
      if (record.childrenEl.parentNode) {
        record.childrenEl.parentNode.removeChild(record.childrenEl);
      }
      record.childrenEl = null;
      return;
    }

    const parentTag = record.element.tagName.toLowerCase();
    if (!record.childrenEl) {
      if (parentTag === 'tr') {
        record.childrenEl = record.element;
      } else {
        const slotTag = parentTag === 'table' ? 'tbody' : 'div';
        const slot = this.opts.doc.createElement(slotTag);
        slot.setAttribute(DOM_CONTRACT_ATTRIBUTES.childrenSlot, 'true');
        record.element.appendChild(slot);
        record.childrenEl = slot;
      }
    }

    const container = record.childrenEl;
    const childElements: HTMLElement[] = [];
    for (const child of children) {
      childElements.push(this.buildOrReuseSubtree(child, record.blockId, seenIds ?? new Set()));
    }

    while (container.firstChild) {
      container.removeChild(container.firstChild);
    }
    for (const cel of childElements) {
      container.appendChild(cel);
    }
  }

  private applyBlockAttributesAndSemantics(el: HTMLElement, node: RenderBlockMirror): void {
    const id = String(node.id);
    el.setAttribute(DOM_CONTRACT_ATTRIBUTES.blockId, id);
    el.setAttribute(DOM_CONTRACT_ATTRIBUTES.blockKind, node.kind);
    el.setAttribute(DOM_CONTRACT_ATTRIBUTES.blockRole, node.role);
    const viewClass = typeof node.class === 'string' ? node.class : 'text';
    el.setAttribute(DOM_CONTRACT_ATTRIBUTES.blockClass, viewClass);
    if (typeof node.nestingDepth === 'number') {
      el.setAttribute(DOM_CONTRACT_ATTRIBUTES.nestingDepth, String(node.nestingDepth));
    }
    const rawHeadingLevel = node.attrs?.headingLevel ?? node.attrs?.level;
    if (typeof rawHeadingLevel === 'number') {
      el.setAttribute(DOM_CONTRACT_ATTRIBUTES.level, String(rawHeadingLevel));
    } else {
      el.removeAttribute(DOM_CONTRACT_ATTRIBUTES.level);
    }

    const marker = node.marker as { family?: string; style?: string; ordinal?: number; depth?: number; text?: string } | null | undefined;
    const formattedMarker = formatWireListMarker(marker);
    if (formattedMarker) {
      el.setAttribute(DOM_CONTRACT_ATTRIBUTES.listMarker, formattedMarker);
      if (marker?.style) {
        el.setAttribute(DOM_CONTRACT_ATTRIBUTES.listStyle, marker.style);
      }
    } else {
      el.removeAttribute(DOM_CONTRACT_ATTRIBUTES.listMarker);
      el.removeAttribute(DOM_CONTRACT_ATTRIBUTES.listStyle);
    }

    if (node.kind === 'core.todo_item') {
      el.setAttribute('data-ravz-checked', node.attrs?.checked === true ? 'true' : 'false');
    } else {
      el.removeAttribute('data-ravz-checked');
    }

    if (node.kind === 'core.toggle') {
      el.setAttribute('data-ravz-collapsed', node.attrs?.collapsed === true ? 'true' : 'false');
    } else {
      el.removeAttribute('data-ravz-collapsed');
    }

    if (node.kind === 'core.callout') {
      el.setAttribute('data-ravz-callout-tone', String(node.attrs?.calloutTone ?? node.attrs?.tone ?? 'info'));
    } else {
      el.removeAttribute('data-ravz-callout-tone');
    }

    const blockTextColor = node.attrs?.blockTextColor ?? node.attrs?.text_color;
    if (typeof blockTextColor === 'string' && blockTextColor.length > 0) {
      el.setAttribute('data-ravz-block-color', blockTextColor);
    } else {
      el.removeAttribute('data-ravz-block-color');
    }
    const blockBgColor = node.attrs?.blockBackgroundColor ?? node.attrs?.background_color;
    if (typeof blockBgColor === 'string' && blockBgColor.length > 0) {
      el.setAttribute('data-ravz-block-bg', blockBgColor);
    } else {
      el.removeAttribute('data-ravz-block-bg');
    }

    if (this.selectedBlockIds.has(id)) {
      el.setAttribute(DOM_CONTRACT_ATTRIBUTES.selected, 'true');
    } else {
      el.removeAttribute(DOM_CONTRACT_ATTRIBUTES.selected);
    }

    applyBlockSemantics(el, node.semantics as WireSemantics | undefined, node.kind, this.opts.messages);
  }

  private syncIslandBlock(el: HTMLElement, node: RenderBlockMirror): void {
    const id = String(node.id);
    const islandDesc = (node.island ?? {}) as {
      kind?: string;
      props?: Record<string, unknown>;
      fallbackText?: string;
      fallback?: { placeholderText?: string };
    };
    const islandKind = String(islandDesc.kind ?? node.kind);
    el.contentEditable = 'false';
    el.setAttribute('tabindex', '-1');
    el.setAttribute(DOM_CONTRACT_ATTRIBUTES.island, islandKind);
    applyCssomStyles(el, FUNCTIONAL_STYLE_CONTRACT.islandContainer);

    const supported = this.opts.islands.isSupported(islandKind);
    el.setAttribute(DOM_CONTRACT_ATTRIBUTES.islandSupported, String(supported));

    if (supported) {
      this.opts.islands.mountOrUpdate(
        id,
        islandKind,
        el,
        (islandDesc.props ?? node.attrs ?? {}) as Readonly<Record<string, unknown>>,
        node.editable,
      );
    } else {
      this.opts.islands.unmount(id);
      const fallbackText =
        islandDesc.fallbackText ??
        islandDesc.fallback?.placeholderText ??
        this.opts.messages.islandDefaultLabel({ kind: islandKind });
      el.textContent = fallbackText;
    }
  }

  private syncPlaceholderBlock(el: HTMLElement, node: RenderBlockMirror): void {
    el.contentEditable = 'false';
    const ph = (node.placeholder ?? {}) as { placeholderText?: string; originalKind?: string };
    const text =
      ph.placeholderText ??
      this.opts.messages.unsupportedBlockLabel({ kind: String(ph.originalKind ?? node.kind) });
    el.textContent = text;
  }

  private syncBlockPrefixChrome(record: BlockDomRecord): void {
    const el = record.element;
    const node = record.mirror;
    const existingControl = el.querySelector(':scope > [data-ravz-block-control]');

    const desiredControlKind =
      node.kind === 'core.todo_item'
        ? 'todo-checkbox'
        : node.kind === 'core.toggle'
          ? 'toggle-disclosure'
          : node.kind === 'core.callout'
            ? 'callout-icon'
            : node.kind === 'core.code'
              ? 'code-header'
              : null;

    if (!desiredControlKind) {
      if (existingControl && existingControl.parentNode === el) {
        el.removeChild(existingControl);
      }
      return;
    }

    // Guarantee a dedicated content slot child so prefix controls never share `contentEl` with text runs
    if (record.contentEl === el) {
      const slot = this.opts.doc.createElement('div');
      slot.setAttribute(DOM_CONTRACT_ATTRIBUTES.contentSlot, 'true');
      while (el.firstChild && el.firstChild !== record.childrenEl) {
        if (el.firstChild === existingControl) {
          el.removeChild(el.firstChild);
        } else {
          slot.appendChild(el.firstChild);
        }
      }
      el.insertBefore(slot, record.childrenEl ?? null);
      record.contentEl = slot;
    }

    let ctrl =
      existingControl && existingControl.getAttribute('data-ravz-block-control') === desiredControlKind
        ? (existingControl as HTMLElement)
        : null;

    if (!ctrl) {
      if (existingControl && existingControl.parentNode === el) {
        el.removeChild(existingControl);
      }
      // Use `span` (not `<button>`) for inline prefix controls inside `contenteditable` to avoid Chromium's button caret trap
      const tag = desiredControlKind === 'code-header' ? 'div' : 'span';
      ctrl = this.opts.doc.createElement(tag);
      ctrl.setAttribute('data-ravz-block-control', desiredControlKind);
      ctrl.setAttribute(DOM_CONTRACT_ATTRIBUTES.island, `core.control.${desiredControlKind}`);
      ctrl.contentEditable = 'false';
      ctrl.setAttribute('tabindex', '-1');
      applyCssomStyles(ctrl, FUNCTIONAL_STYLE_CONTRACT.nonEditableAtom);
      el.insertBefore(ctrl, record.contentEl ?? el.firstChild);
    }

    if (desiredControlKind === 'todo-checkbox') {
      const checked = node.attrs?.checked === true;
      ctrl.setAttribute('role', 'checkbox');
      ctrl.setAttribute('aria-checked', checked ? 'true' : 'false');
      ctrl.setAttribute('aria-label', checked ? 'Mark to-do incomplete' : 'Mark to-do complete');
      ctrl.setAttribute('data-checked', checked ? 'true' : 'false');
      ctrl.textContent = checked ? '✓' : '';
    } else if (desiredControlKind === 'toggle-disclosure') {
      const collapsed = node.attrs?.collapsed === true;
      ctrl.setAttribute('aria-expanded', collapsed ? 'false' : 'true');
      ctrl.setAttribute('aria-label', collapsed ? 'Expand toggle' : 'Collapse toggle');
      ctrl.setAttribute('data-collapsed', collapsed ? 'true' : 'false');
      ctrl.textContent = collapsed ? '▸' : '▾';
    } else if (desiredControlKind === 'callout-icon') {
      ctrl.setAttribute('aria-hidden', 'true');
      const customIcon =
        typeof node.attrs?.calloutIcon === 'string' && node.attrs.calloutIcon.trim().length > 0
          ? node.attrs.calloutIcon.trim()
          : '';
      if (customIcon && customIcon !== '💡') {
        ctrl.textContent = customIcon;
      } else {
        while (ctrl.firstChild) ctrl.removeChild(ctrl.firstChild);
        const svgNs = 'http://www.w3.org/2000/svg';
        const svg = this.opts.doc.createElementNS(svgNs, 'svg');
        svg.setAttribute('width', '18');
        svg.setAttribute('height', '18');
        svg.setAttribute('viewBox', '0 0 24 24');
        svg.setAttribute('fill', 'none');
        svg.setAttribute('stroke', 'currentColor');
        svg.setAttribute('stroke-width', '1.8');
        svg.setAttribute('stroke-linecap', 'round');
        svg.setAttribute('stroke-linejoin', 'round');
        const p1 = this.opts.doc.createElementNS(svgNs, 'path');
        p1.setAttribute('d', 'M9 18h6');
        const p2 = this.opts.doc.createElementNS(svgNs, 'path');
        p2.setAttribute('d', 'M10 22h4');
        const p3 = this.opts.doc.createElementNS(svgNs, 'path');
        p3.setAttribute('d', 'M15.09 14c.18-.98.65-1.74 1.41-2.5A4.65 4.65 0 0 0 18 8 6 6 0 0 0 6 8c0 1 .23 2.23 1.5 3.5A4.61 4.61 0 0 1 8.91 14');
        svg.appendChild(p1);
        svg.appendChild(p2);
        svg.appendChild(p3);
        ctrl.appendChild(svg);
      }
    } else if (desiredControlKind === 'code-header') {
      const rawLang = node.attrs?.codeLanguage ?? node.attrs?.language;
      const currentLang = typeof rawLang === 'string' && rawLang.length > 0 ? rawLang : 'plain';
      const currentLabel =
        CODE_LANGUAGES.find(([val]) => val === currentLang)?.[1] ?? currentLang;
      let triggerBtn = ctrl.querySelector(
        '[data-ravz-block-control="code-lang-trigger"]',
      ) as HTMLButtonElement | null;
      if (!triggerBtn) {
        triggerBtn = this.opts.doc.createElement('button');
        triggerBtn.type = 'button';
        triggerBtn.setAttribute('data-ravz-block-control', 'code-lang-trigger');
        triggerBtn.setAttribute('aria-haspopup', 'listbox');
        triggerBtn.setAttribute('aria-expanded', 'false');
        triggerBtn.setAttribute('aria-label', 'Select programming language');
        ctrl.appendChild(triggerBtn);

        const sep = this.opts.doc.createElement('span');
        sep.setAttribute('data-ravz-code-sep', 'true');
        sep.setAttribute('aria-hidden', 'true');
        ctrl.appendChild(sep);

        const copyBtn = this.opts.doc.createElement('button');
        copyBtn.type = 'button';
        copyBtn.setAttribute('data-ravz-block-control', 'code-copy');
        copyBtn.setAttribute('aria-label', 'Copy code');
        copyBtn.textContent = 'Copy';
        ctrl.appendChild(copyBtn);

        const menu = this.opts.doc.createElement('div');
        menu.setAttribute('data-ravz-block-control', 'code-lang-menu');
        menu.setAttribute('role', 'listbox');
        menu.setAttribute('aria-label', 'Programming languages');

        const searchWrap = this.opts.doc.createElement('div');
        searchWrap.setAttribute('data-ravz-menu-search', 'true');
        const searchInput = this.opts.doc.createElement('input');
        searchInput.type = 'search';
        searchInput.placeholder = 'Search language...';
        searchInput.setAttribute('data-ravz-block-control', 'code-lang-search');
        searchInput.setAttribute('aria-label', 'Search programming languages');
        searchWrap.appendChild(searchInput);
        menu.appendChild(searchWrap);

        const list = this.opts.doc.createElement('div');
        list.setAttribute('data-ravz-code-lang-list', 'true');
        for (const [val, label] of CODE_LANGUAGES) {
          const optBtn = this.opts.doc.createElement('button');
          optBtn.type = 'button';
          optBtn.setAttribute('role', 'option');
          optBtn.setAttribute('data-ravz-code-lang-option', val);
          optBtn.setAttribute('data-ravz-code-lang-label', label.toLowerCase());
          optBtn.textContent = label;
          list.appendChild(optBtn);
        }
        menu.appendChild(list);
        ctrl.appendChild(menu);
      }
      triggerBtn.textContent = `${currentLabel} ⌄`;
      triggerBtn.disabled = node.editable === false;
      const optBtns = ctrl.querySelectorAll('[data-ravz-code-lang-option]');
      for (const ob of Array.from(optBtns)) {
        const isCurrent = ob.getAttribute('data-ravz-code-lang-option') === currentLang;
        ob.setAttribute('aria-selected', isCurrent ? 'true' : 'false');
        ob.setAttribute('data-active', isCurrent ? 'true' : 'false');
      }
    }
  }

  private syncTableBlock(el: HTMLElement, node: RenderBlockMirror): void {
    el.contentEditable = 'false';
    const grid = node.tableGrid as WireTableGrid | null | undefined;

    // Preserve active cell focus if user is currently typing inside a cell of this table
    const activeEl = this.opts.doc.activeElement as HTMLElement | null;
    let activeCellKey: string | null = null;
    if (activeEl && el.contains(activeEl) && activeEl.hasAttribute('data-ravz-table-cell')) {
      activeCellKey = `${activeEl.getAttribute('data-ravz-table-row')}:${activeEl.getAttribute('data-ravz-table-col')}`;
    }

    while (el.firstChild) {
      el.removeChild(el.firstChild);
    }

    if (!grid || !Array.isArray(grid.rows) || grid.rows.length === 0) {
      return;
    }

    const headRows = grid.rows.filter((r) => r.isHeaderRow);
    const bodyRows = grid.rows.filter((r) => !r.isHeaderRow);
    const isEditable = node.editable !== false;

    const buildRow = (row: WireTableGridRow): HTMLTableRowElement => {
      const tr = this.opts.doc.createElement('tr');
      for (const cell of row.cells) {
        const colIdx = cell.pos?.colIndex ?? cell.slotIndex;
        const cellTag = row.isHeaderRow ? 'th' : 'td';
        const td = this.opts.doc.createElement(cellTag);
        const inputEl = this.opts.doc.createElement('input');
        inputEl.type = 'text';
        inputEl.setAttribute('data-ravz-table-cell', 'true');
        inputEl.setAttribute('data-ravz-table-block-id', String(node.id));
        inputEl.setAttribute('data-ravz-table-row', String(row.rowIndex));
        inputEl.setAttribute('data-ravz-table-col', String(colIdx));
        inputEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.island, 'core.table.cell');
        inputEl.readOnly = !isEditable;
        inputEl.setAttribute('aria-label', `Row ${row.rowIndex + 1}, Column ${colIdx + 1}`);
        inputEl.value = cell.text ?? '';
        td.appendChild(inputEl);
        tr.appendChild(td);
      }
      return tr;
    };

    if (headRows.length > 0) {
      const thead = this.opts.doc.createElement('thead');
      for (const r of headRows) thead.appendChild(buildRow(r));
      el.appendChild(thead);
    }
    const tbody = this.opts.doc.createElement('tbody');
    for (const r of bodyRows) tbody.appendChild(buildRow(r));
    el.appendChild(tbody);

    if (isEditable) {
      const cap = this.opts.doc.createElement('caption');
      cap.setAttribute('data-ravz-table-edge-controls', 'true');
      cap.setAttribute(DOM_CONTRACT_ATTRIBUTES.island, 'core.table.controls');

      const addColBtn = this.opts.doc.createElement('button');
      addColBtn.type = 'button';
      addColBtn.setAttribute('data-ravz-block-control', 'table-add-col');
      addColBtn.setAttribute('aria-label', 'Add column');
      addColBtn.setAttribute('title', 'Add column');
      addColBtn.textContent = '+';
      cap.appendChild(addColBtn);

      const addRowBtn = this.opts.doc.createElement('button');
      addRowBtn.type = 'button';
      addRowBtn.setAttribute('data-ravz-block-control', 'table-add-row');
      addRowBtn.setAttribute('aria-label', 'Add row');
      addRowBtn.setAttribute('title', 'Add row');
      addRowBtn.textContent = '+';
      cap.appendChild(addRowBtn);

      el.appendChild(cap);
    }

    if (activeCellKey) {
      const [rStr, cStr] = activeCellKey.split(':');
      const target = el.querySelector(
        `[data-ravz-table-cell="true"][data-ravz-table-row="${rStr}"][data-ravz-table-col="${cStr}"]`,
      ) as HTMLElement | null;
      target?.focus();
    }
  }

  private syncImageBlock(el: HTMLElement, node: RenderBlockMirror): void {
    el.contentEditable = 'false';
    while (el.firstChild) {
      el.removeChild(el.firstChild);
    }
    const assetId = String(node.attrs.assetId ?? node.attrs.src ?? '');
    const sem = (node.semantics ?? {}) as WireSemantics;
    const altText =
      typeof node.attrs.alt === 'string'
        ? node.attrs.alt
        : typeof sem.name === 'string'
          ? sem.name
          : '';
    const resolved = assetId && this.opts.resolveAsset ? this.opts.resolveAsset(assetId) : null;
    const safeSrc = resolved ? sanitizeAssetUrl(resolved.url, this.opts.urlPolicy) : null;

    const img = this.opts.doc.createElement('img');
    img.setAttribute('alt', resolved?.alt ?? altText);
    if (safeSrc) {
      img.setAttribute('src', safeSrc);
    }
    el.appendChild(img);

    if (typeof sem.description === 'string' && sem.description.length > 0) {
      const cap = this.opts.doc.createElement('figcaption');
      cap.textContent = sem.description;
      el.appendChild(cap);
    }
  }

  private renderBlockInlineContent(record: BlockDomRecord): void {
    const slot = record.contentEl;
    if (!slot) return;
    while (slot.firstChild) {
      slot.removeChild(slot.firstChild);
    }

    const rawRuns = ((record.mirror.content?.runs ?? []) as readonly RawRunWire[]);
    const blockDecs: WireDecorationSpan[] = [];
    for (const d of this.decorationsById.values()) {
      if (d.blockId === record.blockId && d.end > d.start) {
        blockDecs.push(d);
      }
    }

    // Colorful zero-dependency multi-language syntax highlighting for `core.code` blocks
    if (record.mirror.kind === 'core.code') {
      const rawLang = record.mirror.attrs?.codeLanguage ?? record.mirror.attrs?.language;
      const lang = typeof rawLang === 'string' && rawLang.length > 0 ? rawLang : 'plain';
      if (lang !== 'plain') {
        const fullCode = rawRuns.map((r) => (r.hardBreak ? '\n' : r.text ?? '')).join('');
        const tokens = tokenizeCode(fullCode, lang);
        if (tokens.length > 0) {
          const domSpans: RunDomSpan[] = [];
          let cursor = 0;
          for (const tok of tokens) {
            if (tok.start > cursor) {
              const gap = fullCode.slice(cursor, tok.start);
              const tn = this.opts.doc.createTextNode(gap);
              slot.appendChild(tn);
              domSpans.push({ kind: 'text', domNode: tn, startUtf16: cursor, endUtf16: tok.start, text: gap });
            }
            const seg = fullCode.slice(tok.start, tok.end);
            const tn = this.opts.doc.createTextNode(seg);
            const span = this.opts.doc.createElement('span');
            span.setAttribute('data-ravz-syntax', tok.kind);
            span.appendChild(tn);
            slot.appendChild(span);
            domSpans.push({ kind: 'text', domNode: tn, startUtf16: tok.start, endUtf16: tok.end, text: seg });
            cursor = tok.end;
          }
          if (cursor < fullCode.length) {
            const tail = fullCode.slice(cursor);
            const tn = this.opts.doc.createTextNode(tail);
            slot.appendChild(tn);
            domSpans.push({ kind: 'text', domNode: tn, startUtf16: cursor, endUtf16: fullCode.length, text: tail });
          }
          record.fillerBr = null;
          record.element.removeAttribute(DOM_CONTRACT_ATTRIBUTES.empty);
          record.runs = domSpans;
          record.totalUtf16Len = fullCode.length;
          this.syncAutoBlockDirection(record.element, record.mirror, fullCode);
          this.index.set(record);
          return;
        }
      }
    }

    const domSpans: RunDomSpan[] = [];
    let pos = 0;
    let plainBuf = '';

    for (const run of rawRuns) {
      if (run.hardBreak) {
        const br = this.opts.doc.createElement('br');
        br.setAttribute(DOM_CONTRACT_ATTRIBUTES.hardBreak, 'true');
        slot.appendChild(br);
        domSpans.push({
          kind: 'hardBreak',
          domNode: br,
          startUtf16: pos,
          endUtf16: pos + 1,
          text: '\n',
        });
        plainBuf += '\n';
        pos += 1;
        continue;
      }

      if (run.atom !== null && run.atom !== undefined) {
        const atomSpan = this.opts.doc.createElement('span');
        const atomKind = String(run.atom.kind ?? 'atom');
        atomSpan.contentEditable = 'false';
        atomSpan.setAttribute(DOM_CONTRACT_ATTRIBUTES.atom, atomKind);
        applyCssomStyles(atomSpan, FUNCTIONAL_STYLE_CONTRACT.nonEditableAtom);
        const label =
          typeof run.atom.label === 'string'
            ? run.atom.label
            : typeof run.text === 'string' && run.text.length > 0
              ? run.text
              : `[${atomKind}]`;
        atomSpan.textContent = label;
        slot.appendChild(atomSpan);
        domSpans.push({
          kind: 'atom',
          domNode: atomSpan,
          startUtf16: pos,
          endUtf16: pos + 1,
          text: '\ufffc',
        });
        plainBuf += '\ufffc';
        pos += 1;
        continue;
      }

      const runText = run.text ?? '';
      if (runText.length === 0) continue;

      // Split run by decoration boundaries if decorations overlap `[pos, pos + runText.length)`
      const rStart = pos;
      const rEnd = pos + runText.length;
      const cutPoints = new Set<number>([rStart, rEnd]);
      for (const dec of blockDecs) {
        if (dec.start > rStart && dec.start < rEnd) cutPoints.add(dec.start);
        if (dec.end > rStart && dec.end < rEnd) cutPoints.add(dec.end);
      }
      const sortedCuts = Array.from(cutPoints).sort((a, b) => a - b);

      for (let ci = 0; ci < sortedCuts.length - 1; ci++) {
        const segStart = sortedCuts[ci]!;
        const segEnd = sortedCuts[ci + 1]!;
        const sliceStr = runText.slice(segStart - rStart, segEnd - rStart);
        const activeDecRoles = blockDecs
          .filter((d) => d.start <= segStart && d.end >= segEnd)
          .map((d) => d.role);

        const textNode = this.opts.doc.createTextNode(sliceStr);
        const wrapped = this.wrapStyledInlineNode(textNode, run, activeDecRoles);
        slot.appendChild(wrapped);
        domSpans.push({
          kind: 'text',
          domNode: textNode,
          startUtf16: segStart,
          endUtf16: segEnd,
          text: sliceStr,
        });
      }

      plainBuf += runText;
      pos = rEnd;
    }

    if (domSpans.length === 0) {
      const filler = this.opts.doc.createElement('br');
      filler.setAttribute(DOM_CONTRACT_ATTRIBUTES.filler, 'true');
      slot.appendChild(filler);
      record.fillerBr = filler;
      record.element.setAttribute(DOM_CONTRACT_ATTRIBUTES.empty, 'true');
    } else {
      record.fillerBr = null;
      record.element.removeAttribute(DOM_CONTRACT_ATTRIBUTES.empty);
      // If the block ends with a hardBreak `<br>`, append a trailing filler `<br>` so the empty trailing line is visible
      const lastSpan = domSpans[domSpans.length - 1];
      if (lastSpan && lastSpan.kind === 'hardBreak') {
        const trailing = this.opts.doc.createElement('br');
        trailing.setAttribute(DOM_CONTRACT_ATTRIBUTES.filler, 'true');
        slot.appendChild(trailing);
        record.fillerBr = trailing;
      }
    }

    record.runs = domSpans;
    record.totalUtf16Len = pos;
    this.syncAutoBlockDirection(record.element, record.mirror, plainBuf);
    this.index.set(record);
  }

  private wrapStyledInlineNode(
    leafText: Text,
    run: RawRunWire,
    decorationRoles: readonly string[],
  ): Node {
    let current: Node = leafText;

    for (const styleItem of run.styles ?? []) {
      const { role, param } = extractStyleRoleName(styleItem);
      if (!role || role === 'inline.link') continue;
      const { tag, markName } = resolveInlineRoleTag(role);
      const wrapper = this.opts.doc.createElement(tag);
      wrapper.setAttribute(DOM_CONTRACT_ATTRIBUTES.mark, markName);
      wrapper.setAttribute(DOM_CONTRACT_ATTRIBUTES.inlineRole, role);
      if (param && markName === 'textColor') {
        wrapper.setAttribute(DOM_CONTRACT_ATTRIBUTES.textColor, param);
      } else if (param && markName === 'highlight') {
        wrapper.setAttribute(DOM_CONTRACT_ATTRIBUTES.highlightColor, param);
      }
      wrapper.appendChild(current);
      current = wrapper;
    }

    if (run.link && typeof run.link === 'object') {
      const classification = run.link.classification ?? 'safe';
      const safeHref =
        classification === 'safe' ? sanitizeLinkUrl(run.link.href, this.opts.urlPolicy) : null;
      if (safeHref) {
        const a = this.opts.doc.createElement('a');
        a.setAttribute('href', safeHref);
        a.setAttribute('rel', this.opts.urlPolicy?.defaultLinkRel ?? 'noopener noreferrer');
        const target = this.opts.urlPolicy?.defaultLinkTarget;
        if (target) {
          a.setAttribute('target', target);
        }
        if (typeof run.link.title === 'string' && run.link.title.length > 0) {
          a.setAttribute('title', run.link.title);
        }
        a.setAttribute(DOM_CONTRACT_ATTRIBUTES.mark, 'link');
        a.appendChild(current);
        current = a;
      } else {
        // Unsafe or unknown link is rendered strictly as inert presentation text (`REN-009`)
        const inert = this.opts.doc.createElement('span');
        inert.setAttribute('role', 'presentation');
        inert.setAttribute(DOM_CONTRACT_ATTRIBUTES.inlineRole, 'inline.link_inert');
        inert.appendChild(current);
        current = inert;
      }
    }

    if (decorationRoles.length > 0) {
      const decSpan = this.opts.doc.createElement('span');
      decSpan.setAttribute(DOM_CONTRACT_ATTRIBUTES.decoration, decorationRoles.join(' '));
      decSpan.appendChild(current);
      current = decSpan;
    }

    return current;
  }

  private syncAutoBlockDirection(el: HTMLElement, node: RenderBlockMirror, plainText: string): void {
    const sem = node.semantics as WireSemantics | undefined;
    if (sem?.direction === 'rtl' || sem?.direction === 'ltr') {
      el.setAttribute('dir', sem.direction);
      return;
    }
    el.setAttribute('dir', plainText.length > 0 ? detectAutomaticDirection(plainText) : 'auto');
  }

  private syncSurfaceEmptyPlaceholderState(): void {
    const blocks = Array.from(this.index.values());
    const isSingleEmptyParagraph =
      blocks.length === 1 &&
      blocks[0]!.mirror.kind === 'core.paragraph' &&
      blocks[0]!.totalUtf16Len === 0;
    if (isSingleEmptyParagraph && this.opts.placeholder) {
      this.opts.rootEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.placeholder, this.opts.placeholder);
      this.opts.rootEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.empty, 'true');
    } else {
      this.opts.rootEl.removeAttribute(DOM_CONTRACT_ATTRIBUTES.placeholder);
      if (blocks.length > 0) {
        this.opts.rootEl.removeAttribute(DOM_CONTRACT_ATTRIBUTES.empty);
      } else {
        this.opts.rootEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.empty, 'true');
      }
    }
  }

  private spliceRunsUtf16(
    runs: readonly RawRunWire[],
    offset: number,
    deletedLen: number,
    inserted: readonly RawRunWire[],
  ): readonly RawRunWire[] {
    const prefix: RawRunWire[] = [];
    const suffix: RawRunWire[] = [];
    const delEnd = offset + deletedLen;
    let pos = 0;
    for (const r of runs) {
      const len = r.hardBreak || r.atom ? 1 : (r.text ?? '').length;
      const start = pos;
      const end = pos + len;
      pos = end;
      if (end <= offset) {
        prefix.push(r);
      } else if (start >= delEnd) {
        suffix.push(r);
      } else {
        if (start < offset && !r.hardBreak && !r.atom) {
          prefix.push({ ...r, text: (r.text ?? '').slice(0, offset - start) });
        }
        if (end > delEnd && !r.hardBreak && !r.atom) {
          suffix.push({ ...r, text: (r.text ?? '').slice(delEnd - start) });
        }
      }
    }
    return this.coalesceRawRuns([...prefix, ...inserted, ...suffix]);
  }

  private restyleRunsUtf16(
    runs: readonly RawRunWire[],
    start: number,
    end: number,
    addStyles: readonly unknown[],
    removeRoles: ReadonlySet<string>,
    hasAddLink: boolean,
    addLink: RawRunWire['link'],
  ): readonly RawRunWire[] {
    const out: RawRunWire[] = [];
    let pos = 0;
    for (const r of runs) {
      const len = r.hardBreak || r.atom ? 1 : (r.text ?? '').length;
      const rStart = pos;
      const rEnd = pos + len;
      pos = rEnd;
      if (rEnd <= start || rStart >= end || r.hardBreak || r.atom) {
        out.push(r);
        continue;
      }
      const txt = r.text ?? '';
      if (rStart < start) {
        out.push({ ...r, text: txt.slice(0, start - rStart) });
      }
      const midText = txt.slice(Math.max(0, start - rStart), Math.min(len, end - rStart));
      const kept = (r.styles ?? []).filter((s) => !removeRoles.has(extractStyleRoleName(s).role));
      const merged = [...kept];
      for (const ns of addStyles) {
        if (!merged.some((es) => JSON.stringify(es) === JSON.stringify(ns))) {
          merged.push(ns);
        }
      }
      out.push({
        ...r,
        text: midText,
        styles: merged,
        link: hasAddLink ? (addLink ?? null) : removeRoles.has('inline.link') ? null : (r.link ?? null),
      });
      if (rEnd > end) {
        out.push({ ...r, text: txt.slice(end - rStart) });
      }
    }
    return this.coalesceRawRuns(out);
  }

  private coalesceRawRuns(runs: readonly RawRunWire[]): readonly RawRunWire[] {
    const out: RawRunWire[] = [];
    for (const r of runs) {
      if (!r.hardBreak && !r.atom && (r.text ?? '').length === 0) continue;
      const prev = out[out.length - 1];
      if (
        prev &&
        !prev.hardBreak &&
        !r.hardBreak &&
        !prev.atom &&
        !r.atom &&
        JSON.stringify(prev.styles ?? []) === JSON.stringify(r.styles ?? []) &&
        JSON.stringify(prev.link ?? null) === JSON.stringify(r.link ?? null)
      ) {
        out[out.length - 1] = { ...prev, text: (prev.text ?? '') + (r.text ?? '') };
      } else {
        out.push(r);
      }
    }
    return out;
  }

  /**
   * Extracts a `contracts/schemas/v1/render/projection.schema.json`-conformant `RenderProjection`
   * directly from the materialized DOM + index (`REN-005`).
   */
  public extractProjection(selection: Record<string, unknown> = { kind: 'none' }): Record<string, unknown> {
    const ctx = (this.currentTree?.context ?? {}) as Record<string, unknown>;
    const blocks: Record<string, unknown>[] = [];

    const visitDomOrder = (container: Element, parentId: string | null): void => {
      for (let el = container.firstElementChild; el !== null; el = el.nextElementSibling) {
        if (el.getAttribute(DOM_CONTRACT_ATTRIBUTES.announcer) === 'true') continue;
        const bid = el.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
        if (!bid) continue;
        const rec = this.index.get(bid);
        if (!rec) continue;
        const m = rec.mirror;
        const text =
          m.class === 'island' || m.class === 'placeholder'
            ? ''
            : rec.runs.map((s) => s.text).join('');

        let islandProj: Record<string, unknown> | null = null;
        if (m.class === 'island' && m.island && typeof m.island === 'object') {
          const idesc = m.island as Record<string, unknown>;
          const ikind = String(idesc.kind ?? m.kind);
          const supported = this.opts.islands.isSupported(ikind);
          islandProj = {
            kind: ikind,
            supported,
            ...(supported ? {} : { fallbackRole: 'block.unsupported' }),
          };
        }

        blocks.push({
          id: m.id,
          parentId: parentId === null ? null : Number.isNaN(Number(parentId)) ? parentId : Number(parentId),
          kind: m.kind,
          class: m.class ?? 'text',
          role: m.role,
          nestingDepth: m.nestingDepth ?? 1,
          editable: m.editable,
          attrs: m.attrs ?? {},
          marker: m.marker ?? null,
          table: m.table ?? null,
          semantics: m.semantics ?? {},
          text,
          textLen: text.length,
          styleSpans: [],
          decorationSpans: Array.from(this.decorationsById.values()).filter((d) => d.blockId === bid),
          widgets: [],
          island: islandProj,
          placeholder: (m.placeholder as Record<string, unknown> | null | undefined) ?? null,
        });

        if (rec.childrenEl) {
          visitDomOrder(rec.childrenEl, bid);
        }
      }
    };

    visitDomOrder(this.opts.rootEl, null);

    return {
      epoch: this.currentTree?.epoch ?? this.currentEpoch ?? 1,
      offsetUnit: String(ctx.offsetUnit ?? 'utf16'),
      themeMode: String(ctx.themeMode ?? 'light'),
      editable: Boolean(ctx.editable ?? true),
      selection,
      composition: (ctx.composition as Record<string, unknown> | null | undefined) ?? null,
      blocks,
    };
  }
}
