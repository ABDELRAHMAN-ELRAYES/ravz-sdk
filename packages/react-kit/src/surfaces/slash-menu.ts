"use client";

/**
 * Slash Command Menu (`@ravz/react-kit/src/surfaces/slash-menu.ts`, §10.8, ADR-K07).
 *
 * - Triggers on `/` at the start of an empty text block or after whitespace.
 * - Never triggers inside `core.code` blocks or during IME composition (`capabilities.isComposing`).
 * - Executes `commands.executeSlashCommand(...)` in ONE atomic engine transaction (strips `/query`
 *   and applies block transform or extension command with `TransactionOrigin::SlashCommand`).
 * - Focus remains in the editable surface; exposes `role="listbox"` + polite live region count.
 */

import {
  createElement,
  useCallback,
  useEffect,
  useId,
  useMemo,
  useState,
  type ReactElement,
} from 'react';
import type { IconName } from '@ravz/icons';
import {
  commands,
  FloatingLayer,
  useCapabilityDetails,
  useCommands,
  useEditorState,
  useSchemaFeatures,
  useSelection,
  useSurfaceGeometry,
  useUiItems,
  type RenderBlockMirror,
  type VirtualAnchorRect,
} from '@ravz/react';
import { formatSlashResultCount } from '../i18n/format';
import { ExtensionIcon, KitIcon } from '../icons/icons';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';

/** @public */
export interface SlashTriggerMatch {
  readonly blockId: string;
  readonly slashStartUtf16: number;
  readonly slashEndUtf16: number;
  readonly query: string;
}

/**
 * Pure slash-trigger matcher (`§10.8`):
 * Matches `/` at offset 0 or immediately after whitespace, up to the collapsed caret offset,
 * containing no internal whitespace.
 * @public
 */
export function matchSlashTrigger(
  blockText: string,
  caretUtf16: number,
  blockId: string,
): SlashTriggerMatch | null {
  if (caretUtf16 <= 0 || caretUtf16 > blockText.length) return null;
  const beforeCaret = blockText.slice(0, caretUtf16);
  const slashIdx = beforeCaret.lastIndexOf('/');
  if (slashIdx === -1) return null;
  if (slashIdx > 0 && !/\s/.test(beforeCaret[slashIdx - 1]!)) return null;
  const query = beforeCaret.slice(slashIdx + 1);
  if (/\s/.test(query)) return null;
  return {
    blockId,
    slashStartUtf16: slashIdx,
    slashEndUtf16: caretUtf16,
    query,
  };
}

function findBlockPlainText(
  nodes: readonly RenderBlockMirror[],
  blockId: string,
): string | null {
  for (const n of nodes) {
    if (String(n.id) === blockId) {
      const runs = n.content?.runs;
      if (!Array.isArray(runs)) return '';
      return runs.map((r) => (r.hardBreak ? '\n' : r.text ?? '')).join('');
    }
    if (n.children && n.children.length > 0) {
      const hit = findBlockPlainText(n.children, blockId);
      if (hit !== null) return hit;
    }
  }
  return null;
}

interface SlashMenuItem {
  readonly id: string;
  readonly label: string;
  readonly keywords: string;
  readonly icon?: IconName | undefined;
  readonly extensionIconData?: string | null | undefined;
  readonly blockType?: string | undefined;
  readonly properties?: Record<string, unknown> | undefined;
  readonly customCommand?: string | undefined;
}

