/**
 * Keyboard Chord Normalization, Keymap Delegation, Tab/Escape Accessibility Policy,
 * and Atom/Island Caret Crossing (`@ravz/web/src/input/keyboard.ts`, §7.4, §7.7, ADR-W08, ADR-W09).
 *
 * - Never matches custom shortcuts locally: normalizes chords and calls `editor.resolveKeymap` synchronously.
 * - Suppresses key handling during active IME composition (`event.isComposing` or `keyCode === 229`).
 * - Guarantees WCAG 2.1.2 No Keyboard Trap:
 *   - `Escape` clears pending two-stroke chords, exits node selection, or triggers `onEscapeSurface` / `surface.blur()`
 *     so `Tab` immediately moves focus out of the editor (`tabEscapeArmed` window).
 *   - `Alt+F10` (configurable via `toolbarFocusShortcut`) invokes `onFocusToolbar` to jump directly to the toolbar.
 * - Handles reliable single-step arrow crossing over `contenteditable="false"` inline atoms and block islands.
 */

import {
  commands,
  type CommandPayload,
  type ExtensionKeymapPlatform,
  type RavzCoreEditor,
  type WireSelection,
} from '@ravz/core';
import { DOM_CONTRACT_ATTRIBUTES } from '../contract/attributes';
import { isApplePlatform } from '../env/dom';
import { isDirectIslandElement, isInsideIslandBoundary } from '../islands/host';
import type { DomRenderer } from '../renderer/dom-renderer';
import { makeUtf16WirePosition } from '../selection/mapping';

/** @public */
export type TabKeyPolicy = 'indentWhenApplicable' | 'focusOnly';

export interface KeyboardControllerOptions {
  readonly doc: Document;
  readonly surfaceEl: HTMLElement;
  readonly editor: RavzCoreEditor;
  readonly renderer: DomRenderer;
  readonly isReadOnly: () => boolean;
  readonly isComposing: () => boolean;
  readonly getSelection: () => WireSelection;
  readonly flushSelection?: (() => WireSelection) | undefined;
  readonly tabPolicy?: TabKeyPolicy | undefined;
  readonly onFocusToolbar?: (() => boolean) | undefined;
  readonly onEscapeSurface?: (() => void) | undefined;
  readonly onCommandAnnounce?: ((commandName: string) => void) | undefined;
  readonly onAfterCommit: () => void;
  readonly trackListener?: ((label: string) => () => void) | undefined;
}

const MODIFIER_ONLY_KEYS = new Set(['Shift', 'Control', 'Alt', 'Meta', 'CapsLock', 'AltGraph']);

export function normalizeKeyboardEventToChord(
  ev: KeyboardEvent,
  apple: boolean,
): string | null {
  if (MODIFIER_ONLY_KEYS.has(ev.key)) return null;
  const parts: string[] = [];
  const primaryMod = apple ? ev.metaKey : ev.ctrlKey;
  if (primaryMod) parts.push('Mod');
  if (apple && ev.ctrlKey) parts.push('Ctrl');
  if (!apple && ev.metaKey) parts.push('Meta');
  if (ev.altKey) parts.push('Alt');
  if (ev.shiftKey) parts.push('Shift');

  const keyName = ev.key.length === 1 ? ev.key.toUpperCase() : ev.key;
  parts.push(keyName);
  return parts.join('+');
}

