import type { IconName, RavzIconComponent } from '@ravz/icons';
import type {
  CapabilityDetails,
  EditorMode,
  PlatformShortcutHint,
  ResolvedUiItemWire,
  SchemaFeatures,
} from '@ravz/react';
import { formatMessage, formatRefusalReason } from '../i18n/format';
import type { KitMessages } from '../i18n/messages';
import type {
  CustomButtonItem,
  CustomItemContext,
  CustomRenderItem,
  SizeClass,
  ToolbarConfig,
  ToolbarItem,
  ToolbarOverflowMode,
  ToolbarPlacement,
  ToolbarReadOnlyPolicy,
} from './config';
import { BUILTIN_TOOLBAR_ITEMS, isBuiltInItemId, type BuiltInItemId } from './items';
import { getPresetItems } from './presets';

/** @public */
export type ToggleActiveState = 'on' | 'off' | 'mixed';

/** @public */
export interface ResolvedToolbarControlItem {
  readonly type: 'control';
  readonly id: string;
  readonly source: 'builtin' | 'custom-button' | 'custom-render' | 'extension';
  readonly kind: 'button' | 'toggle' | 'dropdown' | 'custom-render';
  readonly builtInId?: BuiltInItemId | undefined;
  readonly commandName?: string | undefined;
  readonly label: string;
  readonly icon?: IconName | RavzIconComponent | undefined;
  readonly extensionIconData?: string | null | undefined;
  readonly shortcutHint: string | null;
  readonly activeState: ToggleActiveState;
  readonly disabled: boolean;
  readonly refusalCode: string | null;
  readonly disabledReason: string | null;
  readonly overflowPriority: number;
  readonly estimatedWidthPx: number;
  readonly groupId: string | null;
  readonly customButton?: CustomButtonItem | undefined;
  readonly customRender?: CustomRenderItem | undefined;
  readonly extensionCommandId?: string | null | undefined;
}

/** @public */
export interface ResolvedToolbarSeparator {
  readonly type: 'separator';
  readonly id: string;
}

/** @public */
export type ResolvedToolbarEntry = ResolvedToolbarControlItem | ResolvedToolbarSeparator;

/** @public */
export interface ResolvedToolbar {
  readonly placement: ToolbarPlacement;
  readonly overflowMode: ToolbarOverflowMode;
  readonly readOnlyPolicy: ToolbarReadOnlyPolicy;
  readonly visible: readonly ResolvedToolbarEntry[];
  readonly overflow: readonly ResolvedToolbarControlItem[];
  readonly warnings: readonly string[];
}

/** @public */
export interface MeasuredToolbarSpace {
  readonly containerWidthPx: number;
  readonly itemWidthsPx?: Readonly<Record<string, number>> | undefined;
  readonly overflowButtonWidthPx?: number | undefined;
}

/** @public */
export interface ResolveToolbarInput {
  readonly capabilities: CapabilityDetails;
  readonly schemaFeatures: SchemaFeatures;
  readonly mode: EditorMode;
  readonly size: SizeClass | MeasuredToolbarSpace;
  readonly extensionItems: readonly ResolvedUiItemWire[];
  readonly messages: KitMessages;
  readonly platform: PlatformShortcutHint;
  readonly shortcuts?: Readonly<Record<string, string | null>> | undefined;
  readonly hasAssetAdapter?: boolean | undefined;
  readonly customContext?: CustomItemContext | undefined;
  readonly onCallbackError?: ((itemId: string, error: unknown) => void) | undefined;
}

const SIZE_CLASS_BUDGET_PX: Readonly<Record<SizeClass, number>> = {
  compact: 340,
  regular: 640,
  wide: 1600,
};

function resolveBuiltInActiveState(id: BuiltInItemId, caps: CapabilityDetails): ToggleActiveState {
  const meta = BUILTIN_TOOLBAR_ITEMS[id];
  if (meta.requiredMark) {
    if (caps.activeMarks.includes(meta.requiredMark)) return 'on';
    if (caps.partialMarks.includes(meta.requiredMark)) return 'mixed';
    return 'off';
  }
  if (meta.requiredBlockKind && caps.activeBlockType === meta.requiredBlockKind) {
    return 'on';
  }
  return 'off';
}

