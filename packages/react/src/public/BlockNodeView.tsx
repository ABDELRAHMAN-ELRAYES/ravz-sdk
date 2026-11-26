import { memo, useCallback, useLayoutEffect, useMemo, useRef } from 'react';
import { useIsBlockHovered } from '../hooks';
import { computeWritingDirection } from '../adapter/SelectionCoordinator';
import { BlockErrorBoundary } from '../render/BlockErrorBoundary';
import type {
  BlockRendererRegistry,
  CustomBlockRendererActions,
  InlineRendererRegistry,
} from '../render/BlockRendererRegistry';
import type { EditorStore } from '../store/EditorStore';
import type { InteractionStore } from '../store/InteractionStore';
import { useBlock, useBlockSelection, useChildIds } from '../store/hooks';
import type { EditorTheme } from '../theme/tokens';
import type { BlockIdString, CommandInput, PropertyValueJson } from '../types/wire';
import { startBlockHandlePointerSession } from '../ui/DragDropController';
import type { RavzEditor } from './createEditor';
import type { InternalEditorAccess } from './internalAccess';
import type { KeymapResolver } from './keymap';

import { computeNumberedRunIndices } from '../render/numberedRuns';
export { computeNumberedRunIndices } from '../render/numberedRuns';

export interface BlockNodeViewProps {
  readonly blockId: BlockIdString;
  readonly internal: InternalEditorAccess;
  readonly editor: RavzEditor;
  readonly registry: BlockRendererRegistry;
  readonly defaultRegistry: BlockRendererRegistry;
  readonly inlineRenderers: InlineRendererRegistry;
  readonly keymapResolver: KeymapResolver;
  readonly surfaceElRef: { readonly current: HTMLDivElement | null };
  readonly scrollElRef: { readonly current: HTMLDivElement | null };
  readonly theme: EditorTheme;
  readonly readOnly: boolean;
  readonly depth: number;
  readonly siblingIndex: number;
  readonly numberedRunIndex?: number | undefined;
  readonly onLinkPress?: ((href: string) => void) | undefined;
  readonly onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
  readonly onNavigateAdjacentBlock?: ((blockId: string, direction: 'prev' | 'next') => boolean) | undefined;
  readonly onBlockMeasured?: ((blockId: string, height: number) => void) | undefined;
}

const BlockChildrenList = memo(function BlockChildrenList(props: {
  parentId: BlockIdString;
  depth: number;
  internal: InternalEditorAccess;
  editor: RavzEditor;
  registry: BlockRendererRegistry;
  defaultRegistry: BlockRendererRegistry;
  inlineRenderers: InlineRendererRegistry;
  keymapResolver: KeymapResolver;
  surfaceElRef: { readonly current: HTMLDivElement | null };
  scrollElRef: { readonly current: HTMLDivElement | null };
  theme: EditorTheme;
  readOnly: boolean;
  onLinkPress?: ((href: string) => void) | undefined;
  onBlockRenderError?: ((blockId: string, error: Error) => void) | undefined;
  onNavigateAdjacentBlock?: ((blockId: string, direction: 'prev' | 'next') => boolean) | undefined;
}) {
  const childIds = useChildIds(props.internal.store, props.parentId);
  const numberedRuns = useMemo(
    () => computeNumberedRunIndices(props.internal.store, childIds),
    [props.internal.store, childIds],
  );
  if (childIds.length === 0) return null;
  return (
    <div style={{ paddingInlineStart: 24, marginTop: 2 }}>
      {childIds.map((cid, idx) => (
        <BlockNodeView
          key={cid}
          blockId={cid}
          internal={props.internal}
          editor={props.editor}
          registry={props.registry}
          defaultRegistry={props.defaultRegistry}
          inlineRenderers={props.inlineRenderers}
          keymapResolver={props.keymapResolver}
          surfaceElRef={props.surfaceElRef}
          scrollElRef={props.scrollElRef}
          theme={props.theme}
          readOnly={props.readOnly}
          depth={props.depth}
          siblingIndex={idx}
          numberedRunIndex={numberedRuns.get(cid)}
          onLinkPress={props.onLinkPress}
          onBlockRenderError={props.onBlockRenderError}
          onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
        />
      ))}
    </div>
  );
});

