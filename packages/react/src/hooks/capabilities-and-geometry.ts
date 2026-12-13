"use client";

/**
 * Rich engine capability, schema feature, surface geometry, shortcut lookup, and preload hooks
 * (`@ravz/react/src/hooks/capabilities-and-geometry.ts`, Phase 7 §22.4 Layer 1 additive public API).
 */

import { useCallback, useContext, useMemo } from 'react';
import {
  preloadWasm,
  type CoreWasmLoadOptions,
  type MarkKindWire,
  type RenderBlockMirror,
  type RenderTreeMirror,
  type WirePosition,
  type WireSelection,
} from '@ravz/core';
import type { LogicalSelectionRect, WebGeometryPort } from '@ravz/web';
import { RavzInternalContext } from '../provider/provider';
import { isDevelopmentMode } from '../ssr';
import { useEditorState } from './hooks';

/** @public */
export interface ActiveLinkSummary {
  readonly href: string;
  readonly title: string | null;
}

/** @public */
export interface TableContextSummary {
  readonly blockId: string;
  readonly columns: number;
  readonly rows: number;
  readonly hasHeaderRow: boolean;
}

/** @public */
export interface SchemaFeatures {
  readonly blockKinds: readonly string[];
  readonly headingLevels: readonly number[];
  readonly hasAlignment: boolean;
  readonly marks: readonly MarkKindWire[];
}

/** @public */
export interface CapabilityDetails {
  readonly activeBlockId: string | null;
  readonly activeBlockType: string | null;
  readonly headingLevel: number | null;
  readonly todoChecked: boolean | null;
  readonly activeLink: ActiveLinkSummary | null;
  readonly activeMarks: readonly MarkKindWire[];
  readonly partialMarks: readonly MarkKindWire[];
  readonly canToggleMarks: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly canIndent: boolean;
  readonly canOutdent: boolean;
  readonly canSplit: boolean;
  readonly isComposing: boolean;
  readonly readOnly: boolean;
  readonly tableContext: TableContextSummary | null;
  readonly refusalReasons: Readonly<Record<string, string>>;
}

const DEFAULT_SCHEMA_FEATURES: SchemaFeatures = Object.freeze({
  blockKinds: Object.freeze([
    'core.bookmark',
    'core.bullet_list_item',
    'core.callout',
    'core.code',
    'core.divider',
    'core.file',
    'core.heading',
    'core.image',
    'core.numbered_list_item',
    'core.paragraph',
    'core.quote',
    'core.table',
    'core.todo_item',
    'core.toggle',
  ]),
  headingLevels: Object.freeze([1, 2, 3]),
  hasAlignment: false,
  marks: Object.freeze([
    'bold',
    'italic',
    'underline',
    'strikethrough',
    'code',
    'link',
    'textColor',
    'highlight',
  ] as const),
});

const EMPTY_CAPABILITY_DETAILS: CapabilityDetails = Object.freeze({
  activeBlockId: null,
  activeBlockType: null,
  headingLevel: null,
  todoChecked: null,
  activeLink: null,
  activeMarks: Object.freeze([]),
  partialMarks: Object.freeze([]),
  canToggleMarks: false,
  canUndo: false,
  canRedo: false,
  canIndent: false,
  canOutdent: false,
  canSplit: false,
  isComposing: false,
  readOnly: false,
  tableContext: null,
  refusalReasons: Object.freeze({}),
});

