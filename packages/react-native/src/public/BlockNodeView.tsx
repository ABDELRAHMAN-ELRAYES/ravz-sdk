import { memo, useCallback, useMemo } from 'react';
import { Pressable, Text, View } from 'react-native';
import { BlockErrorBoundary } from '../render/BlockErrorBoundary';
import type {
  BlockRendererRegistry,
  CustomBlockRendererActions,
  InlineRendererRegistry,
} from '../render/BlockRendererRegistry';
import type { EditorStore } from '../store/EditorStore';
import { useBlock, useBlockSelection, useChildIds } from '../store/hooks';
import type { EditorTheme } from '../theme/tokens';
import type { BlockIdString, CommandInput, PropertyValueJson } from '../types/wire';
import type { RavzEditor } from './createEditor';
import type { InternalEditorAccess } from './internalAccess';

export function computeNumberedRunIndices(
  store: EditorStore,
  ids: readonly BlockIdString[],
): Map<BlockIdString, number> {
  const map = new Map<BlockIdString, number>();
  let runCounter = 0;
  for (const id of ids) {
    const blk = store.getBlock(id);
    if (blk?.blockType === 'core.numbered_list_item') {
      if (runCounter === 0) {
        const startProp = blk.properties.start;
        runCounter = typeof startProp === 'number' && startProp >= 1 ? Math.floor(startProp) : 1;
      } else {
        runCounter += 1;
      }
      map.set(id, runCounter);
    } else {
      runCounter = 0;
    }
  }
  return map;
}

export interface BlockNodeViewProps {
  readonly blockId: BlockIdString;
  readonly internal: InternalEditorAccess;
  readonly editor: RavzEditor;
  readonly registry: BlockRendererRegistry;
  readonly defaultRegistry: BlockRendererRegistry;
  readonly inlineRenderers: InlineRendererRegistry;
  readonly theme: EditorTheme;
  readonly readOnly: boolean;
  readonly depth: number;
  readonly siblingIndex: number;
  readonly numberedRunIndex?: number | undefined;
  readonly onOpenActionsMenu?: ((blockId: BlockIdString) => void) | undefined;
  readonly onLinkPress?: ((href: string) => void) | undefined;
  readonly onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
  readonly onBlockLayout?:
    | ((id: string, height: number, x: number, y: number, width: number) => void)
    | undefined;
}

const BlockChildrenList = memo(function BlockChildrenList(props: {
  parentId: BlockIdString;
  depth: number;
  internal: InternalEditorAccess;
  editor: RavzEditor;
  registry: BlockRendererRegistry;
  defaultRegistry: BlockRendererRegistry;
  inlineRenderers: InlineRendererRegistry;
  theme: EditorTheme;
  readOnly: boolean;
  onOpenActionsMenu?: ((blockId: BlockIdString) => void) | undefined;
  onLinkPress?: ((href: string) => void) | undefined;
  onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
}) {
  const childIds = useChildIds(props.internal.store, props.parentId);
  const runMap = useMemo(
    () => computeNumberedRunIndices(props.internal.store, childIds),
    [props.internal.store, childIds],
  );
  if (childIds.length === 0) return null;
  return (
    <View style={{ paddingLeft: props.theme.spacing.indentStep, marginTop: props.theme.spacing.xs }}>
      {childIds.map((cid, idx) => (
        <BlockNodeView
          key={cid}
          blockId={cid}
          internal={props.internal}
          editor={props.editor}
          registry={props.registry}
          defaultRegistry={props.defaultRegistry}
          inlineRenderers={props.inlineRenderers}
          theme={props.theme}
          readOnly={props.readOnly}
          depth={props.depth}
          siblingIndex={idx}
          numberedRunIndex={runMap.get(cid)}
          onOpenActionsMenu={props.onOpenActionsMenu}
          onLinkPress={props.onLinkPress}
          onBlockRenderError={props.onBlockRenderError}
        />
      ))}
    </View>
  );
});

