"use client";

/**
 * Toolbar Renderer, Overflow Menu, Block-Type Dropdown, and Engine-Backed `DefaultToolbar`
 * (`@ravz/react-kit/src/toolbar/toolbar-ui.ts`, §9, §10.2, §10.3, ADR-K04, ADR-K05).
 */

import {
  Component,
  createElement,
  memo,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ErrorInfo,
  type ReactElement,
  type ReactNode,
} from 'react';
import type { IconName } from '@ravz/icons';
import {
  commands,
  MenuContent,
  MenuItem,
  Toolbar,
  ToolbarCustomItem,
  ToolbarDropdown,
  ToolbarSeparator,
  useCapabilityDetails,
  useCommands,
  useEffectiveShortcuts,
  useSchemaFeatures,
  useSelection,
  useUiItems,
  type CapabilityDetails,
  type EditorMode,
  type PlatformShortcutHint,
  type SchemaFeatures,
} from '@ravz/react';
import { KitButton, KitDropdown, KitToggle, type KitDropdownOption } from '../controls/controls';
import { ExtensionIcon, KitIcon } from '../icons/icons';
import type { KitMessages } from '../i18n/messages';
import type { PartClassNames } from '../styles/parts';
import { useKitTheme } from '../theme/theme';
import type { CustomItemContext, SizeClass, ToolbarConfig, ToolbarVariant } from './config';
import type { BuiltInItemId } from './items';
import {
  resolveToolbar,
  type ResolvedToolbar,
  type ResolvedToolbarControlItem,
} from './resolve';

interface CustomItemBoundaryProps {
  readonly itemId: string;
  readonly fallbackLabel: string;
  readonly onError?: ((itemId: string, err: unknown) => void) | undefined;
  readonly children?: ReactNode | undefined;
}

interface CustomItemBoundaryState {
  readonly failed: boolean;
}

class CustomItemBoundary extends Component<CustomItemBoundaryProps, CustomItemBoundaryState> {
  constructor(props: CustomItemBoundaryProps) {
    super(props);
    this.state = { failed: false };
  }
  static getDerivedStateFromError(): CustomItemBoundaryState {
    return { failed: true };
  }
  componentDidCatch(error: unknown, _info: ErrorInfo): void {
    this.props.onError?.(this.props.itemId, error);
  }
  render(): ReactNode {
    if (this.state.failed) {
      return createElement('span', { role: 'note', 'data-ravz-part': 'error' }, this.props.fallbackLabel);
    }
    return this.props.children ?? null;
  }
}

export function getActiveBlockTypeLabel(
  caps: CapabilityDetails,
  messages: KitMessages,
): { readonly label: string; readonly icon: IconName } {
  switch (caps.activeBlockType) {
    case 'core.heading':
      if (caps.headingLevel === 1) return { label: messages['block.heading1'], icon: 'heading-1' };
      if (caps.headingLevel === 2) return { label: messages['block.heading2'], icon: 'heading-2' };
      return { label: messages['block.heading3'], icon: 'heading-3' };
    case 'core.bullet_list_item':
      return { label: messages['block.bulletedList'], icon: 'bulleted-list' };
    case 'core.numbered_list_item':
      return { label: messages['block.numberedList'], icon: 'numbered-list' };
    case 'core.todo_item':
      return { label: messages['block.todoList'], icon: 'todo-list' };
    case 'core.toggle':
      return { label: messages['block.toggle'], icon: 'toggle' };
    case 'core.quote':
      return { label: messages['block.quote'], icon: 'quote' };
    case 'core.callout':
      return { label: messages['block.callout'], icon: 'callout' };
    case 'core.code':
      return { label: messages['block.codeBlock'], icon: 'code-block' };
    default:
      return { label: messages['block.paragraph'], icon: 'text' };
  }
}