function parseCapabilityDetails(
  rawCaps: Readonly<Record<string, unknown>>,
  snapMode: 'editable' | 'readOnly',
  snapHistory: { readonly canUndo: boolean; readonly canRedo: boolean },
  isComposing: boolean,
): CapabilityDetails {
  const readOnly = rawCaps.readOnly === true || snapMode === 'readOnly';
  const activeBlockId = typeof rawCaps.activeBlockId === 'string' ? rawCaps.activeBlockId : null;
  const activeBlockType = typeof rawCaps.activeBlockType === 'string' ? rawCaps.activeBlockType : null;
  const headingLevel = typeof rawCaps.headingLevel === 'number' ? rawCaps.headingLevel : null;
  const todoChecked = typeof rawCaps.todoChecked === 'boolean' ? rawCaps.todoChecked : null;

  const rawLink = rawCaps.activeLink;
  const activeLink: ActiveLinkSummary | null =
    rawLink && typeof rawLink === 'object' && typeof (rawLink as { href?: unknown }).href === 'string'
      ? Object.freeze({
          href: (rawLink as { href: string }).href,
          title:
            typeof (rawLink as { title?: unknown }).title === 'string'
              ? (rawLink as { title: string }).title
              : null,
        })
      : null;

  const activeMarks = Array.isArray(rawCaps.activeMarks)
    ? Object.freeze(rawCaps.activeMarks.filter((m): m is MarkKindWire => typeof m === 'string'))
    : EMPTY_CAPABILITY_DETAILS.activeMarks;
  const partialMarks = Array.isArray(rawCaps.partialMarks)
    ? Object.freeze(rawCaps.partialMarks.filter((m): m is MarkKindWire => typeof m === 'string'))
    : EMPTY_CAPABILITY_DETAILS.partialMarks;

  const rawTable = rawCaps.tableContext;
  const tableContext: TableContextSummary | null =
    rawTable &&
    typeof rawTable === 'object' &&
    typeof (rawTable as { blockId?: unknown }).blockId === 'string'
      ? Object.freeze({
          blockId: (rawTable as { blockId: string }).blockId,
          columns: Number((rawTable as { columns?: unknown }).columns ?? 0),
          rows: Number((rawTable as { rows?: unknown }).rows ?? 0),
          hasHeaderRow: (rawTable as { hasHeaderRow?: unknown }).hasHeaderRow === true,
        })
      : null;

  const rawReasons = rawCaps.refusalReasons;
  const refusalReasons: Record<string, string> = {};
  if (rawReasons && typeof rawReasons === 'object') {
    for (const [k, v] of Object.entries(rawReasons as Record<string, unknown>)) {
      if (typeof v === 'string') refusalReasons[k] = v;
    }
  }

  return Object.freeze({
    activeBlockId,
    activeBlockType,
    headingLevel,
    todoChecked,
    activeLink,
    activeMarks,
    partialMarks,
    canToggleMarks: rawCaps.canToggleMarks === true && !readOnly,
    canUndo: rawCaps.canUndo === true || (!readOnly && snapHistory.canUndo),
    canRedo: rawCaps.canRedo === true || (!readOnly && snapHistory.canRedo),
    canIndent: rawCaps.canIndent === true && !readOnly,
    canOutdent: rawCaps.canOutdent === true && !readOnly,
    canSplit: rawCaps.canSplit === true && !readOnly,
    isComposing: rawCaps.isComposing === true || isComposing,
    readOnly,
    tableContext,
    refusalReasons: Object.freeze(refusalReasons),
  });
}

function capabilityDetailsEqual(a: CapabilityDetails, b: CapabilityDetails): boolean {
  if (
    a.activeBlockId !== b.activeBlockId ||
    a.activeBlockType !== b.activeBlockType ||
    a.headingLevel !== b.headingLevel ||
    a.todoChecked !== b.todoChecked ||
    a.canToggleMarks !== b.canToggleMarks ||
    a.canUndo !== b.canUndo ||
    a.canRedo !== b.canRedo ||
    a.canIndent !== b.canIndent ||
    a.canOutdent !== b.canOutdent ||
    a.canSplit !== b.canSplit ||
    a.isComposing !== b.isComposing ||
    a.readOnly !== b.readOnly
  ) {
    return false;
  }
  if (a.activeLink?.href !== b.activeLink?.href || a.activeLink?.title !== b.activeLink?.title) {
    return false;
  }
  if (
    a.tableContext?.blockId !== b.tableContext?.blockId ||
    a.tableContext?.columns !== b.tableContext?.columns ||
    a.tableContext?.rows !== b.tableContext?.rows ||
    a.tableContext?.hasHeaderRow !== b.tableContext?.hasHeaderRow
  ) {
    return false;
  }
  if (a.activeMarks.length !== b.activeMarks.length || a.activeMarks.some((m, i) => m !== b.activeMarks[i])) {
    return false;
  }
  if (a.partialMarks.length !== b.partialMarks.length || a.partialMarks.some((m, i) => m !== b.partialMarks[i])) {
    return false;
  }
  const aKeys = Object.keys(a.refusalReasons);
  const bKeys = Object.keys(b.refusalReasons);
  if (aKeys.length !== bKeys.length) return false;
  for (const k of aKeys) {
    if (a.refusalReasons[k] !== b.refusalReasons[k]) return false;
  }
  return true;
}

