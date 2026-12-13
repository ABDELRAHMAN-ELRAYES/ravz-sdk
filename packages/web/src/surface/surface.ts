/**
 * Framework-Free Browser Editing Surface (`@ravz/web/src/surface/surface.ts`, §6.2, ADR-W01).
 *
 * Orchestrates `DomRenderer`, `SelectionSynchronizer`, `BeforeInputController`, `CompositionController`,
 * `KeyboardController`, `ClipboardCodecRegistry`, `DragDropController`, `ForeignMutationGuard`,
 * `WebGeometryPort`, `IslandController`, `LiveAnnouncer`, and `TelemetryRecorder` over a single
 * `RavzCoreEditor`.
 *
 * Enforces:
 * - At most one attached surface per `RavzCoreEditor` (`WEB-012`).
 * - Required `accessibleName` (`RCT-006`).
 * - Idempotent disposal releasing 100% of registered resources (`WEB-007`).
 */

import { commands, RavzError, type CoreSnapshot, type RavzCoreEditor } from '@ravz/core';
import { resolveMessageCatalog, type MessageCatalog } from '../a11y/messages';
import { createLiveAnnouncer, type LiveAnnouncer } from '../a11y/semantics';
import { applyCssomStyles, DOM_CONTRACT_ATTRIBUTES, FUNCTIONAL_STYLE_CONTRACT } from '../contract/attributes';
import { detectWebCapabilities, getOwnerDocument, type WebSurfaceCapabilities } from '../env/dom';
import { createWebGeometryPort, type WebGeometryPort } from '../geometry/port';
import { ForeignMutationGuard } from '../guard/mutation-guard';
import { attachBeforeInputController } from '../input/beforeinput';
import { ClipboardCodecRegistry, handleClipboardCopyOrCut, type ClipboardCodec } from '../input/clipboard';
import { CompositionController } from '../input/composition';
import { attachDragDropController } from '../input/dnd';
import { extractAndDeliverFiles, type FileIntakeHandler } from '../input/files';
import { attachKeyboardController, type TabKeyPolicy } from '../input/keyboard';
import { createIslandController, isInsideIslandBoundary, type IslandHostAdapter } from '../islands/host';
import { DomRenderer, type AssetResolver } from '../renderer/dom-renderer';
import { sanitizeLinkUrl, type UrlSecurityPolicy } from '../security/url-policy';
import { SelectionSynchronizer } from '../selection/sync';
import { createTelemetryRecorder, type TelemetryOptions } from '../telemetry/marks';

/** @public */
export type AccessibleSurfaceName =
  | string
  | { readonly labelledBy: string };

/** @public */
export interface PlatformAssistOptions {
  readonly spellcheck?: boolean | undefined;
  readonly autocapitalize?: string | undefined;
  readonly autocorrect?: boolean | undefined;
  readonly translate?: boolean | undefined;
  readonly enterKeyHint?: string | undefined;
  readonly inputMode?: string | undefined;
}

/** @public */
export interface WebDiagnosticEvent {
  readonly code: string;
  readonly detail: string;
}

/** @internal */
export interface InternalSurfaceLedgerHook {
  acquire(
    category: 'listener' | 'observer' | 'timer' | 'raf' | 'surface' | 'portal' | 'announcer',
    label: string,
  ): () => void;
}

/** @public */
export interface SurfaceOptions {
  readonly editor: RavzCoreEditor;
  readonly accessibleName: AccessibleSurfaceName;
  readonly readOnly?: boolean | undefined;
  readonly placeholder?: string | undefined;
  readonly lang?: string | undefined;
  readonly dir?: 'ltr' | 'rtl' | 'auto' | undefined;
  readonly platformAssist?: PlatformAssistOptions | undefined;
  readonly tabPolicy?: TabKeyPolicy | undefined;
  readonly messages?: Partial<MessageCatalog> | undefined;
  readonly resolveAsset?: AssetResolver | undefined;
  readonly urlPolicy?: UrlSecurityPolicy | undefined;
  readonly clipboardCodecs?: readonly ClipboardCodec[] | undefined;
  readonly maxClipboardBytes?: number | undefined;
  readonly onFiles?: FileIntakeHandler | undefined;
  readonly islandHost?: IslandHostAdapter | undefined;
  readonly onFocusToolbar?: (() => boolean) | undefined;
  readonly onEscapeSurface?: (() => void) | undefined;
  readonly onLinkActivate?: ((href: string) => void) | undefined;
  readonly onDiagnostic?: ((diag: WebDiagnosticEvent) => void) | undefined;
  readonly telemetry?: TelemetryOptions | undefined;
}

