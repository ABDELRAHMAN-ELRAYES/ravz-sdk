import type { ReactNode } from 'react';
import type { IconName, RavzIconComponent } from '@ravz/icons';
import type {
  CapabilityDetails,
  CommandDispatchOutcome,
  CommandPayload,
  EditorMode,
  WireSelection,
} from '@ravz/react';
import type { MessageRef } from '../i18n/messages';
import type { BuiltInItemId } from './items';

/** @public */
export type ToolbarPreset = 'default' | 'document' | 'minimal' | 'compact';

/** @public */
export type ToolbarVariant = 'bar' | 'card' | 'floating';

/** @public */
export type ToolbarPlacement = 'top' | 'bottom' | 'none';

/** @public */
export type ToolbarOverflowMode = 'menu' | 'scroll' | 'wrap';

/** @public */
export type ToolbarReadOnlyPolicy = 'hide' | 'disable';

/** @public */
export type SizeClass = 'compact' | 'regular' | 'wide';

/**
 * Container width thresholds (`ADR-K05`):
 * - `compact`: `< 520px`
 * - `regular`: `520px .. 839px`
 * - `wide`: `>= 840px`
 * @public
 */
export const CONTAINER_SIZE_THRESHOLDS = Object.freeze({
  compactMaxPx: 520,
  wideMinPx: 840,
} as const);

/** @public */
export function classifyContainerWidth(widthPx: number): SizeClass {
  if (widthPx < CONTAINER_SIZE_THRESHOLDS.compactMaxPx) return 'compact';
  if (widthPx >= CONTAINER_SIZE_THRESHOLDS.wideMinPx) return 'wide';
  return 'regular';
}

/**
 * Public-only context passed to custom toolbar items (`§9.3`).
 * Never exposes raw engine, document, or transaction internals.
 * @public
 */
export interface CustomItemContext {
  readonly run: (request: CommandPayload) => CommandDispatchOutcome;
  readonly canRun: (commandName: string) => boolean;
  readonly capabilities: CapabilityDetails;
  readonly selection: WireSelection;
  readonly mode: EditorMode;
}

/** @public */
export interface ToolbarSeparatorConfig {
  readonly type: 'separator';
}

/** @public */
export interface ToolbarGroupConfig {
  readonly type: 'group';
  readonly id: string;
  readonly label?: MessageRef | undefined;
  readonly items: readonly ToolbarItem[];
}

/** @public */
export interface CustomButtonItem {
  readonly type: 'custom-button';
  readonly id: string;
  readonly label: MessageRef;
  readonly icon?: IconName | RavzIconComponent | undefined;
  readonly onSelect: (ctx: CustomItemContext) => void;
  readonly isEnabled?: ((ctx: CustomItemContext) => boolean) | undefined;
  readonly isActive?: ((ctx: CustomItemContext) => boolean | 'mixed') | undefined;
  readonly when?: ((ctx: CustomItemContext) => boolean) | undefined;
  readonly shortcutHint?: string | undefined;
  readonly overflowPriority?: number | undefined;
  readonly disabledReason?: MessageRef | undefined;
}

/** @public */
export interface CustomRenderItem {
  readonly type: 'custom-render';
  readonly id: string;
  readonly render: (ctx: CustomItemContext) => ReactNode;
  readonly when?: ((ctx: CustomItemContext) => boolean) | undefined;
  readonly overflowPriority?: number | undefined;
}

/** @public */
export interface ExtensionItemRef {
  readonly type: 'extension';
  readonly id: string;
}

/** @public */
export type ToolbarItem =
  | BuiltInItemId
  | ToolbarSeparatorConfig
  | ToolbarGroupConfig
  | CustomButtonItem
  | CustomRenderItem
  | ExtensionItemRef;

/** @public */
export interface SelectionToolbarConfig {
  readonly enabled?: boolean | undefined;
  readonly items?: readonly ToolbarItem[] | undefined;
  /** Default: `false` on coarse touch pointers to avoid native selection menu collision (`ADR-K07`). */
  readonly showOnTouch?: boolean | undefined;
}

/** @public */
export interface ToolbarConfigObject {
  readonly preset?: ToolbarPreset | undefined;
  readonly variant?: ToolbarVariant | undefined;
  readonly items?: readonly ToolbarItem[] | undefined;
  readonly remove?: readonly BuiltInItemId[] | undefined;
  readonly placement?: ToolbarPlacement | undefined;
  readonly overflow?: ToolbarOverflowMode | undefined;
  readonly readOnly?: ToolbarReadOnlyPolicy | undefined;
  readonly selectionToolbar?: SelectionToolbarConfig | false | undefined;
}

/** @public */
export type ToolbarConfig = false | ToolbarPreset | ToolbarConfigObject;

/**
 * Strictly JSON-serializable toolbar item subset (no functions or React nodes) (`§9.2`, `§9.7`).
 * @public
 */
export type SerializableToolbarItem =
  | BuiltInItemId
  | ToolbarSeparatorConfig
  | {
      readonly type: 'group';
      readonly id: string;
      readonly label?: string | undefined;
      readonly items: readonly SerializableToolbarItem[];
    }
  | ExtensionItemRef;

/**
 * Strictly JSON-serializable toolbar configuration subset suitable for storage or server transfer (`§9.2`).
 * @public
 */
export type SerializableToolbarConfig =
  | false
  | ToolbarPreset
  | {
      readonly preset?: ToolbarPreset | undefined;
      readonly variant?: ToolbarVariant | undefined;
      readonly items?: readonly SerializableToolbarItem[] | undefined;
      readonly remove?: readonly BuiltInItemId[] | undefined;
      readonly placement?: ToolbarPlacement | undefined;
      readonly overflow?: ToolbarOverflowMode | undefined;
      readonly readOnly?: ToolbarReadOnlyPolicy | undefined;
    };