/**
 * Subscribes to the full engine capability snapshot (active/partial marks, active block type,
 * active link, table context, and typed refusal reasons) with structural equality so typing
 * without capability changes causes zero re-renders (`Phase 7 §15.2`, `§22.4`).
 * @public
 */
export function useCapabilityDetails(): CapabilityDetails {
  return useEditorState(
    (snap) =>
      parseCapabilityDetails(
        snap.capabilities,
        snap.mode,
        snap.history,
        snap.composition !== null,
      ),
    capabilityDetailsEqual,
  );
}

function schemaFeaturesEqual(a: SchemaFeatures, b: SchemaFeatures): boolean {
  return (
    a.hasAlignment === b.hasAlignment &&
    a.blockKinds.length === b.blockKinds.length &&
    a.blockKinds.every((k, i) => k === b.blockKinds[i]) &&
    a.headingLevels.length === b.headingLevels.length &&
    a.headingLevels.every((l, i) => l === b.headingLevels[i]) &&
    a.marks.length === b.marks.length &&
    a.marks.every((m, i) => m === b.marks[i])
  );
}

/**
 * Subscribes to the active engine schema feature inventory (`blockKinds`, `headingLevels`,
 * `hasAlignment`, `marks`). Never fabricates unsupported features (`Phase 7 §9.4`, `§22.4`).
 * @public
 */
export function useSchemaFeatures(): SchemaFeatures {
  return useEditorState((snap) => {
    const raw = snap.capabilities.schemaFeatures;
    if (!raw || typeof raw !== 'object') {
      return DEFAULT_SCHEMA_FEATURES;
    }
    const obj = raw as Record<string, unknown>;
    const blockKinds = Array.isArray(obj.blockKinds)
      ? Object.freeze(obj.blockKinds.filter((x): x is string => typeof x === 'string'))
      : DEFAULT_SCHEMA_FEATURES.blockKinds;
    const headingLevels = Array.isArray(obj.headingLevels)
      ? Object.freeze(obj.headingLevels.filter((x): x is number => typeof x === 'number'))
      : DEFAULT_SCHEMA_FEATURES.headingLevels;
    const marks = Array.isArray(obj.marks)
      ? Object.freeze(obj.marks.filter((x): x is MarkKindWire => typeof x === 'string'))
      : DEFAULT_SCHEMA_FEATURES.marks;
    return Object.freeze({
      blockKinds,
      headingLevels,
      hasAlignment: obj.hasAlignment === true,
      marks,
    });
  }, schemaFeaturesEqual);
}

/** @public */
export interface SurfaceGeometryBridge {
  readonly getGeometry: () => WebGeometryPort | null;
  readonly getSelectionRects: (selection?: WireSelection) => readonly LogicalSelectionRect[];
  readonly getCaretRect: (position?: WirePosition) => LogicalSelectionRect | null;
  readonly getBlockRect: (blockId: string) => LogicalSelectionRect | null;
  readonly getBlockIdAtPoint: (clientX: number, clientY: number) => string | null;
  readonly getSurfaceElement: () => HTMLElement | null;
}

/**
 * Public Layer 1 bridge to the active `@ravz/web` `WebGeometryPort` (`Phase 7 §10.4`, `§10.8`, `§10.9`).
 * Lets floating surfaces and single-instance block handles query geometry without inspecting DOM internals.
 * @public
 */
export function useSurfaceGeometry(): SurfaceGeometryBridge {
  const ctx = useContext(RavzInternalContext);

  const getGeometry = useCallback((): WebGeometryPort | null => {
    const surf = ctx?.getActiveSurface();
    return surf && !surf.isDisposed ? surf.geometry : null;
  }, [ctx]);

  const getSelectionRects = useCallback(
    (selection?: WireSelection): readonly LogicalSelectionRect[] => {
      const geo = getGeometry();
      return geo ? geo.selectionRects(selection) : Object.freeze([]);
    },
    [getGeometry],
  );

  const getCaretRect = useCallback(
    (position?: WirePosition): LogicalSelectionRect | null => {
      const geo = getGeometry();
      return geo ? geo.caretRect(position) : null;
    },
    [getGeometry],
  );

  const getBlockRect = useCallback(
    (blockId: string): LogicalSelectionRect | null => {
      const geo = getGeometry();
      return geo ? geo.blockRect(blockId) : null;
    },
    [getGeometry],
  );

  const getBlockIdAtPoint = useCallback(
    (clientX: number, clientY: number): string | null => {
      const geo = getGeometry();
      return geo ? geo.blockIdAtPoint(clientX, clientY) : null;
    },
    [getGeometry],
  );

  const getSurfaceElement = useCallback((): HTMLElement | null => {
    const surf = ctx?.getActiveSurface();
    return surf && !surf.isDisposed ? surf.element : null;
  }, [ctx]);

  return useMemo<SurfaceGeometryBridge>(
    () =>
      Object.freeze({
        getGeometry,
        getSelectionRects,
        getCaretRect,
        getBlockRect,
        getBlockIdAtPoint,
        getSurfaceElement,
      }),
    [getGeometry, getSelectionRects, getCaretRect, getBlockRect, getBlockIdAtPoint, getSurfaceElement],
  );
}