function matchBuiltinFormattingOrHistoryShortcut(
  ev: KeyboardEvent,
  apple: boolean,
  readOnly: boolean,
  activeBlockId: string | null,
  selectedBlockIds: readonly string[],
): { readonly cmd: CommandPayload; readonly label: string } | null {
  const mod = apple ? ev.metaKey && !ev.ctrlKey : ev.ctrlKey && !ev.metaKey;
  if (!mod) return null;
  const lower = ev.key.toLowerCase();

  // Mod+Alt+0..3 -> Paragraph / Heading 1..3
  if (!readOnly && ev.altKey && !ev.shiftKey && activeBlockId) {
    if (ev.key === '0') return { cmd: commands.changeBlockType(activeBlockId, 'core.paragraph'), label: 'Paragraph' };
    if (ev.key === '1') return { cmd: commands.changeBlockType(activeBlockId, 'core.heading', { level: 1 }), label: 'Heading 1' };
    if (ev.key === '2') return { cmd: commands.changeBlockType(activeBlockId, 'core.heading', { level: 2 }), label: 'Heading 2' };
    if (ev.key === '3') return { cmd: commands.changeBlockType(activeBlockId, 'core.heading', { level: 3 }), label: 'Heading 3' };
  }
  if (ev.altKey) return null;

  if (!readOnly && lower === 'z') {
    return ev.shiftKey
      ? { cmd: commands.redo(), label: 'Redo' }
      : { cmd: commands.undo(), label: 'Undo' };
  }
  if (!readOnly && !apple && lower === 'y' && !ev.shiftKey) {
    return { cmd: commands.redo(), label: 'Redo' };
  }
  if (!readOnly && !ev.shiftKey) {
    if (lower === 'b') return { cmd: commands.toggleMark('bold'), label: 'Bold' };
    if (lower === 'i') return { cmd: commands.toggleMark('italic'), label: 'Italic' };
    if (lower === 'u') return { cmd: commands.toggleMark('underline'), label: 'Underline' };
    if (lower === 'e') return { cmd: commands.toggleMark('code'), label: 'Code' };
    if (lower === 'd') {
      const targets = selectedBlockIds.length > 0 ? selectedBlockIds : activeBlockId ? [activeBlockId] : [];
      if (targets.length > 0) {
        return { cmd: commands.duplicateBlocks(targets), label: 'Duplicate' };
      }
    }
  }
  if (!readOnly && ev.shiftKey) {
    if (lower === 'x' || lower === 's') return { cmd: commands.toggleMark('strikethrough'), label: 'Strikethrough' };
    if (lower === 'h') return { cmd: commands.applyHighlight('yellow'), label: 'Highlight' };
    if (activeBlockId) {
      if (ev.key === '7' || ev.code === 'Digit7') return { cmd: commands.changeBlockType(activeBlockId, 'core.numbered_list_item'), label: 'Numbered list' };
      if (ev.key === '8' || ev.code === 'Digit8') return { cmd: commands.changeBlockType(activeBlockId, 'core.bullet_list_item'), label: 'Bulleted list' };
      if (ev.key === '9' || ev.code === 'Digit9') return { cmd: commands.changeBlockType(activeBlockId, 'core.todo_item', { checked: false }), label: 'To-do list' };
      if (lower === 'b') return { cmd: commands.changeBlockType(activeBlockId, 'core.quote'), label: 'Quote' };
      if (lower === 'c') return { cmd: commands.changeBlockType(activeBlockId, 'core.code', { language: 'plain' }), label: 'Code block' };
    }
  }
  return null;
}

