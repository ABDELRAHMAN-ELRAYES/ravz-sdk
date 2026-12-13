"use client";

/**
 * `@ravz/react-kit` Public Entrypoint (Layers 2 & 3 — Styled Kit & Complete Editor, Phase 7 §17).
 *
 * Composed strictly from `@ravz/react`, `@ravz/tokens`, and `@ravz/icons`.
 * Every exported symbol is explicitly tiered and guarded by `tools/api-snapshot/verify-snapshots.mjs`.
 */

export {
  RavzEditor,
  type LayoutOptions,
  type RavzEditorPanelsConfig,
  type RavzEditorProps,
} from './RavzEditor';
export {
  extractDocumentJson,
  summarizeSelection,
  type ChangeInfo,
  type DocumentSource,
  type RavzEditorHandle,
  type SelectionSummary,
} from './handle';
export {
  preloadRavz,
  type CommandDispatchOutcome,
  type CommandPayload,
  type EditorMode,
  type RavzCoreEditor,
  type RavzError,
} from '@ravz/react';
export {
  applyThemeToElement,
  createTheme,
  isThemeDefinition,
  ThemeProvider,
  useKitTheme,
  type CreateThemeOptions,
  type KitThemeContextValue,
  type ThemeDefinition,
  type ThemeName,
  type ThemeProviderProps,
} from './theme/theme';
export {
  createIconSet,
  ExtensionIcon,
  IconProvider,
  KitIcon,
  useIconSet,
  type IconOverrideEntry,
  type IconOverrides,
  type IconProviderProps,
  type IconSetMap,
  type KitIconProps,
  type ResolvedIconEntry,
} from './icons/icons';
export { DEFAULT_KIT_MESSAGES } from './i18n/en';
export {
  ARABIC_TEST_MESSAGES,
  createPseudoLocaleMessages,
  formatMessage,
  formatRefusalReason,
  formatSlashResultCount,
  resolveMessages,
} from './i18n/format';
export type {
  KitMessages,
  MessageKey,
  MessageRef,
  PartialKitMessages,
} from './i18n/messages';
export {
  RAVZ_PART_NAMES,
  RAVZ_STATE_ATTRIBUTES,
  type PartClassNames,
  type PartName,
} from './styles/parts';
export {
  BUILTIN_TOOLBAR_ITEMS,
  isBuiltInItemId,
  type BuiltInControlKind,
  type BuiltInItemId,
  type BuiltInItemMetadata,
} from './toolbar/items';
export {
  classifyContainerWidth,
  CONTAINER_SIZE_THRESHOLDS,
  type CustomButtonItem,
  type CustomItemContext,
  type CustomRenderItem,
  type ExtensionItemRef,
  type SelectionToolbarConfig,
  type SerializableToolbarConfig,
  type SerializableToolbarItem,
  type SizeClass,
  type ToolbarConfig,
  type ToolbarConfigObject,
  type ToolbarGroupConfig,
  type ToolbarItem,
  type ToolbarOverflowMode,
  type ToolbarPlacement,
  type ToolbarPreset,
  type ToolbarReadOnlyPolicy,
  type ToolbarSeparatorConfig,
  type ToolbarVariant,
} from './toolbar/config';
export {
  COMPACT_TOOLBAR_ITEMS,
  DEFAULT_SELECTION_TOOLBAR_ITEMS,
  DEFAULT_TOOLBAR_ITEMS,
  DOCUMENT_TOOLBAR_ITEMS,
  MINIMAL_TOOLBAR_ITEMS,
} from './toolbar/presets';
export {
  resolveToolbar,
  type MeasuredToolbarSpace,
  type ResolvedToolbar,
  type ResolvedToolbarControlItem,
  type ResolvedToolbarEntry,
  type ResolvedToolbarSeparator,
  type ResolveToolbarInput,
  type ToggleActiveState,
} from './toolbar/resolve';
export {
  KitButton,
  KitDropdown,
  KitSwatches,
  KitToggle,
  type KitButtonProps,
  type KitDropdownOption,
  type KitDropdownProps,
  type KitSwatchesProps,
  type KitSwatchOption,
  type KitToggleProps,
} from './controls/controls';
export {
  KitBadge,
  KitDocumentMeta,
  KitModePill,
  KitStepper,
  type KitBadgeProps,
  type KitDocumentMetaProps,
  type KitModePillProps,
  type KitStepperProps,
} from './controls/elegant-controls';
export {
  PageTitle,
  type PageTitleOptions,
  type PageTitleProps,
} from './surfaces/page-title';
export {
  InsertPanel,
  OutlinePanel,
  type InsertPanelProps,
  type OutlinePanelProps,
} from './surfaces/panels';
export {
  buildBlockTypeOptions,
  DefaultToolbar,
  getActiveBlockTypeLabel,
  KitToolbar,
  type DefaultToolbarProps,
  type KitToolbarProps,
} from './toolbar/toolbar-ui';
export {
  KitSelectionToolbar,
  type KitSelectionToolbarProps,
} from './surfaces/selection-toolbar';
export {
  LinkPopover,
  type LinkPopoverProps,
} from './surfaces/link-popover';
export {
  ImageDialog,
  type AssetAdapter,
  type ImageDialogProps,
  type PickedImageAsset,
} from './surfaces/image-dialog';
export {
  TableControls,
  TableInsertDialog,
  type TableControlsProps,
  type TableInsertDialogProps,
} from './surfaces/table-controls';
export {
  matchSlashTrigger,
  SlashMenu,
  type SlashMenuProps,
  type SlashTriggerMatch,
} from './surfaces/slash-menu';
export {
  BlockHandle,
  BlockMenu,
  type BlockHandleProps,
  type BlockMenuProps,
} from './surfaces/block-handle';
export {
  DefaultErrorFallback,
  DefaultLoadingFallback,
  type ShellState,
} from './shell/boundaries';