/** @public */
export type PlatformShortcutHint = 'apple' | 'standard' | 'unknown';

const BUILTIN_SHORTCUTS_CANONICAL: Readonly<Record<string, string>> = Object.freeze({
  bold: 'Mod+B',
  italic: 'Mod+I',
  underline: 'Mod+U',
  strikethrough: 'Mod+Shift+X',
  code: 'Mod+E',
  link: 'Mod+K',
  undo: 'Mod+Z',
  redo: 'Mod+Shift+Z',
  indent: 'Tab',
  outdent: 'Shift+Tab',
  'selection-toolbar': 'Alt+Shift+T',
  'block-menu': 'Alt+Shift+B',
});

/**
 * Formats a canonical engine chord (`Mod+B`, `Mod+Shift+Z`) for the active platform.
 * Returns `null` when `platform === 'unknown'` (SSR) to guarantee zero hydration mismatch (`§14.4`).
 * @public
 */
export function formatShortcutChord(
  canonicalChord: string | null | undefined,
  platform: PlatformShortcutHint,
): string | null {
  if (!canonicalChord || platform === 'unknown') return null;
  if (platform === 'apple') {
    return canonicalChord
      .replace(/\bMod\+/g, '⌘')
      .replace(/\bShift\+/g, '⇧')
      .replace(/\bAlt\+/g, '⌥')
      .replace(/\bCtrl\+/g, '⌃');
  }
  return canonicalChord.replace(/\bMod\+/g, 'Ctrl+');
}

/**
 * Returns the effective shortcut map combining built-in engine keybindings with host overrides
 * (`Phase 7 §10.1 Rule 6`, `§10.13`).
 * @public
 */
export function useEffectiveShortcuts(
  platform: PlatformShortcutHint,
  overrides?: Readonly<Record<string, string | null>> | undefined,
): Readonly<Record<string, string | null>> {
  return useMemo(() => {
    const out: Record<string, string | null> = {};
    for (const [k, chord] of Object.entries(BUILTIN_SHORTCUTS_CANONICAL)) {
      const effective = overrides && k in overrides ? overrides[k] : chord;
      out[k] = formatShortcutChord(effective, platform);
    }
    if (overrides) {
      for (const [k, chord] of Object.entries(overrides)) {
        if (!(k in out)) {
          out[k] = formatShortcutChord(chord, platform);
        }
      }
    }
    return Object.freeze(out);
  }, [platform, overrides]);
}

/**
 * Starts fetching and compiling the Ravz WASM engine early so `<RavzEditor>` mounts faster (`§11.5`).
 * Safe to invoke on the server (no-ops cleanly) or multiple times on the client.
 * @public
 */
export async function preloadRavz(options?: CoreWasmLoadOptions): Promise<void> {
  if (typeof window === 'undefined' && typeof WebAssembly === 'undefined') {
    return;
  }
  await preloadWasm(options);
}

const SINGLETON_KEY = Symbol.for('ravz.react.singletonToken');
const THIS_MODULE_TOKEN = Symbol('ravz.react.instance');

/**
 * Detects duplicate bundled copies of `@ravz/react` in development mode (`§3.2 Rule 3`, `§17.2`).
 * Returns `true` when only a single copy is loaded, `false` when a duplicate copy is detected.
 * @public
 */
export function assertSingleReactCopy(): boolean {
  const g = globalThis as Record<symbol, unknown>;
  if (g[SINGLETON_KEY] === undefined) {
    g[SINGLETON_KEY] = THIS_MODULE_TOKEN;
    return true;
  }
  if (g[SINGLETON_KEY] !== THIS_MODULE_TOKEN) {
    if (isDevelopmentMode()) {
      console.error(
        '[ravz] Duplicate copy of @ravz/react detected in module graph. Ensure @ravz/react is deduped as a peerDependency so React context is shared.',
      );
    }
    return false;
  }
  return true;
}