function resolveBuiltInAvailability(
  id: BuiltInItemId,
  caps: CapabilityDetails,
  mode: EditorMode,
): { readonly disabled: boolean; readonly refusalCode: string | null } {
  if (mode === 'readOnly' || caps.readOnly) {
    return { disabled: true, refusalCode: 'CMD-READ-ONLY' };
  }
  const meta = BUILTIN_TOOLBAR_ITEMS[id];
  switch (id) {
    case 'undo':
      return caps.canUndo
        ? { disabled: false, refusalCode: null }
        : { disabled: true, refusalCode: caps.refusalReasons.Undo ?? 'HIS-NOTHING-TO-UNDO' };
    case 'redo':
      return caps.canRedo
        ? { disabled: false, refusalCode: null }
        : { disabled: true, refusalCode: caps.refusalReasons.Redo ?? 'HIS-NOTHING-TO-REDO' };
    case 'indent':
      return caps.canIndent
        ? { disabled: false, refusalCode: null }
        : { disabled: true, refusalCode: caps.refusalReasons.IndentBlock ?? 'CMD-CANNOT-EXECUTE' };
    case 'outdent':
      return caps.canOutdent
        ? { disabled: false, refusalCode: null }
        : { disabled: true, refusalCode: caps.refusalReasons.OutdentBlock ?? 'CMD-CANNOT-EXECUTE' };
    case 'bold':
    case 'italic':
    case 'underline':
    case 'strikethrough':
    case 'code':
    case 'link':
    case 'clear-formatting':
      return caps.canToggleMarks
        ? { disabled: false, refusalCode: null }
        : {
            disabled: true,
            refusalCode: caps.refusalReasons[meta.commandName] ?? 'SCH-TEXT-CAPABILITY',
          };
    default:
      return { disabled: false, refusalCode: null };
  }
}

function isBuiltInSupported(
  id: BuiltInItemId,
  schema: SchemaFeatures,
  hasAssetAdapter: boolean,
): boolean {
  const meta = BUILTIN_TOOLBAR_ITEMS[id];
  if (meta.requiresAlignment && !schema.hasAlignment) return false;
  if (meta.requiresAssetAdapter && !hasAssetAdapter) return false;
  if (meta.requiredBlockKind && !schema.blockKinds.includes(meta.requiredBlockKind)) return false;
  if (meta.requiredMark && !schema.marks.includes(meta.requiredMark)) return false;
  return true;
}

function sameResolvedControl(a: ResolvedToolbarControlItem, b: ResolvedToolbarControlItem): boolean {
  return (
    a.id === b.id &&
    a.source === b.source &&
    a.kind === b.kind &&
    a.builtInId === b.builtInId &&
    a.commandName === b.commandName &&
    a.label === b.label &&
    a.icon === b.icon &&
    a.extensionIconData === b.extensionIconData &&
    a.shortcutHint === b.shortcutHint &&
    a.activeState === b.activeState &&
    a.disabled === b.disabled &&
    a.refusalCode === b.refusalCode &&
    a.disabledReason === b.disabledReason &&
    a.overflowPriority === b.overflowPriority &&
    a.estimatedWidthPx === b.estimatedWidthPx &&
    a.groupId === b.groupId &&
    a.customButton === b.customButton &&
    a.customRender === b.customRender &&
    a.extensionCommandId === b.extensionCommandId
  );
}

function collapseSeparators(entries: readonly ResolvedToolbarEntry[]): ResolvedToolbarEntry[] {
  const out: ResolvedToolbarEntry[] = [];
  for (const entry of entries) {
    if (entry.type === 'separator') {
      if (out.length === 0) continue;
      if (out[out.length - 1]?.type === 'separator') continue;
      out.push(entry);
    } else {
      out.push(entry);
    }
  }
  while (out.length > 0 && out[out.length - 1]?.type === 'separator') {
    out.pop();
  }
  return out;
}

/**
 * Pure, deterministic toolbar resolver (`§9.4`, `ADR-K04`, `ADR-K05`).
 *
 * Guarantees:
 * 1. Unsupported features are omitted completely (never shown disabled).
 * 2. Unavailable commands are present, disabled, and carry localized refusal reasons.
 * 3. Toggles carry `'on' | 'off' | 'mixed'` state directly from engine capabilities.
 * 4. Leading, trailing, and doubled separators collapse cleanly; empty groups vanish.
 * 5. Priority overflow places every non-hidden control in exactly one of `visible` or `overflow`,
 *    and any wider container shows a superset of what a narrower container shows.
 * 6. Referential stability: unchanged controls reuse their prior object identity from `prev`.
 * @public
 */