export function buildBlockTypeOptions(
  schema: SchemaFeatures,
  caps: CapabilityDetails,
  messages: KitMessages,
  onChangeBlockType: (blockType: string, props?: Record<string, unknown>) => void,
): KitDropdownOption[] {
  const disabled = caps.readOnly || !caps.activeBlockId;
  const reason = caps.readOnly ? messages['refusal.CMD-READ-ONLY'] : messages['refusal.SEL-INVALID-BLOCK'];
  const opts: KitDropdownOption[] = [];

  const pushIf = (
    kind: string,
    id: string,
    label: string,
    icon: IconName,
    active: boolean,
    props?: Record<string, unknown>,
  ): void => {
    if (!schema.blockKinds.includes(kind)) return;
    opts.push({
      id,
      label,
      icon,
      active,
      disabled,
      disabledReason: disabled ? reason : null,
      onSelect: () => onChangeBlockType(kind, props),
    });
  };

  pushIf('core.paragraph', 'paragraph', messages['block.paragraph'], 'text', caps.activeBlockType === 'core.paragraph');
  if (schema.blockKinds.includes('core.heading')) {
    for (const lvl of schema.headingLevels) {
      const key = lvl === 1 ? 'block.heading1' : lvl === 2 ? 'block.heading2' : 'block.heading3';
      const icon: IconName = lvl === 1 ? 'heading-1' : lvl === 2 ? 'heading-2' : 'heading-3';
      opts.push({
        id: `heading-${lvl}`,
        label: messages[key],
        icon,
        active: caps.activeBlockType === 'core.heading' && caps.headingLevel === lvl,
        disabled,
        disabledReason: disabled ? reason : null,
        onSelect: () => onChangeBlockType('core.heading', { level: lvl }),
      });
    }
  }
  pushIf('core.bullet_list_item', 'bulleted-list', messages['block.bulletedList'], 'bulleted-list', caps.activeBlockType === 'core.bullet_list_item');
  pushIf('core.numbered_list_item', 'numbered-list', messages['block.numberedList'], 'numbered-list', caps.activeBlockType === 'core.numbered_list_item');
  pushIf('core.todo_item', 'todo-list', messages['block.todoList'], 'todo-list', caps.activeBlockType === 'core.todo_item');
  pushIf('core.toggle', 'toggle', messages['block.toggle'], 'toggle', caps.activeBlockType === 'core.toggle');
  pushIf('core.quote', 'quote', messages['block.quote'], 'quote', caps.activeBlockType === 'core.quote');
  pushIf('core.callout', 'callout', messages['block.callout'], 'callout', caps.activeBlockType === 'core.callout');
  pushIf('core.code', 'code-block', messages['block.codeBlock'], 'code-block', caps.activeBlockType === 'core.code');
  return opts;
}