/** @public */
export type ReactKitExportTier = 'stable' | 'experimental' | 'internal';

/** @public */
export const REACT_KIT_EXPORT_MANIFEST: ReadonlyArray<{
  readonly symbol: string;
  readonly tier: ReactKitExportTier;
}> = Object.freeze([
  { symbol: 'RavzEditor', tier: 'stable' },
  { symbol: 'preloadRavz', tier: 'stable' },
  { symbol: 'ThemeProvider', tier: 'stable' },
  { symbol: 'createTheme', tier: 'stable' },
  { symbol: 'applyThemeToElement', tier: 'stable' },
  { symbol: 'isThemeDefinition', tier: 'stable' },
  { symbol: 'useKitTheme', tier: 'stable' },
  { symbol: 'IconProvider', tier: 'stable' },
  { symbol: 'createIconSet', tier: 'stable' },
  { symbol: 'KitIcon', tier: 'stable' },
  { symbol: 'ExtensionIcon', tier: 'experimental' },
  { symbol: 'useIconSet', tier: 'stable' },
  { symbol: 'DEFAULT_KIT_MESSAGES', tier: 'stable' },
  { symbol: 'resolveMessages', tier: 'stable' },
  { symbol: 'formatMessage', tier: 'stable' },
  { symbol: 'formatRefusalReason', tier: 'stable' },
  { symbol: 'formatSlashResultCount', tier: 'stable' },
  { symbol: 'createPseudoLocaleMessages', tier: 'experimental' },
  { symbol: 'ARABIC_TEST_MESSAGES', tier: 'experimental' },
  { symbol: 'RAVZ_PART_NAMES', tier: 'stable' },
  { symbol: 'RAVZ_STATE_ATTRIBUTES', tier: 'stable' },
  { symbol: 'BUILTIN_TOOLBAR_ITEMS', tier: 'stable' },
  { symbol: 'isBuiltInItemId', tier: 'stable' },
  { symbol: 'CONTAINER_SIZE_THRESHOLDS', tier: 'stable' },
  { symbol: 'classifyContainerWidth', tier: 'stable' },
  { symbol: 'DEFAULT_TOOLBAR_ITEMS', tier: 'stable' },
  { symbol: 'DOCUMENT_TOOLBAR_ITEMS', tier: 'stable' },
  { symbol: 'MINIMAL_TOOLBAR_ITEMS', tier: 'stable' },
  { symbol: 'COMPACT_TOOLBAR_ITEMS', tier: 'stable' },
  { symbol: 'DEFAULT_SELECTION_TOOLBAR_ITEMS', tier: 'stable' },
  { symbol: 'resolveToolbar', tier: 'stable' },
  { symbol: 'KitButton', tier: 'stable' },
  { symbol: 'KitToggle', tier: 'stable' },
  { symbol: 'KitDropdown', tier: 'stable' },
  { symbol: 'KitSwatches', tier: 'experimental' },
  { symbol: 'KitStepper', tier: 'experimental' },
  { symbol: 'KitModePill', tier: 'experimental' },
  { symbol: 'KitBadge', tier: 'experimental' },
  { symbol: 'KitDocumentMeta', tier: 'experimental' },
  { symbol: 'PageTitle', tier: 'experimental' },
  { symbol: 'OutlinePanel', tier: 'experimental' },
  { symbol: 'InsertPanel', tier: 'experimental' },
  { symbol: 'KitToolbar', tier: 'stable' },
  { symbol: 'DefaultToolbar', tier: 'stable' },
  { symbol: 'buildBlockTypeOptions', tier: 'stable' },
  { symbol: 'getActiveBlockTypeLabel', tier: 'stable' },
  { symbol: 'KitSelectionToolbar', tier: 'experimental' },
  { symbol: 'LinkPopover', tier: 'experimental' },
  { symbol: 'ImageDialog', tier: 'experimental' },
  { symbol: 'TableInsertDialog', tier: 'experimental' },
  { symbol: 'TableControls', tier: 'experimental' },
  { symbol: 'SlashMenu', tier: 'experimental' },
  { symbol: 'matchSlashTrigger', tier: 'experimental' },
  { symbol: 'BlockHandle', tier: 'experimental' },
  { symbol: 'BlockMenu', tier: 'experimental' },
  { symbol: 'DefaultLoadingFallback', tier: 'stable' },
  { symbol: 'DefaultErrorFallback', tier: 'stable' },
  { symbol: 'extractDocumentJson', tier: 'stable' },
  { symbol: 'summarizeSelection', tier: 'stable' },
  { symbol: 'REACT_KIT_EXPORT_MANIFEST', tier: 'stable' },
]);