export function resolveToolbar(
  config: ToolbarConfig,
  input: ResolveToolbarInput,
  prev?: ResolvedToolbar | null | undefined,
): ResolvedToolbar {
  if (config === false) {
    return Object.freeze({
      placement: 'none',
      overflowMode: 'menu',
      readOnlyPolicy: 'disable',
      visible: Object.freeze([]),
      overflow: Object.freeze([]),
      warnings: Object.freeze([]),
    });
  }

  const cfgObj = typeof config === 'string' ? { preset: config } : config;
  const placement: ToolbarPlacement = cfgObj.placement ?? 'top';
  const overflowMode: ToolbarOverflowMode = cfgObj.overflow ?? 'menu';
  const readOnlyPolicy: ToolbarReadOnlyPolicy = cfgObj.readOnly ?? 'disable';

  if (placement === 'none' || (readOnlyPolicy === 'hide' && (input.mode === 'readOnly' || input.capabilities.readOnly))) {
    return Object.freeze({
      placement,
      overflowMode,
      readOnlyPolicy,
      visible: Object.freeze([]),
      overflow: Object.freeze([]),
      warnings: Object.freeze([]),
    });
  }

  const prevControlById = new Map<string, ResolvedToolbarControlItem>();
  if (prev) {
    for (const e of prev.visible) {
      if (e.type === 'control') prevControlById.set(e.id, e);
    }
    for (const o of prev.overflow) {
      prevControlById.set(o.id, o);
    }
  }

  const stabilize = (item: ResolvedToolbarControlItem): ResolvedToolbarControlItem => {
    const existing = prevControlById.get(item.id);
    return existing && sameResolvedControl(existing, item) ? existing : Object.freeze(item);
  };

  const removeSet = new Set<string>(cfgObj.remove ?? []);
  const rawItems: readonly ToolbarItem[] = cfgObj.items ?? getPresetItems(cfgObj.preset ?? 'default');
  const seenIds = new Set<string>();
  const warnings: string[] = [];
  const flatEntries: ResolvedToolbarEntry[] = [];
  let sepCounter = 0;

  // Index toolbar-placement extension items for explicit refs & automatic append
  const toolbarExtItems = input.extensionItems
    .filter((i) => i.kind === 'toolbar' || i.kind === 'toolbar_button')
    .slice()
    .sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
  const extById = new Map<string, ResolvedUiItemWire>();
  for (const extItem of toolbarExtItems) {
    if (extById.has(extItem.id)) {
      warnings.push(`Duplicate extension toolbar item id '${extItem.id}' ignored; first registered wins.`);
      continue;
    }
    extById.set(extItem.id, extItem);
  }
  const consumedExtIds = new Set<string>();

  const pushExtensionItem = (extItem: ResolvedUiItemWire, groupId: string | null): void => {
    if (seenIds.has(extItem.id)) {
      warnings.push(
        `Extension toolbar item '${extItem.id}' (from '${extItem.extensionId}') collided with an existing item and was skipped.`,
      );
      return;
    }
    seenIds.add(extItem.id);
    consumedExtIds.add(extItem.id);
    const readOnly = input.mode === 'readOnly' || input.capabilities.readOnly;
    const disabled = readOnly || !extItem.enabled;
    const refusalCode = readOnly ? 'CMD-READ-ONLY' : disabled ? 'CMD-CANNOT-EXECUTE' : null;
    flatEntries.push(
      stabilize({
        type: 'control',
        id: extItem.id,
        source: 'extension',
        kind: 'button',
        commandName: extItem.commandId ?? undefined,
        label: extItem.label || extItem.accessibleName,
        extensionIconData: extItem.icon,
        shortcutHint: input.platform === 'unknown' ? null : extItem.shortcutHint,
        activeState: extItem.active ? 'on' : 'off',
        disabled,
        refusalCode,
        disabledReason: disabled ? formatRefusalReason(input.messages, refusalCode) : null,
        overflowPriority: Math.max(10, 50 - extItem.order),
        estimatedWidthPx: 36,
        groupId: groupId ?? extItem.group,
        extensionCommandId: extItem.commandId,
      }),
    );
  };

  const visitItem = (item: ToolbarItem, groupId: string | null): void => {
    if (typeof item === 'string') {
      if (removeSet.has(item)) return;
      if (!isBuiltInItemId(item)) {
        warnings.push(`Unknown built-in toolbar item '${String(item)}' ignored.`);
        return;
      }
      if (seenIds.has(item)) {
        warnings.push(`Duplicate toolbar item id '${item}' ignored.`);
        return;
      }
      if (!isBuiltInSupported(item, input.schemaFeatures, Boolean(input.hasAssetAdapter))) {
        return; // Rule 1: unsupported = omitted
      }
      seenIds.add(item);
      const meta = BUILTIN_TOOLBAR_ITEMS[item];
      const avail = resolveBuiltInAvailability(item, input.capabilities, input.mode);
      const activeState = resolveBuiltInActiveState(item, input.capabilities);
      const shortcutHint =
        meta.shortcutId && input.shortcuts ? (input.shortcuts[meta.shortcutId] ?? null) : null;

      flatEntries.push(
        stabilize({
          type: 'control',
          id: item,
          source: 'builtin',
          kind: meta.kind,
          builtInId: item,
          commandName: meta.commandName,
          label: input.messages[meta.labelKey],
          icon: meta.icon,
          shortcutHint,
          activeState,
          disabled: avail.disabled,
          refusalCode: avail.refusalCode,
          disabledReason: avail.disabled
            ? formatRefusalReason(input.messages, avail.refusalCode)
            : null,
          overflowPriority: meta.overflowPriority,
          estimatedWidthPx: meta.estimatedWidthPx,
          groupId: groupId ?? meta.defaultGroup,
        }),
      );
      return;
    }

    if (item.type === 'separator') {
      sepCounter += 1;
      flatEntries.push(Object.freeze({ type: 'separator', id: `sep-${sepCounter}` }));
      return;
    }

    if (item.type === 'group') {
      const beforeLen = flatEntries.length;
      for (const child of item.items) {
        visitItem(child, item.id);
      }
      if (flatEntries.length === beforeLen) {
        // Empty group disappears cleanly (Rule 4)
        return;
      }
      return;
    }

    if (item.type === 'extension') {
      const extItem = extById.get(item.id);
      if (extItem) {
        pushExtensionItem(extItem, groupId);
      }
      return;
    }

    if (item.type === 'custom-button') {
      if (seenIds.has(item.id)) {
        warnings.push(`Duplicate custom toolbar item id '${item.id}' ignored.`);
        return;
      }
      if (item.when && input.customContext) {
        try {
          if (!item.when(input.customContext)) return;
        } catch (err) {
          warnings.push(`Custom toolbar item '${item.id}' condition threw and was hidden.`);
          input.onCallbackError?.(item.id, err);
          return;
        }
      }
      let enabled = true;
      if (item.isEnabled && input.customContext) {
        try {
          enabled = Boolean(item.isEnabled(input.customContext));
        } catch (err) {
          enabled = false;
          input.onCallbackError?.(item.id, err);
        }
      }
      let activeState: ToggleActiveState = 'off';
      if (item.isActive && input.customContext) {
        try {
          const rawActive = item.isActive(input.customContext);
          activeState = rawActive === 'mixed' ? 'mixed' : rawActive ? 'on' : 'off';
        } catch (err) {
          input.onCallbackError?.(item.id, err);
        }
      }
      seenIds.add(item.id);
      const disabled = !enabled;
      const disabledReason = disabled
        ? item.disabledReason
          ? formatMessage(input.messages, item.disabledReason)
          : input.messages['refusal.default']
        : null;
      flatEntries.push(
        stabilize({
          type: 'control',
          id: item.id,
          source: 'custom-button',
          kind: item.isActive ? 'toggle' : 'button',
          label: formatMessage(input.messages, item.label),
          icon: item.icon,
          shortcutHint: input.platform === 'unknown' ? null : (item.shortcutHint ?? null),
          activeState,
          disabled,
          refusalCode: disabled ? 'CMD-CANNOT-EXECUTE' : null,
          disabledReason,
          overflowPriority: item.overflowPriority ?? 65,
          estimatedWidthPx: 40,
          groupId,
          customButton: item,
        }),
      );
      return;
    }

    if (item.type === 'custom-render') {
      if (seenIds.has(item.id)) {
        warnings.push(`Duplicate custom render item id '${item.id}' ignored.`);
        return;
      }
      if (item.when && input.customContext) {
        try {
          if (!item.when(input.customContext)) return;
        } catch (err) {
          warnings.push(`Custom render item '${item.id}' condition threw and was hidden.`);
          input.onCallbackError?.(item.id, err);
          return;
        }
      }
      seenIds.add(item.id);
      flatEntries.push(
        stabilize({
          type: 'control',
          id: item.id,
          source: 'custom-render',
          kind: 'custom-render',
          label: item.id,
          shortcutHint: null,
          activeState: 'off',
          disabled: false,
          refusalCode: null,
          disabledReason: null,
          overflowPriority: item.overflowPriority ?? 65,
          estimatedWidthPx: 64,
          groupId,
          customRender: item,
        }),
      );
    }
  };

  for (const item of rawItems) {
    visitItem(item, null);
  }

  // Merge remaining active extension items not explicitly placed by ExtensionItemRef (§9.6)
  const remainingExts = toolbarExtItems.filter((e) => !consumedExtIds.has(e.id));
  if (remainingExts.length > 0 && flatEntries.length > 0) {
    sepCounter += 1;
    flatEntries.push(Object.freeze({ type: 'separator', id: `sep-${sepCounter}` }));
  }
  for (const extItem of remainingExts) {
    pushExtensionItem(extItem, extItem.group);
  }

  const collapsedAll = collapseSeparators(flatEntries);

  // Rule 5: Deterministic priority overflow (wider container ALWAYS shows a superset of narrower!)
  if (overflowMode !== 'menu') {
    return Object.freeze({
      placement,
      overflowMode,
      readOnlyPolicy,
      visible: Object.freeze(collapsedAll),
      overflow: Object.freeze([]),
      warnings: Object.freeze(warnings),
    });
  }

  const budgetPx =
    typeof input.size === 'string' ? SIZE_CLASS_BUDGET_PX[input.size] : input.size.containerWidthPx;
  const itemWidths = typeof input.size === 'string' ? undefined : input.size.itemWidthsPx;
  const overflowBtnWidth =
    typeof input.size === 'string' ? 38 : (input.size.overflowButtonWidthPx ?? 38);

  const controls = collapsedAll.filter(
    (e): e is ResolvedToolbarControlItem => e.type === 'control',
  );
  const widthOf = (c: ResolvedToolbarControlItem): number =>
    itemWidths && typeof itemWidths[c.id] === 'number' ? itemWidths[c.id]! : c.estimatedWidthPx;

  const totalControlsWidth = controls.reduce((sum, c) => sum + widthOf(c), 0);
  if (totalControlsWidth <= budgetPx) {
    return Object.freeze({
      placement,
      overflowMode,
      readOnlyPolicy,
      visible: Object.freeze(collapsedAll),
      overflow: Object.freeze([]),
      warnings: Object.freeze(warnings),
    });
  }

  // Strictly monotonic greedy selection by (overflowPriority DESC, originalIndex ASC):
  // Guarantees wider budget ALWAYS keeps a superset of items kept by any narrower budget!
  const ranked = controls
    .map((control, index) => ({ control, index, width: widthOf(control) }))
    .sort((a, b) => b.control.overflowPriority - a.control.overflowPriority || a.index - b.index);

  const availableForVisible = Math.max(0, budgetPx - overflowBtnWidth);
  const keptIds = new Set<string>();
  let usedWidth = 0;
  for (const entry of ranked) {
    if (usedWidth + entry.width <= availableForVisible) {
      keptIds.add(entry.control.id);
      usedWidth += entry.width;
    } else {
      // Stop once highest-priority next item doesn't fit so monotonic prefix holds strictly
      break;
    }
  }

  const visibleRaw: ResolvedToolbarEntry[] = [];
  const overflowList: ResolvedToolbarControlItem[] = [];
  for (const entry of collapsedAll) {
    if (entry.type === 'separator') {
      visibleRaw.push(entry);
    } else if (keptIds.has(entry.id)) {
      visibleRaw.push(entry);
    } else {
      overflowList.push(entry);
    }
  }

  return Object.freeze({
    placement,
    overflowMode,
    readOnlyPolicy,
    visible: Object.freeze(collapseSeparators(visibleRaw)),
    overflow: Object.freeze(overflowList),
    warnings: Object.freeze(warnings),
  });
}