export const BlockNodeView = memo(function BlockNodeView(props: BlockNodeViewProps) {
  const store: EditorStore = props.internal.store;
  const block = useBlock(store, props.blockId);
  const blockSel = useBlockSelection(store, props.blockId);

  const dispatchCommand = useCallback(
    (cmd: CommandInput) => {
      props.editor.dispatchCommand(cmd);
    },
    [props.editor],
  );

  const renderChildren = useCallback(
    (parentId: BlockIdString, nextDepth: number) => (
      <BlockChildrenList
        parentId={parentId}
        depth={nextDepth}
        internal={props.internal}
        editor={props.editor}
        registry={props.registry}
        defaultRegistry={props.defaultRegistry}
        inlineRenderers={props.inlineRenderers}
        theme={props.theme}
        readOnly={props.readOnly}
        onOpenActionsMenu={props.onOpenActionsMenu}
        onLinkPress={props.onLinkPress}
        onBlockRenderError={props.onBlockRenderError}
      />
    ),
    [
      props.internal,
      props.editor,
      props.registry,
      props.defaultRegistry,
      props.inlineRenderers,
      props.theme,
      props.readOnly,
      props.onOpenActionsMenu,
      props.onLinkPress,
      props.onBlockRenderError,
    ],
  );

  const customActions = useMemo<CustomBlockRendererActions>(
    () => ({
      dispatchCommand,
      updateProperties(patch: Record<string, PropertyValueJson>) {
        if (!block) return;
        props.editor.dispatchCommand({
          type: 'UpdateBlockProperties',
          blockId: block.id,
          patch,
        });
      },
      selectBlock() {
        if (!block) return;
        props.editor.setSelection({ kind: 'block', blockIds: [block.id] });
      },
      duplicateBlock() {
        if (!block) return;
        props.editor.dispatchCommand({ type: 'DuplicateBlocks', blockIds: [block.id] });
      },
      deleteBlock() {
        if (!block) return;
        props.editor.dispatchCommand({ type: 'DeleteBlocks', blockIds: [block.id] });
      },
      insertBlockAfter(blockType: string, properties?: Record<string, PropertyValueJson>) {
        if (!block) return;
        props.editor.dispatchCommand({
          type: 'InsertBlockAfter',
          targetBlockId: block.id,
          blockType,
          ...(properties ? { properties } : {}),
        });
      },
      insertInlineNode(kind: string, attrs?: Record<string, boolean | number | string>) {
        props.editor.dispatchCommand(
          attrs ? { type: 'InsertInlineNode', kind, attrs } : { type: 'InsertInlineNode', kind },
        );
      },
    }),
    [dispatchCommand, block, props.editor],
  );

  if (!block) return null;
  const CustomRenderer = props.registry.resolveCustom(block.blockType);
  const Renderer = CustomRenderer
    ? null
    : props.registry.resolve(block.blockType) ?? props.defaultRegistry.resolve(block.blockType);
  if (!CustomRenderer && !Renderer) return null;

  const isBlockLevelSelected = blockSel.selected && blockSel.localRangeUtf16 === null;

  return (
    <View
      onLayout={(ev: { nativeEvent: { layout: { x: number; y: number; width: number; height: number } } }) => {
        const l = ev.nativeEvent.layout;
        props.internal.geometry.recordLayout(block.id, l);
        props.onBlockLayout?.(block.id, l.height, l.x, l.y, l.width);
      }}
      style={{
        marginBottom: props.theme.spacing.blockGap,
        borderRadius: props.theme.radii.sm,
        backgroundColor: isBlockLevelSelected ? props.theme.colors.selectionFill : 'transparent',
        flexDirection: 'row',
        alignItems: 'flex-start',
      }}
    >
      {!props.readOnly && props.onOpenActionsMenu ? (
        <Pressable
          accessibilityRole="button"
          accessibilityLabel="Block actions"
          onPress={() => props.onOpenActionsMenu?.(block.id)}
          style={{
            width: 22,
            paddingTop: 2,
            alignItems: 'center',
            opacity: blockSel.selected ? 0.85 : 0.3,
          }}
        >
          <Text style={{ color: props.theme.colors.textMuted, fontSize: 13 }}>⋮⋮</Text>
        </Pressable>
      ) : null}
      <View style={{ flex: 1 }}>
        <BlockErrorBoundary
          blockId={block.id}
          blockType={block.blockType}
          onError={props.onBlockRenderError}
        >
          {CustomRenderer ? (
            <CustomRenderer
              block={block}
              selected={blockSel.selected}
              readOnly={props.readOnly}
              depth={props.depth}
              siblingIndex={props.siblingIndex}
              theme={props.theme}
              actions={customActions}
              renderChildren={renderChildren}
              onLinkPress={props.onLinkPress}
            />
          ) : Renderer ? (
            <Renderer
              block={block}
              store={store}
              adapter={props.readOnly ? null : props.internal.adapter}
              inlineRenderers={props.inlineRenderers}
              readOnly={props.readOnly}
              depth={props.depth}
              siblingIndex={props.siblingIndex}
              numberedRunIndex={props.numberedRunIndex}
              dispatchCommand={dispatchCommand}
              renderChildren={renderChildren}
              onLinkPress={props.onLinkPress}
            />
          ) : null}
        </BlockErrorBoundary>
      </View>
    </View>
  );
});