export const BlockNodeView = memo(function BlockNodeView(props: BlockNodeViewProps) {
  const store: EditorStore = props.internal.store;
  const interactions: InteractionStore = props.internal.interactions;
  const block = useBlock(store, props.blockId);
  const blockSel = useBlockSelection(store, props.blockId);
  const isHovered = useIsBlockHovered(interactions, props.blockId);
  const rowRef = useRef<HTMLDivElement | null>(null);

  useLayoutEffect(() => {
    const el = rowRef.current;
    if (!el || !props.onBlockMeasured) return;
    const h = el.offsetHeight;
    if (h > 0) props.onBlockMeasured(props.blockId, h);
  }, [block, props.blockId, props.onBlockMeasured]);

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
        keymapResolver={props.keymapResolver}
        surfaceElRef={props.surfaceElRef}
        scrollElRef={props.scrollElRef}
        theme={props.theme}
        readOnly={props.readOnly}
        onLinkPress={props.onLinkPress}
        onBlockRenderError={props.onBlockRenderError}
        onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
      />
    ),
    [
      props.defaultRegistry,
      props.editor,
      props.inlineRenderers,
      props.internal,
      props.keymapResolver,
      props.onBlockRenderError,
      props.onLinkPress,
      props.onNavigateAdjacentBlock,
      props.readOnly,
      props.registry,
      props.scrollElRef,
      props.surfaceElRef,
      props.theme,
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
    [block, dispatchCommand, props.editor],
  );

  if (!block) return null;

  const CustomRenderer = props.registry.resolveCustom(block.blockType);
  const Renderer = CustomRenderer
    ? null
    : props.registry.resolve(block.blockType) ?? props.defaultRegistry.resolve(block.blockType);
  if (!CustomRenderer && !Renderer) return null;

  const isBlockSelected = blockSel.selected && blockSel.localRangeUtf16 === null;
  const dir = computeWritingDirection(block.plainText);
  const isRtl = dir === 'rtl';
  const showHandles = !props.readOnly && (isHovered || isBlockSelected);

  return (
    <div
      ref={rowRef}
      data-ravz-block-row={block.id}
      data-ravz-block-index={props.depth === 0 ? props.siblingIndex : undefined}
      data-ravz-selected={isBlockSelected ? 'true' : undefined}
      onMouseEnter={() => interactions.setHoveredBlockId(block.id)}
      style={{
        position: 'relative',
        paddingBlock: 3,
        paddingInline: 4,
        borderRadius: props.theme.radii.sm,
        backgroundColor: isBlockSelected ? props.theme.colors.selectionFill : 'transparent',
        transition: 'background-color 90ms ease',
      }}
    >
      {!props.readOnly ? (
        <div
          aria-hidden={!showHandles}
          style={{
            position: 'absolute',
            top: 3,
            ...(isRtl ? { right: -48 } : { left: -48 }),
            width: 44,
            height: 24,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'flex-end',
            gap: 2,
            opacity: showHandles ? 1 : 0,
            pointerEvents: 'auto',
            transition: 'opacity 100ms ease',
            userSelect: 'none',
          }}
        >
          <button
            type="button"
            title="Click to add below · Shift+Click to add above"
            aria-label="Add block below"
            data-ravz-add-handle={block.id}
            onMouseDown={(ev) => ev.preventDefault()}
            onClick={(ev) => {
              ev.stopPropagation();
              if (ev.shiftKey) {
                props.editor.dispatchCommand({
                  type: 'InsertBlockBefore',
                  targetBlockId: block.id,
                  blockType: 'core.paragraph',
                });
              } else {
                props.editor.dispatchCommand({
                  type: 'InsertBlockAfter',
                  targetBlockId: block.id,
                  blockType: 'core.paragraph',
                });
              }
            }}
            style={{
              width: 20,
              height: 22,
              border: 'none',
              borderRadius: 4,
              background: 'transparent',
              color: props.theme.colors.textMuted,
              fontSize: 16,
              lineHeight: 1,
              cursor: 'pointer',
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              padding: 0,
            }}
          >
            +
          </button>
          <button
            type="button"
            title="Drag to move · Click to open menu · Shift+Click to select range"
            aria-label="Drag or open block actions"
            data-ravz-drag-handle={block.id}
            onPointerDown={(ev) => {
              ev.preventDefault();
              ev.stopPropagation();
              const surfaceEl = props.surfaceElRef.current;
              if (!surfaceEl) return;
              startBlockHandlePointerSession({
                startEvent: {
                  clientX: ev.clientX,
                  clientY: ev.clientY,
                  shiftKey: ev.shiftKey,
                  metaKey: ev.metaKey,
                  ctrlKey: ev.ctrlKey,
                  currentTarget: ev.currentTarget,
                },
                blockId: block.id,
                surfaceEl,
                scrollContainerEl: props.scrollElRef.current,
                editor: props.editor,
                store,
                interactions,
              });
            }}
            style={{
              width: 18,
              height: 22,
              border: 'none',
              borderRadius: 4,
              background: 'transparent',
              color: props.theme.colors.textMuted,
              fontSize: 13,
              letterSpacing: '-1px',
              lineHeight: 1,
              cursor: 'grab',
              display: 'inline-flex',
              alignItems: 'center',
              justifyContent: 'center',
              padding: 0,
            }}
          >
            ⋮⋮
          </button>
        </div>
      ) : null}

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
            editor={props.editor}
            clipboard={props.internal.clipboard}
            interactions={interactions}
            keymapResolver={props.keymapResolver}
            inlineRenderers={props.inlineRenderers}
            readOnly={props.readOnly}
            isFocusBlock={blockSel.isFocusBlock}
            depth={props.depth}
            siblingIndex={props.siblingIndex}
            numberedRunIndex={props.numberedRunIndex}
            dispatchCommand={dispatchCommand}
            renderChildren={renderChildren}
            onLinkPress={props.onLinkPress}
            onNavigateAdjacentBlock={props.onNavigateAdjacentBlock}
          />
        ) : null}
      </BlockErrorBoundary>
    </div>
  );
});