export function attachKeyboardController(opts: KeyboardControllerOptions): () => void {
  const { doc, surfaceEl, editor, renderer } = opts;
  const apple = isApplePlatform(doc);
  const keymapPlatform: ExtensionKeymapPlatform = apple ? 'apple' : 'standard';
  let pendingFirstChord: string | null = null;
  let escapeArmedForTabExit = false;

  const onKeyDown = (ev: KeyboardEvent): void => {
    // Allow Escape from directly inside an island container to return focus to the surface (`§13.2.5`)
    if (isInsideIslandBoundary(ev.target as Node | null, surfaceEl)) {
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        const islandEl = findAncestorIslandElement(ev.target as Node | null, surfaceEl);
        const bid = islandEl?.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
        surfaceEl.focus({ preventScroll: true });
        if (bid) {
          editor.callBatch([
            {
              kind: 'set_selection',
              payload: { selection: { kind: 'blocks', blockIds: [bid] }, normalizeGrapheme: true },
            },
          ]);
          opts.onAfterCommit();
        }
      }
      return;
    }

    // Never intercept IME composition keystrokes (`§7.4.2`)
    if (ev.isComposing || ev.keyCode === 229 || opts.isComposing()) {
      return;
    }

    // Alt+F10 -> focus toolbar (`§10.2.7`, `ADR-W09`)
    if (ev.altKey && !ev.ctrlKey && !ev.metaKey && !ev.shiftKey && ev.key === 'F10') {
      if (opts.onFocusToolbar?.()) {
        ev.preventDefault();
        return;
      }
    }

    // Escape -> clear pending chord, clear node selection, or arm guaranteed Tab focus escape hatch (`ADR-W09`)
    if (ev.key === 'Escape' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
      pendingFirstChord = null;
      const sel = opts.getSelection();
      if (sel.kind === 'blocks' && sel.blockIds.length > 0) {
        ev.preventDefault();
        const bid = sel.blockIds[0]!;
        // Move to adjacent editable block or collapse
        const nextEditable = findAdjacentEditableBlock(renderer, bid, 1) ?? findAdjacentEditableBlock(renderer, bid, -1);
        if (nextEditable) {
          editor.callBatch([
            {
              kind: 'set_selection',
              payload: {
                selection: { kind: 'collapsed', position: makeUtf16WirePosition(nextEditable, 0) },
                normalizeGrapheme: true,
              },
            },
          ]);
          opts.onAfterCommit();
          return;
        }
      }
      escapeArmedForTabExit = true;
      opts.onEscapeSurface?.();
      return;
    }

    // Tab policy (`§7.4.4`, `ADR-W09`): if Escape was just pressed or `tabPolicy === 'focusOnly'`, let browser move focus!
    if (ev.key === 'Tab' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
      if (escapeArmedForTabExit || opts.tabPolicy === 'focusOnly' || opts.isReadOnly()) {
        escapeArmedForTabExit = false;
        return; // Browser native Tab moves focus out of surface (no keyboard trap!)
      }
      const sel = opts.getSelection();
      const targetBlockId =
        sel.kind === 'collapsed'
          ? sel.position.blockId
          : sel.kind === 'range'
            ? sel.focus.blockId
            : sel.kind === 'blocks' && sel.blockIds[0]
              ? sel.blockIds[0]
              : null;
      if (targetBlockId) {
        const cmd = ev.shiftKey
          ? commands.outdentBlock(targetBlockId)
          : commands.indentBlock(targetBlockId);
        const outcome = editor.dispatch(cmd);
        if (outcome.status === 'applied') {
          ev.preventDefault();
          opts.onAfterCommit();
          return;
        }
      }
      // When indent/outdent is not applicable (e.g. root paragraph at depth 1), allow native focus traversal!
      return;
    }

    escapeArmedForTabExit = false;

    // Select-All (`Mod+A`) across all editable blocks (`§7.4.5`)
    const primaryMod = apple ? ev.metaKey && !ev.ctrlKey : ev.ctrlKey && !ev.metaKey;
    if (primaryMod && !ev.altKey && !ev.shiftKey && ev.key.toLowerCase() === 'a') {
      const blocks = Array.from(renderer.index.values()).filter((b) => b.contentEl !== null);
      if (blocks.length > 0) {
        ev.preventDefault();
        const first = blocks[0]!;
        const last = blocks[blocks.length - 1]!;
        editor.callBatch([
          {
            kind: 'set_selection',
            payload: {
              selection: {
                kind: 'range',
                anchor: makeUtf16WirePosition(first.blockId, 0),
                focus: makeUtf16WirePosition(last.blockId, last.totalUtf16Len),
              },
              normalizeGrapheme: true,
            },
          },
        ]);
        opts.onAfterCommit();
        return;
      }
    }

    // Node-selected single or multi-block keyboard interactions (`Enter` to enter island, `Backspace`/`Delete` to remove 1..N blocks, arrows to navigate/extend)
    const currentSel = opts.flushSelection ? opts.flushSelection() : opts.getSelection();
    if (currentSel.kind === 'blocks' && currentSel.blockIds.length >= 1) {
      const selectedIds = currentSel.blockIds;
      const anchorId = selectedIds[0]!;
      const focusId = selectedIds[selectedIds.length - 1]!;
      const rec = renderer.index.get(focusId);
      if (rec) {
        if (selectedIds.length === 1 && ev.key === 'Enter' && rec.element.hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)) {
          const focusable = rec.element.querySelector<HTMLElement>(
            'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])',
          );
          if (focusable) {
            ev.preventDefault();
            focusable.focus();
            return;
          }
        }
        if (!opts.isReadOnly() && (ev.key === 'Backspace' || ev.key === 'Delete')) {
          ev.preventDefault();
          editor.dispatch(commands.deleteBlocks(selectedIds));
          opts.onAfterCommit();
          return;
        }
        if (ev.shiftKey && (ev.key === 'ArrowDown' || ev.key === 'ArrowUp')) {
          const ordered = Array.from(renderer.index.values()).map((r) => r.blockId);
          const anchorIdx = ordered.indexOf(anchorId);
          const focusIdx = ordered.indexOf(focusId);
          const nextFocusIdx = ev.key === 'ArrowDown' ? focusIdx + 1 : focusIdx - 1;
          if (anchorIdx !== -1 && nextFocusIdx >= 0 && nextFocusIdx < ordered.length) {
            ev.preventDefault();
            const lo = Math.min(anchorIdx, nextFocusIdx);
            const hi = Math.max(anchorIdx, nextFocusIdx);
            const rangeIds =
              nextFocusIdx >= anchorIdx
                ? ordered.slice(lo, hi + 1)
                : ordered.slice(lo, hi + 1).reverse();
            editor.callBatch([
              {
                kind: 'set_selection',
                payload: { selection: { kind: 'blocks', blockIds: rangeIds }, normalizeGrapheme: true },
              },
            ]);
            opts.onAfterCommit();
            return;
          }
        }
        if (!ev.shiftKey && (ev.key === 'ArrowDown' || ev.key === 'ArrowRight')) {
          const nextId = findAdjacentEditableBlock(renderer, focusId, 1);
          if (nextId) {
            ev.preventDefault();
            editor.callBatch([
              {
                kind: 'set_selection',
                payload: {
                  selection: { kind: 'collapsed', position: makeUtf16WirePosition(nextId, 0) },
                  normalizeGrapheme: true,
                },
              },
            ]);
            opts.onAfterCommit();
            return;
          }
        }
        if (!ev.shiftKey && (ev.key === 'ArrowUp' || ev.key === 'ArrowLeft')) {
          const prevId = findAdjacentEditableBlock(renderer, anchorId, -1);
          if (prevId) {
            const prevRec = renderer.index.get(prevId);
            ev.preventDefault();
            editor.callBatch([
              {
                kind: 'set_selection',
                payload: {
                  selection: {
                    kind: 'collapsed',
                    position: makeUtf16WirePosition(prevId, prevRec?.totalUtf16Len ?? 0),
                  },
                  normalizeGrapheme: true,
                },
              },
            ]);
            opts.onAfterCommit();
            return;
          }
        }
      }
    }

    // Reliable caret stepping across `contenteditable="false"` inline atoms and adjacent islands (`§7.7`)
    if (
      !ev.shiftKey &&
      !ev.ctrlKey &&
      !ev.metaKey &&
      !ev.altKey &&
      (ev.key === 'ArrowLeft' || ev.key === 'ArrowRight') &&
      currentSel.kind === 'collapsed'
    ) {
      const rec = renderer.index.get(currentSel.position.blockId);
      if (rec) {
        const isRtl = rec.element.getAttribute('dir') === 'rtl';
        const forward = (ev.key === 'ArrowRight' && !isRtl) || (ev.key === 'ArrowLeft' && isRtl);
        const curOff = currentSel.position.offset.value;

        for (const span of rec.runs) {
          if (span.kind === 'atom') {
            if (forward && curOff === span.startUtf16) {
              ev.preventDefault();
              editor.callBatch([
                {
                  kind: 'set_selection',
                  payload: {
                    selection: {
                      kind: 'collapsed',
                      position: makeUtf16WirePosition(rec.blockId, span.endUtf16),
                    },
                    normalizeGrapheme: true,
                  },
                },
              ]);
              opts.onAfterCommit();
              return;
            }
            if (!forward && curOff === span.endUtf16) {
              ev.preventDefault();
              editor.callBatch([
                {
                  kind: 'set_selection',
                  payload: {
                    selection: {
                      kind: 'collapsed',
                      position: makeUtf16WirePosition(rec.blockId, span.startUtf16),
                    },
                    normalizeGrapheme: true,
                  },
                },
              ]);
              opts.onAfterCommit();
              return;
            }
          }
        }

        // Stepping from block boundary into an adjacent island selects the island as a node (`§8.2.7`)
        if (forward && curOff === rec.totalUtf16Len) {
          const adjIsland = findImmediateSiblingIsland(rec.element, 1);
          if (adjIsland) {
            ev.preventDefault();
            editor.callBatch([
              {
                kind: 'set_selection',
                payload: { selection: { kind: 'blocks', blockIds: [adjIsland] }, normalizeGrapheme: true },
              },
            ]);
            opts.onAfterCommit();
            return;
          }
        }
        if (!forward && curOff === 0) {
          const adjIsland = findImmediateSiblingIsland(rec.element, -1);
          if (adjIsland) {
            ev.preventDefault();
            editor.callBatch([
              {
                kind: 'set_selection',
                payload: { selection: { kind: 'blocks', blockIds: [adjIsland] }, normalizeGrapheme: true },
              },
            ]);
            opts.onAfterCommit();
            return;
          }
        }
      }
    }

    // Mod+K -> open Link Popover
    if (!opts.isReadOnly() && primaryMod && !ev.altKey && !ev.shiftKey && ev.key.toLowerCase() === 'k') {
      ev.preventDefault();
      surfaceEl.dispatchEvent(new CustomEvent('ravz:open-link-popover', { bubbles: true }));
      return;
    }

    // Extension & engine keymap resolution (`§7.4.1`)
    const hasCommandModifier = ev.ctrlKey || ev.metaKey || ev.altKey || ev.key.startsWith('F');
    if (hasCommandModifier || pendingFirstChord !== null) {
      const chord = normalizeKeyboardEventToChord(ev, apple);
      if (chord) {
        const resolved = editor.resolveKeymap(chord, pendingFirstChord, keymapPlatform);
        if (resolved.commandId) {
          pendingFirstChord = null;
          ev.preventDefault();
          if (!opts.isReadOnly()) {
            const out = editor.executeExtensionCommand(resolved.commandId);
            if (out.status === 'applied') {
              opts.onCommandAnnounce?.(resolved.commandId);
              opts.onAfterCommit();
            }
          }
          return;
        }
        // Check built-in shortcuts (`Mod+B/I/U/E/D/Z`, `Mod+Shift+Z/X/S/H/7/8/9/B/C`, `Mod+Alt+0..3`)
        const activeBlockId =
          currentSel.kind === 'collapsed'
            ? currentSel.position.blockId
            : currentSel.kind === 'range'
              ? currentSel.focus.blockId
              : currentSel.kind === 'blocks' && currentSel.blockIds[0]
                ? currentSel.blockIds[0]
                : null;
        const selectedBlockIds = currentSel.kind === 'blocks' ? currentSel.blockIds : [];
        const builtin = matchBuiltinFormattingOrHistoryShortcut(
          ev,
          apple,
          opts.isReadOnly(),
          activeBlockId,
          selectedBlockIds,
        );
        if (builtin) {
          pendingFirstChord = null;
          ev.preventDefault();
          const out = editor.dispatch(builtin.cmd);
          if (out.status === 'applied') {
            opts.onCommandAnnounce?.(builtin.label);
            opts.onAfterCommit();
          }
          return;
        }
        // Arm two-stroke chord prefix ONLY when an extension actually registered a prefix
        if (pendingFirstChord === null && (resolved as { isPrefix?: boolean }).isPrefix === true) {
          pendingFirstChord = chord;
          return;
        }
        pendingFirstChord = null;
      }
    }
  };

  const onClick = (ev: MouseEvent): void => {
    // Clicking directly on an island container frame selects it as a node (`§8.2.7`)
    if (isDirectIslandElement(ev.target)) {
      const bid = ev.target.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
      if (bid) {
        editor.callBatch([
          {
            kind: 'set_selection',
            payload: { selection: { kind: 'blocks', blockIds: [bid] }, normalizeGrapheme: true },
          },
        ]);
        opts.onAfterCommit();
      }
    }
  };

  surfaceEl.addEventListener('keydown', onKeyDown);
  const relKey = opts.trackListener?.('surface:keydown') ?? (() => {});
  surfaceEl.addEventListener('click', onClick);
  const relClick = opts.trackListener?.('surface:click') ?? (() => {});

  return () => {
    surfaceEl.removeEventListener('keydown', onKeyDown);
    relKey();
    surfaceEl.removeEventListener('click', onClick);
    relClick();
  };
}

