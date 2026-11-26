import {
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';
import type { CSSProperties } from 'react';
import { applyCanonicalSelectionToDom } from '../dom/DomSelectionMapper';
import { LayoutIndex } from '../layout-index/LayoutIndex';
import type { BlockRendererRegistry, InlineRendererRegistry } from '../render/BlockRendererRegistry';
import { createDefaultRendererRegistry } from '../render/builtins/index';
import {
  useComposition,
  useDocumentMetadata,
  useRootIds,
  useSelection,
  useToolbarState,
} from '../store/hooks';
import type {
  ActiveMentionMenuState,
  ActiveSlashMenuState,
  InteractionStore,
} from '../store/InteractionStore';
import { lightTheme } from '../theme/lightTheme';
import { ThemeContext } from '../theme/ThemeContext';
import type { EditorTheme } from '../theme/tokens';
import type { BlockIdString, CommandInput } from '../types/wire';
import { BlockActionsMenu } from '../ui/BlockActionsMenu';
import type { BlockActionItem } from '../ui/BlockActionsMenu';
import { FloatingToolbar } from '../ui/FloatingToolbar';
import type { ToolbarItemSpec } from '../ui/FloatingToolbar';
import { MentionMenu } from '../ui/MentionMenu';
import type { MentionCandidateItem } from '../ui/MentionMenu';
import { SlashCommandMenu } from '../ui/SlashCommandMenu';
import type { SlashCommandItem } from '../ui/SlashCommandMenu';
import { BlockNodeView, computeNumberedRunIndices } from './BlockNodeView';
import type { RavzEditor } from './createEditor';
import { getInternalEditorAccess } from './internalAccess';
import type { KeyBinding } from './keymap';
import { KeymapResolver } from './keymap';

import { AUTO_VIRTUALIZATION_THRESHOLD } from '../constants/editor';
import { useDragPreview, useOverlaysSnapshot } from '../hooks';
import type { VirtualizationMode } from '../types/ui';

export type { VirtualizationMode };

export interface EditorSurfaceProps {
  readonly editor: RavzEditor;
  readonly theme?: EditorTheme | undefined;
  readonly readOnly?: boolean | undefined;
  readonly showDocumentTitle?: boolean | undefined;
  readonly documentTitlePlaceholder?: string | undefined;
  readonly renderers?: BlockRendererRegistry | undefined;
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  readonly toolbarItems?: readonly ToolbarItemSpec[] | undefined;
  readonly slashCommands?: readonly SlashCommandItem[] | undefined;
  readonly mentionItems?: readonly MentionCandidateItem[] | undefined;
  readonly blockActions?: readonly BlockActionItem[] | undefined;
  readonly keymap?: readonly KeyBinding[] | undefined;
  readonly virtualization?: VirtualizationMode | undefined;
  readonly maxContentWidth?: number | undefined;
  readonly style?: CSSProperties | undefined;
  readonly onLinkPress?: ((href: string) => void) | undefined;
  readonly onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
}

/**
 * Primary Notion-inspired unified React Web editing surface (`@ravz/react`).
 */
export const EditorSurface = memo(function EditorSurface(props: EditorSurfaceProps) {
  const {
    editor,
    theme = lightTheme,
    readOnly: readOnlyProp,
    showDocumentTitle = false,
    documentTitlePlaceholder = 'Untitled',
    renderers,
    inlineRenderers,
    toolbarItems,
    slashCommands,
    mentionItems,
    blockActions,
    keymap,
    virtualization = 'auto',
    maxContentWidth = 760,
    style,
    onLinkPress,
    onBlockRenderError,
  } = props;

  const internal = useMemo(() => getInternalEditorAccess(editor), [editor]);
  const store = internal.store;
  const interactions = internal.interactions;
  const rootIds = useRootIds(store);
  const toolbar = useToolbarState(store);
  const selection = useSelection(store);
  const composition = useComposition(store);
  const metadata = useDocumentMetadata(store);
  const dragPreview = useDragPreview(interactions);
  const overlays = useOverlaysSnapshot(interactions);

  const registry = renderers ?? internal.blockRenderers;
  const defaultRegistry = useMemo(() => createDefaultRendererRegistry(), []);
  const inlineRegistry = inlineRenderers ?? internal.inlineRenderers;
  const readOnly = readOnlyProp === true || toolbar.mode === 'readOnly';

  const surfaceElRef = useRef<HTMLDivElement | null>(null);
  const scrollElRef = useRef<HTMLDivElement | null>(null);
  const layoutIndexRef = useRef<LayoutIndex>(new LayoutIndex(36));
  const [scrollOffset, setScrollOffset] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(900);
  const [liveAnnouncement, setLiveAnnouncement] = useState('');

  const keymapResolver = useMemo(() => {
    if (!keymap) return internal.extensionKeymap;
    return new KeymapResolver({ userOverrides: keymap });
  }, [internal.extensionKeymap, keymap]);

  const useWindowing =
    virtualization === 'windowed' ||
    (virtualization === 'auto' && rootIds.length >= AUTO_VIRTUALIZATION_THRESHOLD);

  const rootNumberedRuns = useMemo(
    () => computeNumberedRunIndices(store, rootIds),
    [rootIds, store],
  );

  useEffect(() => {
    editor.setAccessibilityAnnouncer((msg) => setLiveAnnouncement(msg));
    return () => editor.setAccessibilityAnnouncer(undefined);
  }, [editor]);

  // Keep cross-block Range selection synchronized in DOM when updated programmatically
  useEffect(() => {
    if (readOnly || selection.kind !== 'textRange') return;
    if (selection.anchor.blockId === selection.focus.blockId) return;
    const surfaceEl = surfaceElRef.current;
    if (surfaceEl) {
      applyCanonicalSelectionToDom(surfaceEl, selection);
    }
  }, [readOnly, selection]);

  // Global keyboard handler when block-level selection (`Selection::Block`) is active
  useEffect(() => {
    if (readOnly || selection.kind !== 'block') return;

    const onKeyDown = (ev: KeyboardEvent) => {
      const target = ev.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.isContentEditable)
      ) {
        return;
      }

      const mod = ev.metaKey || ev.ctrlKey;
      if (mod && (ev.key === 'z' || ev.key === 'Z')) {
        ev.preventDefault();
        if (ev.shiftKey) editor.redo();
        else editor.undo();
        return;
      }
      if (mod && (ev.key === 'd' || ev.key === 'D')) {
        ev.preventDefault();
        editor.dispatchCommand({ type: 'DuplicateBlocks', blockIds: selection.blockIds });
        return;
      }
      if (mod && (ev.key === 'a' || ev.key === 'A')) {
        ev.preventDefault();
        editor.setSelection({ kind: 'block', blockIds: [...store.getRootIds()] });
        return;
      }
      if (ev.key === 'Backspace' || ev.key === 'Delete') {
        ev.preventDefault();
        editor.dispatchCommand({ type: 'DeleteBlocks', blockIds: selection.blockIds });
        return;
      }
      if (ev.altKey && ev.key === 'ArrowUp' && selection.blockIds.length === 1) {
        const bid = selection.blockIds[0];
        if (bid) {
          ev.preventDefault();
          editor.dispatchCommand({ type: 'MoveBlockUp', blockId: bid });
        }
        return;
      }
      if (ev.altKey && ev.key === 'ArrowDown' && selection.blockIds.length === 1) {
        const bid = selection.blockIds[0];
        if (bid) {
          ev.preventDefault();
          editor.dispatchCommand({ type: 'MoveBlockDown', blockId: bid });
        }
        return;
      }
      if (ev.key === 'Enter') {
        const lastSelected = selection.blockIds[selection.blockIds.length - 1];
        if (lastSelected) {
          ev.preventDefault();
          editor.dispatchCommand({
            type: 'InsertBlockAfter',
            targetBlockId: lastSelected,
            blockType: 'core.paragraph',
          });
        }
        return;
      }
      if (ev.key === 'Escape') {
        const firstSelected = selection.blockIds[0];
        if (firstSelected) {
          ev.preventDefault();
          const blk = store.getBlock(firstSelected);
          editor.setSelection({
            kind: 'collapsed',
            blockId: firstSelected,
            offsetUtf16: blk ? blk.utf16Len : 0,
          });
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [editor, readOnly, selection, store]);

  const dispatchCommand = useCallback(
    (cmd: CommandInput) => {
      editor.dispatchCommand(cmd);
    },
    [editor],
  );

  const handleNavigateAdjacentBlock = useCallback(
    (blockId: string, direction: 'prev' | 'next'): boolean => {
      const idx = rootIds.indexOf(blockId);
      if (idx < 0) return false;
      const nextId = direction === 'prev' ? rootIds[idx - 1] : rootIds[idx + 1];
      if (!nextId) return false;
      const targetBlk = store.getBlock(nextId);
      if (!targetBlk) return false;
      editor.setSelection({
        kind: 'collapsed',
        blockId: nextId,
        offsetUtf16: direction === 'prev' ? targetBlk.utf16Len : 0,
      });
      return true;
    },
    [editor, rootIds, store],
  );

  const handleExecuteSlashItem = useCallback(
    (item: SlashCommandItem, slashState: ActiveSlashMenuState) => {
      interactions.setSlashMenu(null);
      if (item.targetBlockType) {
        editor.dispatchCommand({
          type: 'ExecuteSlashCommand',
          blockId: slashState.blockId,
          slashStartUtf16: slashState.slashStartUtf16,
          slashEndUtf16: slashState.slashEndUtf16,
          blockType: item.targetBlockType,
          ...(item.targetProperties ? { properties: { ...item.targetProperties } } : {}),
        });
      } else if (item.command.type === 'Custom') {
        editor.dispatchCommand({
          type: 'ExecuteSlashCommand',
          blockId: slashState.blockId,
          slashStartUtf16: slashState.slashStartUtf16,
          slashEndUtf16: slashState.slashEndUtf16,
          customCommand: item.command.name,
          ...(item.command.args ? { customArgs: item.command.args } : {}),
        });
      } else {
        // Clean `/query` first, then run arbitrary command
        editor.dispatchIntent({
          type: 'ReplaceRange',
          blockId: slashState.blockId,
          startUtf16: slashState.slashStartUtf16,
          endUtf16: slashState.slashEndUtf16,
          text: '',
        });
        editor.dispatchCommand(item.command);
      }
    },
    [editor, interactions],
  );

  const handleSelectMention = useCallback(
    (item: MentionCandidateItem, mentionState: ActiveMentionMenuState) => {
      interactions.setMentionMenu(null);
      editor.dispatchIntent({
        type: 'ReplaceRange',
        blockId: mentionState.blockId,
        startUtf16: mentionState.triggerStartUtf16,
        endUtf16: mentionState.triggerEndUtf16,
        text: '',
      });
      editor.dispatchCommand({
        type: 'InsertInlineNode',
        kind: 'inline.mention',
        attrs: {
          id: item.id,
          label: item.label,
          entity_type: item.entityType,
        },
      });
      editor.dispatchIntent({ type: 'InsertText', text: ' ' });
    },
    [editor, interactions],
  );

  const handleCopyBlocks = useCallback(
    (blockIds: readonly BlockIdString[]) => {
      editor.setSelection({ kind: 'block', blockIds: [...blockIds] });
      const payload = internal.clipboard.copySelection();
      if (typeof navigator !== 'undefined' && navigator.clipboard) {
        void navigator.clipboard.writeText(payload.plainText);
      }
    },
    [editor, internal.clipboard],
  );

  const handleBlockMeasured = useCallback(
    (blockId: string, height: number) => {
      if (!useWindowing) return;
      const anchor = layoutIndexRef.current.findTopVisibleAnchor(scrollOffset);
      const { scrollOffsetDelta } = layoutIndexRef.current.applyMeasuredHeightWithAnchor(
        blockId,
        height,
        anchor,
      );
      if (scrollOffsetDelta !== 0 && scrollElRef.current) {
        scrollElRef.current.scrollTop = Math.max(0, scrollElRef.current.scrollTop + scrollOffsetDelta);
      }
    },
    [scrollOffset, useWindowing],
  );

  useEffect(() => {
    const el = scrollElRef.current;
    if (!el) return;
    const measure = () => setViewportHeight(el.clientHeight || window.innerHeight || 900);
    measure();
    window.addEventListener('resize', measure);
    return () => window.removeEventListener('resize', measure);
  }, []);

  const windowed = useMemo(() => {
    if (!useWindowing) return null;
    layoutIndexRef.current.syncBlockOrder(rootIds);
    return layoutIndexRef.current.computeWindow({
      scrollOffset,
      viewportHeight,
      overscanPx: 480,
      selection,
      composition,
      draggedBlockId: dragPreview?.draggedBlockIds[0] ?? null,
    });
  }, [composition, dragPreview, rootIds, scrollOffset, selection, useWindowing, viewportHeight]);

  const rootIndexMap = useMemo(() => {
    const map = new Map<BlockIdString, number>();
    for (let i = 0; i < rootIds.length; i++) {
      const id = rootIds[i];
      if (id) map.set(id, i);
    }
    return map;
  }, [rootIds]);

  const blockMenuTarget = overlays.blockMenu
    ? store.getBlock(overlays.blockMenu.blockId)
    : undefined;
  const convertibleTargets = blockMenuTarget
    ? editor.getConvertibleTargets(blockMenuTarget.blockType)
    : [];
  const docTitle = typeof metadata.title === 'string' ? metadata.title : '';

  return (
    <ThemeContext.Provider value={theme}>
      <div
        ref={scrollElRef}
        data-ravz-scroll-container="true"
        onScroll={(ev) => {
          if (useWindowing) {
            setScrollOffset(ev.currentTarget.scrollTop);
          }
        }}
        onMouseLeave={() => interactions.setHoveredBlockId(null)}
        style={{
          position: 'relative',
          width: '100%',
          height: '100%',
          overflowY: 'auto',
          backgroundColor: theme.colors.background,
          color: theme.colors.textPrimary,
          fontFamily:
            theme.typography.bodyFontFamily === 'System'
              ? 'ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Roboto, sans-serif'
              : theme.typography.bodyFontFamily,
          WebkitFontSmoothing: 'antialiased',
          ...style,
        }}
      >
        <div
          aria-live="polite"
          style={{
            position: 'absolute',
            width: 1,
            height: 1,
            overflow: 'hidden',
            clip: 'rect(0 0 0 0)',
          }}
        >
          {liveAnnouncement}
        </div>

        <div
          ref={surfaceElRef}
          role="document"
          aria-label={docTitle || 'Document editor'}
          data-ravz-surface="true"
          data-ravz-theme={theme.mode}
          data-ravz-readonly={readOnly ? 'true' : 'false'}
          style={{
            maxWidth: maxContentWidth,
            margin: '0 auto',
            padding: '44px 64px 120px',
            boxSizing: 'border-box',
          }}
        >
          {showDocumentTitle ? (
            <div style={{ marginBottom: 22 }}>
              {!readOnly ? (
                <input
                  type="text"
                  data-ravz-doc-title="true"
                  value={docTitle}
                  placeholder={documentTitlePlaceholder}
                  onChange={(ev) =>
                    editor.dispatchCommand({
                      type: 'UpdateDocumentMetadata',
                      patch: { title: ev.target.value },
                    })
                  }
                  onKeyDown={(ev) => {
                    if (ev.key === 'Enter' || ev.key === 'ArrowDown') {
                      ev.preventDefault();
                      const firstId = rootIds[0];
                      if (firstId) {
                        editor.setSelection({ kind: 'collapsed', blockId: firstId, offsetUtf16: 0 });
                      }
                    }
                  }}
                  style={{
                    width: '100%',
                    border: 'none',
                    outline: 'none',
                    background: 'transparent',
                    color: theme.colors.textPrimary,
                    fontSize: 38,
                    fontWeight: 700,
                    lineHeight: '46px',
                    letterSpacing: '-0.025em',
                    padding: '0 4px',
                  }}
                />
              ) : docTitle ? (
                <h1
                  style={{
                    margin: 0,
                    padding: '0 4px',
                    color: theme.colors.textPrimary,
                    fontSize: 38,
                    fontWeight: 700,
                    lineHeight: '46px',
                    letterSpacing: '-0.025em',
                  }}
                >
                  {docTitle}
                </h1>
              ) : null}
            </div>
          ) : null}

          {useWindowing && windowed ? (
            <>
              {windowed.topSpacerHeight > 0 ? (
                <div style={{ height: windowed.topSpacerHeight }} />
              ) : null}
              {windowed.renderedBlockIds.map((id) => (
                <BlockNodeView
                  key={id}
                  blockId={id}
                  internal={internal}
                  editor={editor}
                  registry={registry}
                  defaultRegistry={defaultRegistry}
                  inlineRenderers={inlineRegistry}
                  keymapResolver={keymapResolver}
                  surfaceElRef={surfaceElRef}
                  scrollElRef={scrollElRef}
                  theme={theme}
                  readOnly={readOnly}
                  depth={0}
                  siblingIndex={rootIndexMap.get(id) ?? 0}
                  numberedRunIndex={rootNumberedRuns.get(id)}
                  onLinkPress={onLinkPress}
                  onBlockRenderError={onBlockRenderError}
                  onNavigateAdjacentBlock={handleNavigateAdjacentBlock}
                  onBlockMeasured={handleBlockMeasured}
                />
              ))}
              {windowed.bottomSpacerHeight > 0 ? (
                <div style={{ height: windowed.bottomSpacerHeight }} />
              ) : null}
            </>
          ) : (
            rootIds.map((id, idx) => (
              <BlockNodeView
                key={id}
                blockId={id}
                internal={internal}
                editor={editor}
                registry={registry}
                defaultRegistry={defaultRegistry}
                inlineRenderers={inlineRegistry}
                keymapResolver={keymapResolver}
                surfaceElRef={surfaceElRef}
                scrollElRef={scrollElRef}
                theme={theme}
                readOnly={readOnly}
                depth={0}
                siblingIndex={idx}
                numberedRunIndex={rootNumberedRuns.get(id)}
                onLinkPress={onLinkPress}
                onBlockRenderError={onBlockRenderError}
                onNavigateAdjacentBlock={handleNavigateAdjacentBlock}
              />
            ))
          )}

          {!readOnly ? (
            <div
              data-ravz-canvas-tail="true"
              onClick={() => {
                const lastId = rootIds[rootIds.length - 1];
                if (!lastId) return;
                const lastBlock = store.getBlock(lastId);
                if (
                  lastBlock &&
                  lastBlock.blockType === 'core.paragraph' &&
                  lastBlock.utf16Len === 0
                ) {
                  editor.setSelection({ kind: 'collapsed', blockId: lastId, offsetUtf16: 0 });
                } else {
                  editor.dispatchCommand({
                    type: 'InsertBlockAfter',
                    targetBlockId: lastId,
                    blockType: 'core.paragraph',
                  });
                }
              }}
              style={{
                minHeight: 96,
                cursor: 'text',
              }}
            />
          ) : null}
        </div>

        {dragPreview ? (
          <div
            aria-hidden="true"
            data-ravz-drop-indicator="true"
            style={{
              position: 'fixed',
              top: dragPreview.indicatorY - 1.5,
              left: dragPreview.indicatorLeft,
              width: dragPreview.indicatorWidth,
              height: 3,
              borderRadius: 2,
              backgroundColor: dragPreview.valid ? theme.colors.accent : theme.colors.danger,
              pointerEvents: 'none',
              zIndex: 1400,
            }}
          >
            {dragPreview.draggedBlockIds.length > 1 ? (
              <span
                style={{
                  position: 'absolute',
                  right: 0,
                  top: -22,
                  padding: '2px 7px',
                  borderRadius: 999,
                  backgroundColor: theme.colors.accent,
                  color: theme.colors.accentText,
                  fontSize: 11,
                  fontWeight: 600,
                }}
              >
                Moving {dragPreview.draggedBlockIds.length} blocks
              </span>
            ) : null}
          </div>
        ) : null}

        <FloatingToolbar
          store={store}
          dispatchCommand={dispatchCommand}
          customItems={toolbarItems}
        />

        <SlashCommandMenu
          state={overlays.slash}
          customItems={slashCommands}
          onExecuteItem={handleExecuteSlashItem}
          onClose={() => interactions.setSlashMenu(null)}
        />

        <MentionMenu
          state={overlays.mention}
          items={mentionItems}
          onSelectMention={handleSelectMention}
          onClose={() => interactions.setMentionMenu(null)}
        />

        <BlockActionsMenu
          state={overlays.blockMenu}
          selectedBlockIds={selection.kind === 'block' ? selection.blockIds : []}
          convertibleTargets={convertibleTargets}
          customActions={blockActions}
          onDispatch={dispatchCommand}
          onCopyBlock={handleCopyBlocks}
          onClose={() => interactions.setBlockMenu(null)}
        />
      </div>
    </ThemeContext.Provider>
  );
});
