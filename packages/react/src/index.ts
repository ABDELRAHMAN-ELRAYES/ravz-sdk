/**
 * Official stabilized public entrypoint for `@ravz/react` (`publicApiVersion = 1`).
 *
 * Pure-Rust WebAssembly engine + unified React DOM rich-text block editor.
 * Internal stores, WASM memory pointers, and private adapters are strictly encapsulated (`API-001`).
 */

export {
  initRavzWasm,
  initRavzWasmSync,
  isRavzWasmInitialized,
  getRavzWasmMemoryBytes,
} from './wasm/WasmBridge';

export { createEditor, RavzEditor } from './public/createEditor';
export type { CreateEditorOptions } from './public/createEditor';
export { useEditor } from './public/useEditor';
export type { UseEditorOptions } from './public/useEditor';
export { EditorSurface } from './public/EditorSurface';
export type { EditorSurfaceProps, VirtualizationMode } from './public/EditorSurface';
export { DocumentView } from './public/DocumentView';
export type { DocumentViewProps } from './public/DocumentView';

export {
  PUBLIC_API_VERSION,
  EXTENSION_ABI_VERSION,
  defineBlockExtension,
  defineInlineExtension,
  defineCommand,
  buildExtensionManifest,
} from './public/extensions';
export type {
  PropertyFieldInput,
  BlockExtensionSpec,
  InlineExtensionSpec,
  CommandExtensionSpec,
  EditorExtensionsInput,
} from './public/extensions';

export {
  BlockRendererRegistry,
  InlineRendererRegistry,
  BUILTIN_BLOCK_TYPES,
} from './render/BlockRendererRegistry';
export type {
  BlockRendererProps,
  BlockRendererComponent,
  CustomBlockRendererActions,
  CustomBlockRendererProps,
  CustomBlockRendererComponent,
  InlineRendererProps,
  InlineRendererComponent,
} from './render/BlockRendererRegistry';
export { createDefaultRendererRegistry } from './render/builtins/index';
export { BlockErrorBoundary } from './render/BlockErrorBoundary';
export type { BlockErrorBoundaryProps } from './render/BlockErrorBoundary';
export { renderWithFaultIsolation } from './render/faultIsolation';
export { UnknownBlockFallback } from './render/UnknownBlockFallback';

export { BUILTIN_SLASH_ITEMS, filterSlashItems } from './ui/slashItems';
export type { SlashCommandItem } from './ui/slashItems';
export { DEFAULT_MENTION_ITEMS, filterMentionItems } from './ui/mentionItems';
export type { MentionCandidateItem } from './ui/mentionItems';
export type { ToolbarItemSpec } from './ui/FloatingToolbar';
export type { BlockActionItem } from './ui/BlockActionsMenu';

export {
  BUILTIN_DEFAULT_KEYBINDINGS,
  KeymapResolver,
  normalizeKeyCombo,
} from './public/keymap';
export type { KeyBinding, KeymapOverrides, KeyMatchInput } from './public/keymap';

export { lightTheme } from './theme/lightTheme';
export { darkTheme } from './theme/darkTheme';
export { createTheme } from './theme/createTheme';
export type { EditorThemeOverrides } from './theme/createTheme';
export { ThemeContext, useEditorTheme } from './theme/ThemeContext';
export { COLOR_SWATCHES, resolveTextColor, resolveHighlightColor } from './theme/colorTokens';
export type { ColorSwatchOption } from './theme/colorTokens';
export { scaleThemeForDynamicType } from './theme/tokens';
export type {
  EditorTheme,
  EditorThemeColors,
  EditorThemeTypography,
  EditorThemeSpacing,
  EditorThemeRadii,
  EditorThemeToolbar,
  ThemeMode,
} from './theme/tokens';

export { RavzSdkError } from './types/wire';
export type {
  BlockIdString,
  BlockSnapshot,
  ChangeSetSnapshot,
  ChildConversionPolicyName,
  CommandInput,
  CompositionSnapshot,
  DeleteUnitName,
  DeltaPayload,
  DocumentChangeEvent,
  DocumentSliceWire,
  DocumentSnapshot,
  EditorModeName,
  EditorTransactionEvent,
  FullStateSnapshot,
  InlineRunSnapshot,
  InputIntentInput,
  MarkKindName,
  MarkSnapshot,
  ParentKey,
  PropertyValueJson,
  SelectionInput,
  SelectionSnapshot,
  SliceNodeWire,
  TextPointSnapshot,
  ToolbarSnapshot,
  TransactionKindName,
  TransactionOriginName,
  ValidationResult,
  WireSegmentInput,
} from './types/wire';