function findAncestorIslandElement(node: Node | null, surfaceRoot: Element): HTMLElement | null {
  let cur: Node | null = node;
  while (cur !== null && cur !== surfaceRoot) {
    if (cur.nodeType === 1 && (cur as Element).hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)) {
      return cur as HTMLElement;
    }
    cur = cur.parentNode;
  }
  return null;
}

function findImmediateSiblingIsland(blockEl: HTMLElement, dir: 1 | -1): string | null {
  const sib = dir === 1 ? blockEl.nextElementSibling : blockEl.previousElementSibling;
  if (sib && sib.hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)) {
    return sib.getAttribute(DOM_CONTRACT_ATTRIBUTES.blockId);
  }
  return null;
}

function findAdjacentEditableBlock(renderer: DomRenderer, fromBlockId: string, dir: 1 | -1): string | null {
  const ordered = Array.from(renderer.index.values());
  const idx = ordered.findIndex((r) => r.blockId === fromBlockId);
  if (idx === -1) return null;
  for (let i = idx + dir; i >= 0 && i < ordered.length; i += dir) {
    const cand = ordered[i]!;
    if (cand.contentEl !== null && !cand.element.hasAttribute(DOM_CONTRACT_ATTRIBUTES.island)) {
      return cand.blockId;
    }
  }
  return null;
}
