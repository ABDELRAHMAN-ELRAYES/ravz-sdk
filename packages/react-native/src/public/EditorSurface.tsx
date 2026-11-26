import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AccessibilityInfo,
  FlatList,
  KeyboardAvoidingView,
  Platform,
  ScrollView,
  Text,
  TextInput,
  View,
} from 'react-native';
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
import { lightTheme } from '../theme/lightTheme';
import { ThemeContext } from '../theme/ThemeContext';
import type { EditorTheme } from '../theme/tokens';
import type { BlockIdString, CommandInput } from '../types/wire';
import { BlockActionsMenu } from '../ui/BlockActionsMenu';
import type { BlockActionItem } from '../ui/BlockActionsMenu';
import { FormattingToolbar } from '../ui/FormattingToolbar';
import type { ToolbarItemSpec } from '../ui/FormattingToolbar';
import { SlashCommandMenu } from '../ui/SlashCommandMenu';
import type { SlashCommandItem } from '../ui/SlashCommandMenu';
import { BlockNodeView, computeNumberedRunIndices } from './BlockNodeView';
import type { RavzEditor } from './createEditor';
import { getInternalEditorAccess } from './internalAccess';
import type { KeyBinding } from './keymap';
import { KeymapResolver } from './keymap';

export type VirtualizationMode = 'tier1' | 'layout-index';

/** Props accepted by {@link EditorSurface}. */
export interface EditorSurfaceProps {
  /** Managed editor controller created by `createEditor()`. */
  readonly editor: RavzEditor;
  /** Light, dark, or customized theme produced by `createTheme()`. */
  readonly theme?: EditorTheme | undefined;
  /** Optional read-only override preserving the exact same rendering pipeline (`§2.3`, `§8.3`). */
  readonly readOnly?: boolean | undefined;
  /** Whether to show an editable document title backed by `documentMetadata.title` (default `false`). */
  readonly showDocumentTitle?: boolean | undefined;
  /** Optional custom block renderer registry overriding the editor's sealed registry. */
  readonly renderers?: BlockRendererRegistry | undefined;
  /** Optional custom inline renderer registry overriding the editor's sealed registry. */
  readonly inlineRenderers?: InlineRendererRegistry | undefined;
  /** Custom toolbar action items appended to the formatting bar. */
  readonly toolbarItems?: readonly ToolbarItemSpec[] | undefined;
  /** Custom slash-menu entries appended to built-in block commands. */
  readonly slashCommands?: readonly SlashCommandItem[] | undefined;
  /** Custom block-actions menu entries appended to the block context menu. */
  readonly blockActions?: readonly BlockActionItem[] | undefined;
  /** Keyboard shortcut overrides (`userOverride > customExtension > builtinDefault`). */
  readonly keymap?: readonly KeyBinding[] | undefined;
  /** Virtualization mode (`'tier1'` default or opt-in `'layout-index'`). */
  readonly virtualization?: VirtualizationMode | undefined;
  /** Safe link tap callback invoked for allowlisted URLs only. */
  readonly onLinkPress?: ((href: string) => void) | undefined;
  /** Fault-isolation notification invoked when a custom or built-in block renderer throws. */
  readonly onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
}

interface ActiveSlashTrigger {
  readonly blockId: BlockIdString;
  readonly slashStartUtf16: number;
  readonly slashEndUtf16: number;
  readonly query: string;
}

function detectSlashTrigger(
  blockId: BlockIdString,
  plainText: string,
  caretUtf16: number,
): ActiveSlashTrigger | null {
  if (caretUtf16 < 1 || caretUtf16 > plainText.length) return null;
  const before = plainText.slice(0, caretUtf16);
  const slashIdx = before.lastIndexOf('/');
  if (slashIdx < 0) return null;
  if (slashIdx > 0 && !/\s/.test(before[slashIdx - 1] ?? '')) return null;
  const query = before.slice(slashIdx + 1);
  if (/\s/.test(query) || query.length > 24) return null;
  return {
    blockId,
    slashStartUtf16: slashIdx,
    slashEndUtf16: caretUtf16,
    query,
  };
}

/**
 * Primary interactive React Native editor surface (`Tier 1` default + opt-in `layout-index`).
 */