/** @public */
export interface KitToolbarProps {
  readonly resolved: ResolvedToolbar;
  readonly variant?: ToolbarVariant | undefined;
  readonly capabilities: CapabilityDetails;
  readonly schemaFeatures: SchemaFeatures;
  readonly customContext: CustomItemContext;
  readonly onBuiltInAction: (id: BuiltInItemId) => void;
  readonly onChangeBlockType: (blockType: string, props?: Record<string, unknown>) => void;
  readonly onExtensionAction: (commandId: string) => void;
  readonly onCustomError?: ((itemId: string, err: unknown) => void) | undefined;
  readonly primaryEditorToolbar?: boolean | undefined;
  readonly ariaLabel?: string | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/**
 * Pure presentation renderer for a `ResolvedToolbar` (`§9.4`, `§11.7`).
 * Memoized so typing without capability changes never re-renders controls (`§15.2`).
 * @public
 */
export const KitToolbar = memo(function KitToolbarInner(props: KitToolbarProps): ReactElement | null {
  const {
    resolved,
    capabilities,
    schemaFeatures,
    customContext,
    onBuiltInAction,
    onChangeBlockType,
    onExtensionAction,
    onCustomError,
    primaryEditorToolbar = true,
    ariaLabel,
    classNames,
    portalContainer,
  } = props;
  const themeCtx = useKitTheme();
  const effectivePortal = portalContainer ?? themeCtx.portalContainer;

  if (resolved.visible.length === 0 && resolved.overflow.length === 0) {
    return null;
  }

  const blockTypeCurrent = getActiveBlockTypeLabel(capabilities, themeCtx.messages);
  const blockTypeOptions = buildBlockTypeOptions(
    schemaFeatures,
    capabilities,
    themeCtx.messages,
    onChangeBlockType,
  );

  const renderControl = (ctrl: ResolvedToolbarControlItem): ReactElement => {
    if (ctrl.source === 'custom-render' && ctrl.customRender) {
      return createElement(
        ToolbarCustomItem,
        { key: ctrl.id },
        createElement(
          CustomItemBoundary,
          {
            itemId: ctrl.id,
            fallbackLabel: themeCtx.messages['editor.surfaceFallback'],
            onError: onCustomError,
          },
          ctrl.customRender.render(customContext),
        ),
      );
    }

    if (ctrl.builtInId === 'block-type') {
      return createElement(KitDropdown, {
        key: ctrl.id,
        label: ctrl.label,
        currentLabel: blockTypeCurrent.label,
        icon: blockTypeCurrent.icon,
        disabled: ctrl.disabled,
        disabledReason: ctrl.disabledReason,
        options: blockTypeOptions,
        portalContainer: effectivePortal,
        className: classNames?.['toolbar-button'],
        menuClassName: classNames?.menu,
      });
    }

    const triggerAction = (): void => {
      if (ctrl.source === 'builtin' && ctrl.builtInId) {
        onBuiltInAction(ctrl.builtInId);
      } else if (ctrl.source === 'custom-button' && ctrl.customButton) {
        try {
          ctrl.customButton.onSelect(customContext);
        } catch (err) {
          onCustomError?.(ctrl.id, err);
        }
      } else if (ctrl.source === 'extension' && ctrl.extensionCommandId) {
        onExtensionAction(ctrl.extensionCommandId);
      }
    };

    const customIconNode =
      ctrl.source === 'extension'
        ? createElement(ExtensionIcon, { iconData: ctrl.extensionIconData, size: 16 })
        : typeof ctrl.icon === 'function'
          ? createElement(ctrl.icon, { size: 18 })
          : null;
    const builtInIconName = typeof ctrl.icon === 'string' ? ctrl.icon : undefined;

    if (ctrl.kind === 'toggle') {
      return createElement(
        KitToggle,
        {
          key: ctrl.id,
          label: ctrl.label,
          icon: builtInIconName,
          shortcutHint: ctrl.shortcutHint,
          activeState: ctrl.activeState,
          disabled: ctrl.disabled,
          disabledReason: ctrl.disabledReason,
          className: classNames?.['toolbar-button'],
          onToggle: triggerAction,
        },
        customIconNode,
      );
    }

    return createElement(
      KitButton,
      {
        key: ctrl.id,
        label: ctrl.label,
        icon: builtInIconName,
        shortcutHint: ctrl.shortcutHint,
        disabled: ctrl.disabled,
        disabledReason: ctrl.disabledReason,
        className: classNames?.['toolbar-button'],
        onSelect: triggerAction,
      },
      customIconNode,
    );
  };

  const overflowNode =
    resolved.overflow.length > 0
      ? createElement(
          ToolbarDropdown,
          {
            key: '__ravz_overflow__',
            triggerLabel: themeCtx.messages['toolbar.more'],
            triggerChildren: createElement(
              'span',
              { className: classNames?.['toolbar-overflow'], 'data-ravz-part': 'toolbar-overflow' },
              createElement(KitIcon, { name: 'more-horizontal', size: 18 }),
            ),
            contentProps: {
              className: classNames?.menu,
              portalContainer: effectivePortal,
              'data-ravz-part': 'menu',
            },
          },
          ...resolved.overflow.map((ovf) =>
            createElement(
              MenuItem,
              {
                key: ovf.id,
                disabled: ovf.disabled,
                'aria-label':
                  ovf.disabled && ovf.disabledReason
                    ? `${ovf.label}: ${ovf.disabledReason}`
                    : ovf.label,
                'data-ravz-part': 'menu-item',
                'data-active': ovf.activeState === 'on' ? 'true' : undefined,
                'data-disabled': ovf.disabled ? 'true' : undefined,
                onSelect: () => {
                  if (ovf.disabled) return;
                  if (ovf.source === 'builtin' && ovf.builtInId) onBuiltInAction(ovf.builtInId);
                  else if (ovf.source === 'custom-button' && ovf.customButton) {
                    try {
                      ovf.customButton.onSelect(customContext);
                    } catch (err) {
                      onCustomError?.(ovf.id, err);
                    }
                  } else if (ovf.source === 'extension' && ovf.extensionCommandId) {
                    onExtensionAction(ovf.extensionCommandId);
                  }
                },
              },
              createElement(
                'span',
                null,
                typeof ovf.icon === 'string'
                  ? createElement(KitIcon, { name: ovf.icon, size: 16 })
                  : null,
                ' ',
                ovf.label,
              ),
              ovf.shortcutHint ?? null,
            ),
          ),
        )
      : null;

  return createElement(
    Toolbar,
    {
      'aria-label': ariaLabel ?? themeCtx.messages['toolbar.label'],
      primaryEditorToolbar,
      className: classNames?.toolbar,
      'data-ravz-part': 'toolbar',
    'data-ravz-variant': props.variant ?? 'bar',
    },
    ...resolved.visible.map((entry) =>
      entry.type === 'separator'
        ? createElement(ToolbarSeparator, {
            key: entry.id,
            className: classNames?.['toolbar-separator'],
            'data-ravz-part': 'toolbar-separator',
          })
        : renderControl(entry),
    ),
    overflowNode,
  );
});

/** @public */
export interface DefaultToolbarProps {
  readonly config?: ToolbarConfig | undefined;
  readonly sizeClass?: SizeClass | undefined;
  readonly platform?: PlatformShortcutHint | undefined;
  readonly shortcuts?: Readonly<Record<string, string | null>> | undefined;
  readonly hasAssetAdapter?: boolean | undefined;
  readonly onOpenLinkPopover?: (() => void) | undefined;
  readonly onOpenImageDialog?: (() => void) | undefined;
  readonly onOpenTableDialog?: (() => void) | undefined;
  readonly onCallbackError?: ((itemId: string, err: unknown) => void) | undefined;
  readonly classNames?: PartClassNames | undefined;
  readonly portalContainer?: Element | DocumentFragment | null | undefined;
}

/**
 * Engine-backed default formatting toolbar composed strictly from public Layer 1 hooks (`§10.2`, `§11.7`).
 * @public
 */
export function DefaultToolbar(props: DefaultToolbarProps): ReactElement | null {
  const {
    config = 'default',
    sizeClass = 'wide',
    platform = 'unknown',
    shortcuts: shortcutOverrides,
    hasAssetAdapter = false,
    onOpenLinkPopover,
    onOpenImageDialog,
    onOpenTableDialog,
    onCallbackError,
    classNames,
    portalContainer,
  } = props;

  const themeCtx = useKitTheme();
  const capabilities = useCapabilityDetails();
  const schemaFeatures = useSchemaFeatures();
  const selection = useSelection();
  const { dispatch, executeExtensionCommand } = useCommands();
  const extensionItems = useUiItems();
  const shortcuts = useEffectiveShortcuts(platform, shortcutOverrides);

  const containerRef = useRef<HTMLDivElement | null>(null);
  const [measuredWidth, setMeasuredWidth] = useState<number | null>(null);
  const prevResolvedRef = useRef<ResolvedToolbar | null>(null);

  useEffect(() => {
    const el = containerRef.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    let rafId = 0;
    const ro = new ResizeObserver((entries) => {
      const width = entries[0]?.contentRect.width;
      if (typeof width !== 'number' || width <= 0) return;
      if (rafId) cancelAnimationFrame(rafId);
      rafId = requestAnimationFrame(() => {
        setMeasuredWidth((prev) => (prev !== null && Math.abs(prev - width) < 4 ? prev : Math.floor(width)));
      });
    });
    ro.observe(el);
    return () => {
      if (rafId) cancelAnimationFrame(rafId);
      ro.disconnect();
    };
  }, []);

  const mode: EditorMode = capabilities.readOnly ? 'readOnly' : 'editable';

  const customContext = useMemo<CustomItemContext>(() => {
    const ctx: CustomItemContext = {
      run: (req) => dispatch(req),
      canRun: (cmdName) => !(cmdName in capabilities.refusalReasons) && !capabilities.readOnly,
      capabilities,
      selection,
      mode,
    };
    return Object.freeze(ctx);
  }, [dispatch, capabilities, selection, mode]);

  const resolved = useMemo(() => {
    const next = resolveToolbar(
      config,
      {
        capabilities,
        schemaFeatures,
        mode,
        size: measuredWidth !== null ? { containerWidthPx: measuredWidth } : sizeClass,
        extensionItems,
        messages: themeCtx.messages,
        platform,
        shortcuts,
        hasAssetAdapter,
        customContext,
        onCallbackError,
      },
      prevResolvedRef.current,
    );
    prevResolvedRef.current = next;
    return next;
  }, [
    config,
    capabilities,
    schemaFeatures,
    mode,
    measuredWidth,
    sizeClass,
    extensionItems,
    themeCtx.messages,
    platform,
    shortcuts,
    hasAssetAdapter,
    customContext,
    onCallbackError,
  ]);

  const handleChangeBlockType = useCallback(
    (blockType: string, properties?: Record<string, unknown>) => {
      if (!capabilities.activeBlockId) return;
      dispatch(commands.changeBlockType(capabilities.activeBlockId, blockType, properties));
    },
    [capabilities.activeBlockId, dispatch],
  );

  const handleBuiltInAction = useCallback(
    (id: BuiltInItemId) => {
      const bid = capabilities.activeBlockId;
      switch (id) {
        case 'undo':
          dispatch(commands.undo());
          break;
        case 'redo':
          dispatch(commands.redo());
          break;
        case 'bold':
        case 'italic':
        case 'underline':
        case 'strikethrough':
        case 'code':
          dispatch(commands.toggleMark(id));
          break;
        case 'clear-formatting':
          for (const m of ['bold', 'italic', 'underline', 'strikethrough', 'code'] as const) {
            if (capabilities.activeMarks.includes(m) || capabilities.partialMarks.includes(m)) {
              dispatch(commands.removeMark(m));
            }
          }
          break;
        case 'link':
          onOpenLinkPopover?.();
          break;
        case 'bulleted-list':
          if (bid) {
            dispatch(
              commands.changeBlockType(
                bid,
                capabilities.activeBlockType === 'core.bullet_list_item'
                  ? 'core.paragraph'
                  : 'core.bullet_list_item',
              ),
            );
          }
          break;
        case 'numbered-list':
          if (bid) {
            dispatch(
              commands.changeBlockType(
                bid,
                capabilities.activeBlockType === 'core.numbered_list_item'
                  ? 'core.paragraph'
                  : 'core.numbered_list_item',
              ),
            );
          }
          break;
        case 'todo-list':
          if (bid) {
            dispatch(
              commands.changeBlockType(
                bid,
                capabilities.activeBlockType === 'core.todo_item' ? 'core.paragraph' : 'core.todo_item',
              ),
            );
          }
          break;
        case 'quote':
          if (bid) {
            dispatch(
              commands.changeBlockType(
                bid,
                capabilities.activeBlockType === 'core.quote' ? 'core.paragraph' : 'core.quote',
              ),
            );
          }
          break;
        case 'callout':
          if (bid) {
            dispatch(
              commands.changeBlockType(
                bid,
                capabilities.activeBlockType === 'core.callout' ? 'core.paragraph' : 'core.callout',
              ),
            );
          }
          break;
        case 'code-block':
          if (bid) {
            dispatch(
              commands.changeBlockType(
                bid,
                capabilities.activeBlockType === 'core.code' ? 'core.paragraph' : 'core.code',
              ),
            );
          }
          break;
        case 'divider':
          dispatch(commands.insertBlockAfter('core.divider'));
          break;
        case 'image':
          onOpenImageDialog?.();
          break;
        case 'table':
          onOpenTableDialog?.();
          break;
        case 'indent':
          if (bid) dispatch(commands.indentBlock(bid));
          break;
        case 'outdent':
          if (bid) dispatch(commands.outdentBlock(bid));
          break;
        case 'align-left':
        case 'align-center':
        case 'align-right':
          if (bid) {
            dispatch(
              commands.updateBlockProperties(bid, {
                alignment: id === 'align-left' ? 'start' : id === 'align-center' ? 'center' : 'end',
              }),
            );
          }
          break;
        default:
          break;
      }
    },
    [
      capabilities,
      dispatch,
      onOpenLinkPopover,
      onOpenImageDialog,
      onOpenTableDialog,
    ],
  );

  const handleExtensionAction = useCallback(
    (commandId: string) => {
      executeExtensionCommand(commandId);
    },
    [executeExtensionCommand],
  );

  return createElement(
    'div',
    { ref: containerRef },
    createElement(KitToolbar, {
      resolved,
      variant: typeof config === 'object' && config !== null ? config.variant : undefined,
      capabilities,
      schemaFeatures,
      customContext,
      onBuiltInAction: handleBuiltInAction,
      onChangeBlockType: handleChangeBlockType,
      onExtensionAction: handleExtensionAction,
      onCustomError: onCallbackError,
      classNames,
      portalContainer,
    }),
  );
}
DefaultToolbar.displayName = 'DefaultToolbar';