/** @public */
export interface SlashMenuProps {
  readonly enabled?: boolean | undefined;
  readonly hasAssetAdapter?: boolean | undefined;
  readonly onRequestImage?: (() => void) | undefined;
  readonly onRequestTable?: (() => void) | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/** @public */
export function SlashMenu(props: SlashMenuProps): ReactElement | null {
  const {
    enabled = true,
    hasAssetAdapter = false,
    onRequestImage,
    onRequestTable,
    classNames,
    portalContainer,
  } = props;

  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const schema = useSchemaFeatures();
  const selection = useSelection();
  const geometry = useSurfaceGeometry();
  const { dispatch } = useCommands();
  const extSlashItems = useUiItems('slash');

  const activeBlockText = useEditorState((snap) => {
    if (!snap.renderTree || selection.kind !== 'collapsed') return null;
    return findBlockPlainText(snap.renderTree.root, selection.position.blockId);
  });

  const [dismissedTriggerKey, setDismissedTriggerKey] = useState<string | null>(null);
  const [directPickerBlockId, setDirectPickerBlockId] = useState<string | null>(null);
  const [activeIndex, setActiveIndex] = useState(0);
  const listboxId = useId();

  // Direct new-block picker opened by `+` button without inserting literal `'/'`
  useEffect(() => {
    if (typeof document === 'undefined') return;
    const doc = geometry.getSurfaceElement()?.ownerDocument ?? document;
    const onOpenPicker = (ev: Event): void => {
      const surf = geometry.getSurfaceElement();
      if (surf && ev.target && ev.target !== surf && !surf.contains(ev.target as Node)) return;
      const bid = (ev as CustomEvent<{ blockId?: string }>).detail?.blockId;
      if (bid) {
        setDismissedTriggerKey(null);
        setDirectPickerBlockId(bid);
      }
    };
    doc.addEventListener('ravz:open-block-picker', onOpenPicker);
    return () => doc.removeEventListener('ravz:open-block-picker', onOpenPicker);
  }, [geometry]);

  // Dismiss direct picker if user moves collapsed caret to a different block
  useEffect(() => {
    if (!directPickerBlockId) return;
    if (selection.kind === 'collapsed' && selection.position.blockId !== directPickerBlockId) {
      setDirectPickerBlockId(null);
    }
  }, [directPickerBlockId, selection]);

  const trigger: SlashTriggerMatch | null = useMemo(() => {
    if (
      !enabled ||
      capabilities.readOnly ||
      capabilities.isComposing ||
      capabilities.activeBlockType === 'core.code'
    ) {
      return null;
    }
    if (directPickerBlockId) {
      const text = activeBlockText ?? '';
      if (/\s/.test(text)) return null;
      const offsetVal =
        selection.kind === 'collapsed' && selection.position.blockId === directPickerBlockId
          ? selection.position.offset.value
          : text.length;
      return {
        blockId: directPickerBlockId,
        slashStartUtf16: 0,
        slashEndUtf16: offsetVal,
        query: text,
      };
    }
    if (selection.kind !== 'collapsed' || activeBlockText === null) {
      return null;
    }
    return matchSlashTrigger(activeBlockText, selection.position.offset.value, selection.position.blockId);
  }, [enabled, capabilities.readOnly, capabilities.isComposing, capabilities.activeBlockType, selection, activeBlockText, directPickerBlockId]);

  const triggerKey = trigger ? `${trigger.blockId}:${trigger.slashStartUtf16}:${directPickerBlockId ? 'direct' : 'slash'}` : null;
  const isOpen = trigger !== null && triggerKey !== dismissedTriggerKey;

  const allItems = useMemo<SlashMenuItem[]>(() => {
    const m = themeCtx.messages;
    const list: SlashMenuItem[] = [];
    const addIfKind = (kind: string, item: SlashMenuItem): void => {
      if (schema.blockKinds.includes(kind)) list.push(item);
    };

    addIfKind('core.paragraph', { id: 'paragraph', label: m['block.paragraph'], keywords: 'text paragraph p', icon: 'text', blockType: 'core.paragraph' });
    if (schema.blockKinds.includes('core.heading')) {
      for (const lvl of schema.headingLevels) {
        const key = lvl === 1 ? 'block.heading1' : lvl === 2 ? 'block.heading2' : 'block.heading3';
        const icon: IconName = lvl === 1 ? 'heading-1' : lvl === 2 ? 'heading-2' : 'heading-3';
        list.push({
          id: `heading-${lvl}`,
          label: m[key],
          keywords: `heading h${lvl} title`,
          icon,
          blockType: 'core.heading',
          properties: { level: lvl },
        });
      }
    }
    addIfKind('core.bullet_list_item', { id: 'bulleted-list', label: m['block.bulletedList'], keywords: 'bullet list ul', icon: 'bulleted-list', blockType: 'core.bullet_list_item' });
    addIfKind('core.numbered_list_item', { id: 'numbered-list', label: m['block.numberedList'], keywords: 'number ordered list ol', icon: 'numbered-list', blockType: 'core.numbered_list_item' });
    addIfKind('core.todo_item', { id: 'todo-list', label: m['block.todoList'], keywords: 'todo task checkbox', icon: 'todo-list', blockType: 'core.todo_item' });
    addIfKind('core.toggle', { id: 'toggle', label: m['block.toggle'], keywords: 'toggle collapse accordion', icon: 'toggle', blockType: 'core.toggle' });
    addIfKind('core.quote', { id: 'quote', label: m['block.quote'], keywords: 'quote blockquote', icon: 'quote', blockType: 'core.quote' });
    addIfKind('core.callout', { id: 'callout', label: m['block.callout'], keywords: 'callout info note', icon: 'callout', blockType: 'core.callout' });
    addIfKind('core.code', { id: 'code-block', label: m['block.codeBlock'], keywords: 'code snippet pre', icon: 'code-block', blockType: 'core.code' });
    addIfKind('core.divider', { id: 'divider', label: m['block.divider'], keywords: 'divider hr line', icon: 'divider', blockType: 'core.divider' });
    addIfKind('core.table', { id: 'table', label: m['block.table'], keywords: 'table grid', icon: 'table', blockType: 'core.table' });
    if (hasAssetAdapter) {
      addIfKind('core.image', { id: 'image', label: m['block.image'], keywords: 'image photo media', icon: 'image', blockType: 'core.image' });
    }
    for (const ext of extSlashItems) {
      if (!ext.enabled || !ext.commandId) continue;
      list.push({
        id: ext.id,
        label: ext.label || ext.accessibleName,
        keywords: `${ext.label} ${ext.id}`.toLowerCase(),
        extensionIconData: ext.icon,
        customCommand: ext.commandId,
      });
    }
    return list;
  }, [schema, themeCtx.messages, hasAssetAdapter, extSlashItems]);

  const filtered = useMemo(() => {
    if (!trigger) return [];
    const q = trigger.query.trim().toLowerCase();
    if (!q) return allItems;
    return allItems.filter(
      (item) =>
        item.label.toLowerCase().includes(q) ||
        item.keywords.toLowerCase().includes(q) ||
        item.id.toLowerCase().includes(q),
    );
  }, [allItems, trigger]);

  useEffect(() => {
    setActiveIndex(0);
  }, [trigger?.query, isOpen]);

  const executeItem = useCallback(
    (item: SlashMenuItem) => {
      if (!trigger) return;
      const isDirectEmpty =
        directPickerBlockId === trigger.blockId && trigger.slashStartUtf16 === 0 && trigger.slashEndUtf16 === 0;
      setDirectPickerBlockId(null);

      if (item.id === 'image' && onRequestImage) {
        if (!isDirectEmpty) {
          dispatch(
            commands.executeSlashCommand({
              blockId: trigger.blockId,
              slashStartUtf16: trigger.slashStartUtf16,
              slashEndUtf16: trigger.slashEndUtf16,
              blockType: 'core.paragraph',
            }),
          );
        }
        onRequestImage();
        return;
      }
      if (item.id === 'table') {
        const tableProps = {
          columns: 3,
          has_header_row: false,
          rows: [
            ['', '', ''],
            ['', '', ''],
            ['', '', ''],
          ],
        };
        dispatch(
          commands.executeSlashCommand({
            blockId: trigger.blockId,
            slashStartUtf16: trigger.slashStartUtf16,
            slashEndUtf16: trigger.slashEndUtf16,
            blockType: 'core.table',
            properties: tableProps,
          }),
        );
        setDismissedTriggerKey(null);
        return;
      }
      // Single-transaction ExecuteSlashCommand (`§10.8`) — handles both `/` replacement and direct-empty `ReplaceBlock`
      dispatch(
        commands.executeSlashCommand({
          blockId: trigger.blockId,
          slashStartUtf16: trigger.slashStartUtf16,
          slashEndUtf16: trigger.slashEndUtf16,
          ...(item.blockType ? { blockType: item.blockType } : {}),
          ...(item.properties ? { properties: item.properties } : {}),
          ...(item.customCommand ? { customCommand: item.customCommand } : {}),
        }),
      );
      setDismissedTriggerKey(null);
    },
    [trigger, directPickerBlockId, dispatch, onRequestImage, onRequestTable],
  );

  // Notify siblings (e.g., BlockMenu) when SlashMenu opens so menus never overlap
  useEffect(() => {
    if (!isOpen) return;
    const surf = geometry.getSurfaceElement();
    if (!surf) return;
    surf.dispatchEvent(new CustomEvent('ravz:slash-open'));
  }, [isOpen, geometry]);

  // Intercept ArrowDown / ArrowUp / Enter / Tab / Escape on document while SlashMenu is open
  useEffect(() => {
    if (!isOpen) return;
    const surf = geometry.getSurfaceElement();
    const doc = surf?.ownerDocument;
    if (!surf || !doc) return;
    const onKeyDown = (ev: KeyboardEvent): void => {
      if (ev.isComposing) return;
      if (ev.key === 'Escape') {
        ev.preventDefault();
        ev.stopPropagation();
        setDirectPickerBlockId(null);
        setDismissedTriggerKey(triggerKey);
        return;
      }
      if (filtered.length === 0) return;
      if (ev.key === 'ArrowDown') {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((prev) => (prev + 1) % filtered.length);
      } else if (ev.key === 'ArrowUp') {
        ev.preventDefault();
        ev.stopPropagation();
        setActiveIndex((prev) => (prev - 1 + filtered.length) % filtered.length);
      } else if (ev.key === 'Enter' || ev.key === 'Tab') {
        const chosen = filtered[activeIndex];
        if (chosen) {
          ev.preventDefault();
          ev.stopPropagation();
          executeItem(chosen);
        }
      }
    };
    const onDocPointerDown = (ev: Event): void => {
      const t = ev.target as Element | null;
      if (t?.closest?.(`[id="${listboxId}"]`)) return;
      setDirectPickerBlockId(null);
      setDismissedTriggerKey(triggerKey);
    };
    doc.addEventListener('keydown', onKeyDown, true);
    doc.addEventListener('pointerdown', onDocPointerDown, true);
    return () => {
      doc.removeEventListener('keydown', onKeyDown, true);
      doc.removeEventListener('pointerdown', onDocPointerDown, true);
    };
  }, [isOpen, filtered, activeIndex, executeItem, geometry, triggerKey, listboxId]);

  if (!isOpen) return null;

  const getAnchorRect = (): VirtualAnchorRect | null =>
    geometry.getCaretRect() ?? (trigger ? geometry.getBlockRect(trigger.blockId) : null);
  const countAnnouncement = formatSlashResultCount(themeCtx.messages, filtered.length, themeCtx.locale);

  return createElement(
    FloatingLayer,
    {
      open: true,
      getAnchorRect,
      placement: 'bottom-start',
      offsetPx: 6,
      portalContainer: portalContainer ?? themeCtx.portalContainer,
    },
    createElement(
      'div',
      {
        id: listboxId,
        role: 'listbox',
        'aria-label': themeCtx.messages['slash.label'],
        className: classNames?.['slash-menu'],
        'data-ravz-part': 'slash-menu',
      },
      createElement(
        'div',
        {
          role: 'status',
          'aria-live': 'polite',
          'aria-atomic': true,
          style: {
            position: 'absolute',
            width: '1px',
            height: '1px',
            overflow: 'hidden',
            clipPath: 'inset(50%)',
          },
        },
        countAnnouncement,
      ),
      filtered.length === 0
        ? createElement('div', { 'data-ravz-part': 'menu-item', 'data-disabled': 'true' }, themeCtx.messages['slash.empty'])
        : filtered.map((item, idx) =>
            createElement(
              'button',
              {
                key: item.id,
                id: `${listboxId}-opt-${item.id}`,
                type: 'button',
                role: 'option',
                'aria-selected': idx === activeIndex,
                'data-ravz-part': 'menu-item',
                'data-active': idx === activeIndex ? 'true' : undefined,
                onMouseDown: (ev: { preventDefault(): void }) => ev.preventDefault(),
                onClick: () => executeItem(item),
              },
              createElement(
                'span',
                { 'data-ravz-menu-row': 'true' },
                createElement(
                  'span',
                  { 'data-ravz-menu-label': 'true' },
                  item.icon
                    ? createElement(KitIcon, { name: item.icon, size: 16 })
                    : createElement(ExtensionIcon, { iconData: item.extensionIconData, size: 16 }),
                  item.label,
                ),
                (() => {
                  const HINT_MAP: Record<string, string> = {
                    'heading-1': '#',
                    'heading-2': '##',
                    'heading-3': '###',
                    'bulleted-list': '-',
                    'numbered-list': '1.',
                    'todo-list': '[]',
                    toggle: '>',
                    quote: '"',
                    'code-block': '```',
                    divider: '---',
                  };
                  const hint = HINT_MAP[item.id];
                  return hint ? createElement('kbd', { 'data-ravz-menu-hint': 'true' }, hint) : null;
                })(),
              ),
            ),
          ),
      createElement(
        'div',
        { 'data-ravz-menu-footer': 'true' },
        createElement('span', null, 'Close menu'),
        createElement('kbd', { 'data-ravz-menu-hint': 'true' }, 'esc'),
      ),
    ),
  );
}
SlashMenu.displayName = 'SlashMenu';