/** @experimental */
export interface DocumentStats {
  readonly words: number;
  readonly characters: number;
  readonly blocks: number;
  readonly readingMinutes: number;
}

/** @experimental */
export interface OutlineEntry {
  readonly blockId: string;
  readonly level: number;
  readonly text: string;
}

const EMPTY_DOCUMENT_STATS: DocumentStats = Object.freeze({
  words: 0,
  characters: 0,
  blocks: 0,
  readingMinutes: 0,
});

const EMPTY_OUTLINE: readonly OutlineEntry[] = Object.freeze([]);

function extractBlockPlainText(block: RenderBlockMirror): string {
  const runs = block.content?.runs;
  if (!Array.isArray(runs) || runs.length === 0) return '';
  let text = '';
  for (const run of runs) {
    if (typeof run.text === 'string') {
      text += run.text;
    }
  }
  return text;
}

/**
 * Pure deterministic document statistics computed from the engine render tree.
 * @experimental
 */
export function computeDocumentStats(tree: RenderTreeMirror | null): DocumentStats {
  if (!tree || !Array.isArray(tree.root) || tree.root.length === 0) {
    return EMPTY_DOCUMENT_STATS;
  }
  let blocks = 0;
  let words = 0;
  let characters = 0;
  const stack: RenderBlockMirror[] = [...tree.root];
  while (stack.length > 0) {
    const node = stack.pop();
    if (!node) continue;
    blocks += 1;
    const text = extractBlockPlainText(node);
    if (text.length > 0) {
      characters += text.length;
      const trimmed = text.trim();
      if (trimmed.length > 0) {
        words += trimmed.split(/\s+/).length;
      }
    }
    if (Array.isArray(node.children)) {
      for (let i = node.children.length - 1; i >= 0; i -= 1) {
        const child = node.children[i];
        if (child) stack.push(child);
      }
    }
  }
  const readingMinutes = words === 0 ? 0 : Math.max(1, Math.ceil(words / 200));
  return Object.freeze({ words, characters, blocks, readingMinutes });
}

/**
 * Pure deterministic heading outline extracted from the engine render tree.
 * @experimental
 */
export function extractDocumentOutline(tree: RenderTreeMirror | null): readonly OutlineEntry[] {
  if (!tree || !Array.isArray(tree.root) || tree.root.length === 0) {
    return EMPTY_OUTLINE;
  }
  const entries: OutlineEntry[] = [];
  const stack: RenderBlockMirror[] = [];
  for (let i = tree.root.length - 1; i >= 0; i -= 1) {
    const node = tree.root[i];
    if (node) stack.push(node);
  }
  while (stack.length > 0) {
    const node = stack.pop();
    if (!node) continue;
    if (node.kind === 'heading' || node.kind === 'core.heading') {
      const rawLevel = Number(node.attrs?.level ?? 1);
      const level = Number.isFinite(rawLevel) ? Math.min(6, Math.max(1, Math.trunc(rawLevel))) : 1;
      entries.push(
        Object.freeze({
          blockId: String(node.id),
          level,
          text: extractBlockPlainText(node).trim(),
        }),
      );
    }
    if (Array.isArray(node.children)) {
      for (let i = node.children.length - 1; i >= 0; i -= 1) {
        const child = node.children[i];
        if (child) stack.push(child);
      }
    }
  }
  return entries.length === 0 ? EMPTY_OUTLINE : Object.freeze(entries);
}

/**
 * Subscribes strictly to document commits and computes deterministic word/character/block counts.
 * @experimental
 */
export function useDocumentStats(): DocumentStats {
  const renderTree = useEditorState((snap) => snap.renderTree, Object.is);
  return useMemo(() => computeDocumentStats(renderTree), [renderTree]);
}

/**
 * Subscribes strictly to document commits and extracts the heading outline for navigation.
 * @experimental
 */
export function useOutline(): readonly OutlineEntry[] {
  const renderTree = useEditorState((snap) => snap.renderTree, Object.is);
  return useMemo(() => extractDocumentOutline(renderTree), [renderTree]);
}

/**
 * Subscribes to `DocumentMetadata.title` for non-block editable Page Title surfaces.
 * @experimental
 */
export function useDocumentTitle(): string {
  return useEditorState(
    (snap) => (typeof snap.metadata?.title === 'string' ? snap.metadata.title : ''),
    Object.is,
  );
}