/** @public */
export interface SurfaceFocusOptions {
  readonly preventScroll?: boolean | undefined;
}

/** @public */
export interface Surface {
  readonly element: HTMLElement;
  readonly geometry: WebGeometryPort;
  readonly capabilities: WebSurfaceCapabilities;
  readonly isDisposed: boolean;
  focus(options?: SurfaceFocusOptions): void;
  blur(): void;
  announce(message: string): void;
  getDiagnostics(): readonly WebDiagnosticEvent[];
  dispose(): void;
}

export const MAX_SURFACE_DIAGNOSTICS = 128;

const attachedEditors = new WeakSet<RavzCoreEditor>();

/**
 * Mounts a framework-free Ravz editing surface inside `container` (`@ravz/web`, ADR-W01).
 * @public
 */
export function createSurface(
  container: HTMLElement,
  options: SurfaceOptions,
  internalLedger?: InternalSurfaceLedgerHook,
): Surface {
  const { editor } = options;
  if (editor.isDisposed) {
    throw new RavzError('DISPOSED', 'semantic', 'Cannot create surface on a disposed RavzCoreEditor');
  }
  if (attachedEditors.has(editor)) {
    throw new RavzError(
      'WEB-012',
      'semantic',
      'WEB-012: A surface is already attached to this RavzCoreEditor instance',
    );
  }

  const doc = getOwnerDocument(container);
  const capabilities = detectWebCapabilities(container);
  const messages = resolveMessageCatalog(options.messages);
  const telemetry = createTelemetryRecorder(options.telemetry);

  const diagnostics: WebDiagnosticEvent[] = [];
  const emitDiagnostic = (code: string, detail: string): void => {
    if (diagnostics.length >= MAX_SURFACE_DIAGNOSTICS) {
      diagnostics.shift();
      options.onDiagnostic?.({
        code: 'LIM-WEB-DIAGNOSTICS',
        detail: `Surface diagnostic ring buffer reached ${MAX_SURFACE_DIAGNOSTICS}`,
      });
    }
    const ev = Object.freeze({ code, detail });
    diagnostics.push(ev);
    options.onDiagnostic?.(ev);
  };

  if (!capabilities.inputEventsLevel2) {
    emitDiagnostic('WEB-010', 'Browser environment lacks InputEvent constructor');
  }
  if (capabilities.shadowRootHosted && !capabilities.selectionGetComposedRanges) {
    emitDiagnostic(
      'WEB-010',
      'Shadow DOM host lacks Selection.prototype.getComposedRanges; selection sync degraded',
    );
  }

  // Accessible name validation (`RCT-006`)
  const hasValidName =
    typeof options.accessibleName === 'string'
      ? options.accessibleName.trim().length > 0
      : typeof options.accessibleName?.labelledBy === 'string' &&
        options.accessibleName.labelledBy.trim().length > 0;
  if (!hasValidName) {
    emitDiagnostic('RCT-006', 'Surface requires a non-empty accessibleName or { labelledBy }');
  }

  attachedEditors.add(editor);
  const releaseSurfaceLedger = internalLedger?.acquire('surface', `editor:${editor.handleId}`) ?? (() => {});

  return telemetry.measureSync('ravz:surface:mount', () => {
    const surfaceEl = doc.createElement('div');
    surfaceEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.surface, 'true');
    surfaceEl.setAttribute('role', 'textbox');
    surfaceEl.setAttribute('aria-multiline', 'true');
    if (typeof options.accessibleName === 'string' && options.accessibleName.trim().length > 0) {
      surfaceEl.setAttribute('aria-label', options.accessibleName.trim());
    } else if (typeof options.accessibleName === 'object' && options.accessibleName.labelledBy) {
      surfaceEl.setAttribute('aria-labelledby', options.accessibleName.labelledBy);
    }
    if (options.lang) surfaceEl.setAttribute('lang', options.lang);
    if (options.dir) surfaceEl.setAttribute('dir', options.dir);

    applyCssomStyles(surfaceEl, FUNCTIONAL_STYLE_CONTRACT.surfaceEditable);

    // Platform assistance defaults (`ADR-W01 §2.4`)
    const assist = options.platformAssist;
    surfaceEl.setAttribute('translate', assist?.translate === true ? 'yes' : 'no');
    if (assist?.autocapitalize) surfaceEl.setAttribute('autocapitalize', assist.autocapitalize);
    if (assist?.autocorrect !== undefined) {
      surfaceEl.setAttribute('autocorrect', assist.autocorrect ? 'on' : 'off');
    }
    if (assist?.enterKeyHint) surfaceEl.setAttribute('enterkeyhint', assist.enterKeyHint);
    if (assist?.inputMode) surfaceEl.setAttribute('inputmode', assist.inputMode);

    let guard: ForeignMutationGuard | null = null;
    let currentReadOnly = Boolean(
      options.readOnly ?? (editor.store.getSnapshot().mode === 'readOnly'),
    );

    const applyModeAttributes = (ro: boolean): void => {
      guard?.beginAdapterMutation();
      try {
        currentReadOnly = ro;
        surfaceEl.setAttribute(DOM_CONTRACT_ATTRIBUTES.mode, ro ? 'readOnly' : 'editable');
        if (ro) {
          surfaceEl.contentEditable = 'false';
          surfaceEl.setAttribute('aria-readonly', 'true');
          surfaceEl.setAttribute('tabindex', '0');
          surfaceEl.setAttribute('spellcheck', 'false');
        } else {
          surfaceEl.contentEditable = 'true';
          surfaceEl.removeAttribute('aria-readonly');
          surfaceEl.removeAttribute('tabindex');
          surfaceEl.setAttribute('spellcheck', String(assist?.spellcheck ?? true));
        }
      } finally {
        guard?.endAdapterMutation();
      }
    };

    if (options.readOnly === true && editor.store.getSnapshot().mode !== 'readOnly') {
      editor.callBatch([{ kind: 'set_mode', payload: { mode: 'readOnly' } }]);
    }
    applyModeAttributes(currentReadOnly);

    container.appendChild(surfaceEl);

    const announcer: LiveAnnouncer = createLiveAnnouncer(
      surfaceEl,
      doc,
      internalLedger
        ? (cat, label) => internalLedger.acquire(cat, label)
        : undefined,
    );

    const islands = createIslandController(
      options.islandHost,
      internalLedger ? (label) => internalLedger.acquire('portal', label) : undefined,
    );

    const renderer = new DomRenderer({
      doc,
      rootEl: surfaceEl,
      messages,
      islands,
      resolveAsset: options.resolveAsset,
      urlPolicy: options.urlPolicy,
      placeholder: options.placeholder,
      onBeforeAdapterMutation: () => guard?.beginAdapterMutation(),
      onAfterAdapterMutation: () => guard?.endAdapterMutation(),
      onDiagnostic: emitDiagnostic,
    });

    // Initial render from current `CoreSnapshot`
    const initialSnap = editor.store.getSnapshot();
    if (initialSnap.renderTree) {
      renderer.applyReset(initialSnap.renderTree);
    }

    const selectionSync = new SelectionSynchronizer({
      doc,
      surfaceEl,
      editor,
      renderer,
      trackListener: internalLedger ? (label) => internalLedger.acquire('listener', label) : undefined,
      onDiagnostic: emitDiagnostic,
    });
    selectionSync.syncEngineToDom(initialSnap.selection);

    guard = new ForeignMutationGuard({
      doc,
      surfaceEl,
      renderer,
      onAfterRepair: () => {
        selectionSync.syncEngineToDom(editor.store.getSnapshot().selection);
      },
      onDiagnostic: emitDiagnostic,
      trackObserver: internalLedger ? (label) => internalLedger.acquire('observer', label) : undefined,
    });

    const geometry = createWebGeometryPort(
      doc,
      surfaceEl,
      renderer,
      () => selectionSync.currentEngineSelection,
    );

    const clipboardRegistry = new ClipboardCodecRegistry(
      options.clipboardCodecs,
      options.maxClipboardBytes,
    );

    const syncSelectionAfterCommit = (): void => {
      const snap = editor.store.getSnapshot();
      telemetry.measureSync('ravz:selection:sync', () => {
        selectionSync.syncEngineToDom(snap.selection);
      });
    };

    const compositionCtrl = new CompositionController({
      surfaceEl,
      editor,
      renderer,
      isReadOnly: () => currentReadOnly,
      getSelection: () => selectionSync.currentEngineSelection,
      onAfterCommit: syncSelectionAfterCommit,
      trackListener: internalLedger ? (label) => internalLedger.acquire('listener', label) : undefined,
      onDiagnostic: emitDiagnostic,
    });

    const detachBeforeInput = attachBeforeInputController({
      surfaceEl,
      editor,
      renderer,
      clipboard: clipboardRegistry,
      isReadOnly: () => currentReadOnly,
      isComposing: () => compositionCtrl.isComposing,
      didCompositionJustCommit: () => compositionCtrl.justCommittedThisTurn,
      onFiles: options.onFiles,
      onDiagnostic: emitDiagnostic,
      onCommandAnnounce: (commandName) => {
        const msg =
          commandName === 'Undo'
            ? messages.undoApplied()
            : commandName === 'Redo'
              ? messages.redoApplied()
              : messages.commandApplied({ commandName });
        announcer.announce(msg, { isComposing: compositionCtrl.isComposing });
      },
      onAfterCommit: syncSelectionAfterCommit,
      trackListener: internalLedger ? (label) => internalLedger.acquire('listener', label) : undefined,
    });

    const detachKeyboard = attachKeyboardController({
      doc,
      surfaceEl,
      editor,
      renderer,
      isReadOnly: () => currentReadOnly,
      isComposing: () => compositionCtrl.isComposing,
      getSelection: () => selectionSync.currentEngineSelection,
      tabPolicy: options.tabPolicy,
      onFocusToolbar: options.onFocusToolbar,
      onEscapeSurface: options.onEscapeSurface,
      onCommandAnnounce: (commandName) => {
        const msg =
          commandName === 'Undo'
            ? messages.undoApplied()
            : commandName === 'Redo'
              ? messages.redoApplied()
              : messages.commandApplied({ commandName });
        announcer.announce(msg, { isComposing: compositionCtrl.isComposing });
      },
      onAfterCommit: syncSelectionAfterCommit,
      trackListener: internalLedger ? (label) => internalLedger.acquire('listener', label) : undefined,
    });

    const detachDnd = attachDragDropController({
      surfaceEl,
      editor,
      geometry,
      clipboard: clipboardRegistry,
      isReadOnly: () => currentReadOnly,
      getSelection: () => selectionSync.currentEngineSelection,
      onFiles: options.onFiles,
      trackListener: internalLedger ? (label) => internalLedger.acquire('listener', label) : undefined,
      onDiagnostic: emitDiagnostic,
      onAfterCommit: syncSelectionAfterCommit,
    });

    // Synchronous ClipboardEvent listeners (`copy`, `cut`, `paste`, §7.5) & Link click policy (`§12.3.2`)
    const extraListenerReleases: Array<() => void> = [];
    const bindSurfaceEvent = <K extends keyof HTMLElementEventMap>(
      type: K,
      fn: (ev: HTMLElementEventMap[K]) => void,
    ): void => {
      surfaceEl.addEventListener(type, fn);
      const rel = internalLedger?.acquire('listener', `surface:${type}`) ?? (() => {});
      extraListenerReleases.push(() => {
        surfaceEl.removeEventListener(type, fn);
        rel();
      });
    };

    bindSurfaceEvent('copy', (ev: ClipboardEvent) => {
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
      handleClipboardCopyOrCut(ev, false, editor, clipboardRegistry, currentReadOnly, emitDiagnostic);
    });

    bindSurfaceEvent('cut', (ev: ClipboardEvent) => {
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
      handleClipboardCopyOrCut(ev, true, editor, clipboardRegistry, currentReadOnly, emitDiagnostic);
      syncSelectionAfterCommit();
    });

    bindSurfaceEvent('paste', (ev: ClipboardEvent) => {
      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
      ev.preventDefault();
      if (currentReadOnly || compositionCtrl.isComposing) return;
      const sel = selectionSync.currentEngineSelection;
      const pos = sel.kind === 'collapsed' ? sel.position : sel.kind === 'range' ? sel.focus : null;
      if (extractAndDeliverFiles(ev.clipboardData, 'paste', pos, options.onFiles, emitDiagnostic)) {
        return;
      }
      if (!ev.clipboardData) return;
      const intent = clipboardRegistry.decodeFromDataTransfer(ev.clipboardData, emitDiagnostic);
      if (intent) {
        editor.dispatchIntent(intent);
        syncSelectionAfterCommit();
      }
    });

    const commitTableCellElement = (cellEl: HTMLElement): void => {
      if (currentReadOnly) return;
      const blockId = cellEl.getAttribute('data-ravz-table-block-id');
      const rowIdx = Number(cellEl.getAttribute('data-ravz-table-row') ?? '-1');
      const colIdx = Number(cellEl.getAttribute('data-ravz-table-col') ?? '-1');
      if (!blockId || rowIdx < 0 || colIdx < 0) return;
      const rec = renderer.index.get(blockId);
      const grid = rec?.mirror.tableGrid as
        | {
            colCount?: number;
            hasHeaderRow?: boolean;
            rows?: readonly { cells?: readonly { text?: string }[] }[];
          }
        | null
        | undefined;
      if (!grid || !Array.isArray(grid.rows) || rowIdx >= grid.rows.length) return;
      const nextText =
        cellEl.tagName.toLowerCase() === 'input'
          ? (cellEl as HTMLInputElement).value
          : (cellEl.textContent ?? '');
      const currentRows: string[][] = grid.rows.map((r) =>
        (r.cells ?? []).map((c: { text?: string }) => String(c.text ?? '')),
      );
      if (currentRows[rowIdx]?.[colIdx] === nextText) return;
      if (!currentRows[rowIdx] || colIdx >= currentRows[rowIdx]!.length) return;
      currentRows[rowIdx]![colIdx] = nextText;
      editor.dispatch(
        commands.updateBlockProperties(blockId, {
          columns: Number(grid.colCount ?? currentRows[0]?.length ?? 1),
          has_header_row: grid.hasHeaderRow === true,
          rows: currentRows,
        }),
      );
    };

    bindSurfaceEvent('focusout', (ev: FocusEvent) => {
      const target = ev.target as HTMLElement | null;
      if (!target || typeof target.closest !== 'function') return;
      const cellEl = target.closest('[data-ravz-table-cell="true"]') as HTMLElement | null;
      if (cellEl && surfaceEl.contains(cellEl)) {
        commitTableCellElement(cellEl);
      }
    });

    bindSurfaceEvent('keydown', (ev: KeyboardEvent) => {
      const target = ev.target as HTMLElement | null;
      if (!target || typeof target.closest !== 'function') return;
      const cellEl = target.closest('[data-ravz-table-cell="true"]') as HTMLElement | null;
      if (!cellEl || !surfaceEl.contains(cellEl)) return;
      if (ev.key === 'Tab' || (ev.key === 'Enter' && !ev.shiftKey)) {
        ev.preventDefault();
        commitTableCellElement(cellEl);
        const tableEl = cellEl.closest('table');
        if (!tableEl) return;
        const cells = Array.from(tableEl.querySelectorAll('[data-ravz-table-cell="true"]')) as HTMLElement[];
        const idx = cells.indexOf(cellEl);
        if (idx >= 0) {
          const nextIdx = ev.key === 'Tab' && ev.shiftKey ? idx - 1 : idx + 1;
          const nextCell = cells[nextIdx];
          if (nextCell) nextCell.focus();
        }
      }
    });

    const closeAllCodeLangMenus = (): void => {
      const openMenus = surfaceEl.querySelectorAll('[data-ravz-block-control="code-lang-menu"][data-open="true"]');
      for (const m of Array.from(openMenus)) {
        m.removeAttribute('data-open');
        const h = m.closest('[data-ravz-block-control="code-header"]');
        h?.querySelector('[data-ravz-block-control="code-lang-trigger"]')?.setAttribute('aria-expanded', 'false');
      }
    };

    bindSurfaceEvent('input', (ev: Event) => {
      const target = ev.target as HTMLInputElement | null;
      if (!target || target.getAttribute('data-ravz-block-control') !== 'code-lang-search') return;
      const menu = target.closest('[data-ravz-block-control="code-lang-menu"]');
      if (!menu) return;
      const q = target.value.trim().toLowerCase();
      for (const opt of Array.from(menu.querySelectorAll('[data-ravz-code-lang-option]'))) {
        const label = opt.getAttribute('data-ravz-code-lang-label') ?? '';
        const val = opt.getAttribute('data-ravz-code-lang-option') ?? '';
        const visible = !q || label.includes(q) || val.includes(q);
        (opt as HTMLElement).hidden = !visible;
      }
    });

    bindSurfaceEvent('keydown', (ev: KeyboardEvent) => {
      const target = ev.target as HTMLElement | null;
      if (ev.key === 'Escape' && target?.closest('[data-ravz-block-control="code-header"]')) {
        ev.preventDefault();
        closeAllCodeLangMenus();
      }
    });

    bindSurfaceEvent('click', (ev: MouseEvent) => {
      const rawTarget = (ev.target as Node | null)?.nodeType === 1
        ? (ev.target as Element)
        : (ev.target as Node | null)?.parentElement ?? null;

      if (!rawTarget?.closest('[data-ravz-block-control="code-header"]')) {
        closeAllCodeLangMenus();
      }

      const langOption = rawTarget?.closest('[data-ravz-code-lang-option]') as HTMLElement | null;
      if (langOption && surfaceEl.contains(langOption) && !currentReadOnly) {
        ev.preventDefault();
        const lang = langOption.getAttribute('data-ravz-code-lang-option') ?? 'plain';
        const blockEl = langOption.closest(`[${DOM_CONTRACT_ATTRIBUTES.blockId}]`);
        const blockId = blockEl?.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
        closeAllCodeLangMenus();
        if (blockId) {
          editor.dispatch(commands.updateBlockProperties(blockId, { language: lang }));
        }
        return;
      }

      const blockCtrl = rawTarget?.closest('[data-ravz-block-control]') as HTMLElement | null;
      if (blockCtrl && surfaceEl.contains(blockCtrl)) {
        const kind = blockCtrl.getAttribute('data-ravz-block-control');
        const blockEl = blockCtrl.closest(`[${DOM_CONTRACT_ATTRIBUTES.blockId}]`);
        const blockId = blockEl?.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
        if (kind === 'code-lang-trigger' && !currentReadOnly) {
          ev.preventDefault();
          const header = blockCtrl.closest('[data-ravz-block-control="code-header"]');
          const menu = header?.querySelector('[data-ravz-block-control="code-lang-menu"]');
          if (!header || !menu) return;
          const wasOpen = menu.getAttribute('data-open') === 'true';
          closeAllCodeLangMenus();
          if (!wasOpen) {
            menu.setAttribute('data-open', 'true');
            blockCtrl.setAttribute('aria-expanded', 'true');
            const search = menu.querySelector('[data-ravz-block-control="code-lang-search"]') as HTMLInputElement | null;
            if (search) {
              search.value = '';
              for (const opt of Array.from(menu.querySelectorAll('[data-ravz-code-lang-option]'))) {
                (opt as HTMLElement).hidden = false;
              }
              search.focus();
            }
          }
          return;
        }
        if (blockId && kind === 'code-copy') {
          ev.preventDefault();
          const codeEl = blockEl?.querySelector(`[${DOM_CONTRACT_ATTRIBUTES.contentSlot}="true"]`);
          const text = codeEl?.textContent ?? '';
          const nav = doc.defaultView?.navigator;
          if (nav?.clipboard) {
            void nav.clipboard.writeText(text);
          }
          blockCtrl.textContent = 'Copied';
          doc.defaultView?.setTimeout(() => {
            blockCtrl.textContent = 'Copy';
          }, 1400);
          return;
        }
        if (blockId && !currentReadOnly) {
          if (kind === 'todo-checkbox') {
            ev.preventDefault();
            editor.dispatch(commands.toggleTodo(blockId));
            return;
          }
          if (kind === 'toggle-disclosure') {
            ev.preventDefault();
            editor.dispatch(commands.toggleCollapse(blockId));
            return;
          }
          if (kind === 'table-add-col' || kind === 'table-add-row') {
            ev.preventDefault();
            const rec = renderer.index.get(blockId);
            const grid = rec?.mirror.tableGrid as
              | {
                  colCount?: number;
                  hasHeaderRow?: boolean;
                  rows?: readonly { cells?: readonly { text?: string }[] }[];
                }
              | null
              | undefined;
            if (grid && Array.isArray(grid.rows) && grid.rows.length > 0) {
              const rows: string[][] = grid.rows.map((r) =>
                (r.cells ?? []).map((c: { text?: string }) => String(c.text ?? '')),
              );
              const cols = Number(grid.colCount ?? rows[0]?.length ?? 1);
              if (kind === 'table-add-col' && cols < 32) {
                const nextRows = rows.map((r) => [...r, '']);
                editor.dispatch(
                  commands.updateBlockProperties(blockId, {
                    columns: cols + 1,
                    has_header_row: grid.hasHeaderRow === true,
                    rows: nextRows,
                  }),
                );
              } else if (kind === 'table-add-row' && rows.length < 512) {
                const nextRows = [...rows, Array.from({ length: cols }, () => '')];
                editor.dispatch(
                  commands.updateBlockProperties(blockId, {
                    columns: cols,
                    has_header_row: grid.hasHeaderRow === true,
                    rows: nextRows,
                  }),
                );
              }
            }
            return;
          }
        }
      }

      if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) return;
      const targetEl = rawTarget;
      const anchor = targetEl?.closest('a[href]');
      if (!anchor || !surfaceEl.contains(anchor)) return;
      const rawHref = anchor.getAttribute('href');
      const safeHref = sanitizeLinkUrl(rawHref, options.urlPolicy);
      if (!safeHref) {
        ev.preventDefault();
        return;
      }
      // In editable mode, plain click places caret; modifier-click (`Ctrl`/`Meta`) activates link (`§12.3.2`)
      const modClick = ev.metaKey || ev.ctrlKey;
      if (!currentReadOnly && !modClick) {
        ev.preventDefault();
        return;
      }
      if (options.onLinkActivate) {
        ev.preventDefault();
        options.onLinkActivate(safeHref);
      }
    });

    // Subscribe to `@ravz/core` store updates (`snapshot`, `patch`, `mode`, `selection`)
    let lastProcessedSeq = initialSnap.seq;
    let lastProcessedEpoch = initialSnap.epoch;

    const applySnapshotUpdate = (snap: CoreSnapshot): void => {
      if (snap.mode === 'readOnly' && !currentReadOnly) {
        applyModeAttributes(true);
        announcer.announce(messages.modeChanged({ readOnly: true }), { isComposing: compositionCtrl.isComposing });
      } else if (snap.mode === 'editable' && currentReadOnly) {
        applyModeAttributes(false);
        announcer.announce(messages.modeChanged({ readOnly: false }), { isComposing: compositionCtrl.isComposing });
      }

      if (snap.epoch !== lastProcessedEpoch || snap.seq !== lastProcessedSeq) {
        lastProcessedEpoch = snap.epoch;
        lastProcessedSeq = snap.seq;

        for (const ev of snap.lastEvents) {
          if (ev.kind === 'snapshot') {
            const p = ev.payload as { tree?: CoreSnapshot['renderTree'] };
            if (p.tree) {
              telemetry.measureSync(
                'ravz:renderer:reset',
                () => renderer.applyReset(p.tree!),
                { epoch: String(p.tree.epoch) },
              );
            }
          } else if (ev.kind === 'patch') {
            const p = ev.payload as {
              fromEpoch?: number | string;
              toEpoch?: number | string;
              mode?: string;
              tree?: CoreSnapshot['renderTree'];
              contentOps?: readonly Record<string, unknown>[];
              decorationOps?: readonly Record<string, unknown>[];
            };
            telemetry.measureSync(
              'ravz:renderer:patch',
              () => {
                renderer.applyUpdate(
                  {
                    ...(p.fromEpoch !== undefined ? { fromEpoch: p.fromEpoch } : {}),
                    ...(p.toEpoch !== undefined ? { toEpoch: p.toEpoch } : {}),
                    ...(p.mode !== undefined ? { mode: p.mode } : {}),
                    ...(p.tree ? { tree: p.tree } : {}),
                    ...(p.contentOps ? { contentOps: p.contentOps } : {}),
                    ...(p.decorationOps ? { decorationOps: p.decorationOps } : {}),
                  },
                  snap.renderTree,
                );
              },
              {
                epoch: String(p.toEpoch ?? snap.epoch),
                opCount: (p.contentOps?.length ?? 0) + (p.decorationOps?.length ?? 0),
              },
            );
          }
        }
      }

      selectionSync.syncEngineToDom(snap.selection);
    };

    const unsubStore = editor.store.subscribe(() => {
      const snap = editor.store.getSnapshot();
      if (compositionCtrl.isComposing) {
        // Queue external changes that touch composing state until composition ends (`§7.3.2`, `WEB-004`)
        const composingId = renderer.getComposingBlock();
        const touchesComposing = snap.lastEvents.some((ev) => {
          if (ev.kind === 'snapshot') return true;
          if (ev.kind === 'patch') {
            const p = ev.payload as { mode?: string; contentOps?: readonly Record<string, unknown>[] };
            if (p.mode === 'reset') return true;
            return (p.contentOps ?? []).some((op) => String(op.blockId ?? '') === composingId);
          }
          return false;
        });
        if (touchesComposing) {
          compositionCtrl.enqueueExternalUpdate(() => {
            applySnapshotUpdate(editor.store.getSnapshot());
          });
          return;
        }
      }
      applySnapshotUpdate(snap);
    });
    const relStore = internalLedger?.acquire('listener', 'coreStore:subscribe') ?? (() => {});

    let disposed = false;

    return {
      element: surfaceEl,
      geometry,
      capabilities,
      get isDisposed(): boolean {
        return disposed;
      },

      focus(focusOpts?: SurfaceFocusOptions): void {
        if (disposed) return;
        surfaceEl.focus({ preventScroll: Boolean(focusOpts?.preventScroll) });
        selectionSync.syncEngineToDom(editor.store.getSnapshot().selection, {
          forceWriteOnRefocus: true,
        });
      },

      blur(): void {
        if (disposed) return;
        surfaceEl.blur();
      },

      announce(message: string): void {
        if (disposed) return;
        announcer.announce(message, { isComposing: compositionCtrl.isComposing });
      },

      getDiagnostics(): readonly WebDiagnosticEvent[] {
        return [...diagnostics];
      },

      dispose(): void {
        if (disposed) return;
        disposed = true;
        unsubStore();
        relStore();
        for (const rel of extraListenerReleases) rel();
        extraListenerReleases.length = 0;
        detachDnd();
        detachKeyboard();
        detachBeforeInput();
        compositionCtrl.dispose();
        guard?.dispose();
        guard = null;
        selectionSync.dispose();
        islands.dispose();
        announcer.dispose();
        if (surfaceEl.parentNode) {
          surfaceEl.parentNode.removeChild(surfaceEl);
        }
        attachedEditors.delete(editor);
        releaseSurfaceLedger();
      },
    };
  });
}