export const EditorSurface = memo(function EditorSurface(props: EditorSurfaceProps) {
  const {
    editor,
    theme = lightTheme,
    readOnly: readOnlyProp,
    showDocumentTitle = false,
    renderers,
    inlineRenderers,
    toolbarItems,
    slashCommands,
    blockActions,
    keymap,
    virtualization = 'tier1',
    onLinkPress,
    onBlockRenderError,
  } = props;

  const internal = useMemo(() => getInternalEditorAccess(editor), [editor]);
  const store = internal.store;
  const rootIds = useRootIds(store);
  const toolbar = useToolbarState(store);
  const selection = useSelection(store);
  const composition = useComposition(store);
  const metadata = useDocumentMetadata(store);
  const registry = renderers ?? internal.blockRenderers;
  const defaultRegistry = useMemo(() => createDefaultRendererRegistry(), []);
  const inlineRegistry = inlineRenderers ?? internal.inlineRenderers;

  const [manualSlashOpen, setManualSlashOpen] = useState(false);
  const [dismissedSlashKey, setDismissedSlashKey] = useState<string | null>(null);
  const [actionsBlockId, setActionsBlockId] = useState<BlockIdString | null>(null);
  const [scrollOffset, setScrollOffset] = useState(0);
  const [viewportHeight, setViewportHeight] = useState(640);
  const scrollRef = useRef<{ scrollTo?: (opts: { y: number; animated: boolean }) => void } | null>(null);
  const layoutIndexRef = useRef<LayoutIndex>(new LayoutIndex(44));
  const readOnly = readOnlyProp === true || toolbar.mode === 'readOnly';

  const rootNumberedRuns = useMemo(
    () => computeNumberedRunIndices(store, rootIds),
    [store, rootIds],
  );

  const liveSlash = useMemo<ActiveSlashTrigger | null>(() => {
    if (readOnly || selection.kind !== 'collapsed') return null;
    const blk = store.getBlock(selection.blockId);
    if (!blk || blk.blockType === 'core.code') return null;
    return detectSlashTrigger(blk.id, blk.plainText, selection.offsetUtf16);
  }, [readOnly, selection, store]);

  const slashKey = liveSlash ? `${liveSlash.blockId}:${liveSlash.slashStartUtf16}` : null;
  const isLiveSlashOpen = liveSlash !== null && slashKey !== dismissedSlashKey;
  const slashVisible = manualSlashOpen || isLiveSlashOpen;
  const slashQuery = isLiveSlashOpen && liveSlash ? liveSlash.query : '';

  useEffect(() => {
    editor.setAccessibilityAnnouncer((msg) => AccessibilityInfo.announceForAccessibility(msg));
    return () => editor.setAccessibilityAnnouncer(undefined);
  }, [editor]);

  useEffect(() => {
    if (!keymap) {
      internal.adapter.setKeymapResolver(internal.extensionKeymap);
      return;
    }
    const surfaceResolver = new KeymapResolver({
      userOverrides: keymap,
    });
    internal.adapter.setKeymapResolver(surfaceResolver);
    return () => internal.adapter.setKeymapResolver(internal.extensionKeymap);
  }, [internal, keymap]);

  const dispatchCommand = useCallback(
    (cmd: CommandInput) => {
      editor.dispatchCommand(cmd);
    },
    [editor],
  );

  const handleSelectSlashItem = useCallback(
    (item: SlashCommandItem) => {
      if (isLiveSlashOpen && liveSlash && item.targetBlockType) {
        editor.dispatchCommand({
          type: 'ExecuteSlashCommand',
          blockId: liveSlash.blockId,
          slashStartUtf16: liveSlash.slashStartUtf16,
          slashEndUtf16: liveSlash.slashEndUtf16,
          blockType: item.targetBlockType,
          ...(item.targetProperties ? { properties: { ...item.targetProperties } } : {}),
        });
      } else {
        editor.dispatchCommand(item.command);
      }
      setManualSlashOpen(false);
      setDismissedSlashKey(null);
    },
    [editor, isLiveSlashOpen, liveSlash],
  );

  const handleCloseSlash = useCallback(() => {
    setManualSlashOpen(false);
    if (slashKey) setDismissedSlashKey(slashKey);
  }, [slashKey]);

  const handleLayoutBlock = useCallback(
    (id: string, height: number) => {
      if (virtualization !== 'layout-index') return;
      const anchorId = layoutIndexRef.current.findTopVisibleAnchor(scrollOffset);
      const { scrollOffsetDelta } = layoutIndexRef.current.applyMeasuredHeightWithAnchor(
        id,
        height,
        anchorId,
      );
      if (scrollOffsetDelta !== 0 && scrollRef.current?.scrollTo) {
        const nextY = Math.max(0, scrollOffset + scrollOffsetDelta);
        scrollRef.current.scrollTo({ y: nextY, animated: false });
      }
    },
    [virtualization, scrollOffset],
  );

  const windowed = useMemo(() => {
    if (virtualization !== 'layout-index') return null;
    layoutIndexRef.current.syncBlockOrder(rootIds);
    return layoutIndexRef.current.computeWindow({
      scrollOffset,
      viewportHeight,
      selection,
      composition,
    });
  }, [virtualization, rootIds, scrollOffset, viewportHeight, selection, composition]);

  const actionsTargetBlock = actionsBlockId ? store.getBlock(actionsBlockId) : undefined;
  const actionsConvertibleTargets = actionsTargetBlock
    ? editor.getConvertibleTargets(actionsTargetBlock.blockType)
    : undefined;

  const docTitle = typeof metadata.title === 'string' ? metadata.title : '';
  const headerElement = showDocumentTitle ? (
    <View style={{ marginBottom: theme.spacing.lg }}>
      {!readOnly ? (
        <TextInput
          value={docTitle}
          placeholder="Untitled"
          placeholderTextColor={theme.colors.textMuted}
          onChangeText={(next: string) =>
            editor.dispatchCommand({
              type: 'UpdateDocumentMetadata',
              patch: { title: next },
            })
          }
          style={{
            color: theme.colors.textPrimary,
            fontSize: 32,
            lineHeight: 40,
            fontWeight: '700',
            padding: 0,
          }}
        />
      ) : docTitle ? (
        <Text
          style={{
            color: theme.colors.textPrimary,
            fontSize: 32,
            lineHeight: 40,
            fontWeight: '700',
          }}
        >
          {docTitle}
        </Text>
      ) : null}
    </View>
  ) : null;

  return (
    <ThemeContext.Provider value={theme}>
      <KeyboardAvoidingView
        behavior={Platform.OS === 'ios' ? 'padding' : undefined}
        style={{ flex: 1, backgroundColor: theme.colors.background }}
      >
        <View
          style={{
            flex: 1,
            width: '100%',
            maxWidth: 760,
            alignSelf: 'center',
            paddingHorizontal: theme.spacing.lg,
            paddingTop: theme.spacing.md,
          }}
          onLayout={(ev: { nativeEvent: { layout: { height: number } } }) =>
            setViewportHeight(ev.nativeEvent.layout.height)
          }
        >
          {virtualization === 'layout-index' && windowed ? (
            <ScrollView
              ref={scrollRef}
              onScroll={(ev: { nativeEvent: { contentOffset: { y: number } } }) =>
                setScrollOffset(ev.nativeEvent.contentOffset.y)
              }
              scrollEventThrottle={16}
            >
              {headerElement}
              {windowed.topSpacerHeight > 0 ? <View style={{ height: windowed.topSpacerHeight }} /> : null}
              {windowed.renderedBlockIds.map((id: BlockIdString, idx: number) => (
                <BlockNodeView
                  key={id}
                  blockId={id}
                  internal={internal}
                  editor={editor}
                  registry={registry}
                  defaultRegistry={defaultRegistry}
                  inlineRenderers={inlineRegistry}
                  theme={theme}
                  readOnly={readOnly}
                  depth={0}
                  siblingIndex={idx}
                  numberedRunIndex={rootNumberedRuns.get(id)}
                  onOpenActionsMenu={readOnly ? undefined : setActionsBlockId}
                  onLinkPress={onLinkPress}
                  onBlockRenderError={onBlockRenderError}
                  onBlockLayout={(bid: string, h: number) => handleLayoutBlock(bid, h)}
                />
              ))}
              {windowed.bottomSpacerHeight > 0 ? <View style={{ height: windowed.bottomSpacerHeight }} /> : null}
            </ScrollView>
          ) : (
            <FlatList
              ListHeaderComponent={headerElement}
              data={rootIds}
              keyExtractor={(id: BlockIdString) => id}
              removeClippedSubviews={false}
              keyboardShouldPersistTaps="handled"
              renderItem={({ item, index }: { item: BlockIdString; index: number }) => (
                <BlockNodeView
                  key={item}
                  blockId={item}
                  internal={internal}
                  editor={editor}
                  registry={registry}
                  defaultRegistry={defaultRegistry}
                  inlineRenderers={inlineRegistry}
                  theme={theme}
                  readOnly={readOnly}
                  depth={0}
                  siblingIndex={index}
                  numberedRunIndex={rootNumberedRuns.get(item)}
                  onOpenActionsMenu={readOnly ? undefined : setActionsBlockId}
                  onLinkPress={onLinkPress}
                  onBlockRenderError={onBlockRenderError}
                />
              )}
            />
          )}
        </View>

        <SlashCommandMenu
          visible={slashVisible}
          query={slashQuery}
          customItems={slashCommands}
          onSelect={dispatchCommand}
          onSelectItem={handleSelectSlashItem}
          onClose={handleCloseSlash}
        />
        <BlockActionsMenu
          blockId={actionsBlockId}
          convertibleTargets={actionsConvertibleTargets}
          customActions={blockActions}
          onDispatch={dispatchCommand}
          onClose={() => setActionsBlockId(null)}
        />
        <FormattingToolbar
          store={store}
          dispatchCommand={dispatchCommand}
          customItems={toolbarItems}
          onOpenSlashMenu={() => setManualSlashOpen((v) => !v)}
        />
      </KeyboardAvoidingView>
    </ThemeContext.Provider>
  );
});
